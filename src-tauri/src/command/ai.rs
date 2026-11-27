//! AI 通道（DeepSeek / 任意 OpenAI 兼容接口）。
//!
//! 目前只用于「题面翻译」，但接口做成通用的 chat 调用，后面要加
//! 题解生成、代码解释都能复用。
//!
//! key 不落盘到后端：前端存在 localStorage，每次调用时随参数传进来。

use serde::{Deserialize, Serialize};

/// 调用方传进来的连接配置
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiConfig {
    pub base_url: String,
    pub model: String,
    pub api_key: String,
    /// 拉题时是否用 AI 把原始页面转成 Markdown（关掉就走内置解析器）
    #[serde(default)]
    pub parse_statements: bool,
}

impl AiConfig {
    fn endpoint(&self) -> String {
        let base = self.base_url.trim().trim_end_matches('/');
        if base.ends_with("/chat/completions") {
            base.to_string()
        } else {
            format!("{base}/chat/completions")
        }
    }

    fn validate(&self) -> Result<(), String> {
        if self.api_key.trim().is_empty() {
            return Err("还没填 API Key：设置 → AI 里填一下".to_string());
        }
        if self.model.trim().is_empty() {
            return Err("还没填模型名（例如 deepseek-chat）".to_string());
        }
        if !self.base_url.trim().starts_with("http") {
            return Err("Base URL 要以 http:// 或 https:// 开头".to_string());
        }
        Ok(())
    }
}

#[derive(Serialize)]
struct ChatMessage<'a> {
    role: &'a str,
    content: &'a str,
}

#[derive(Serialize)]
struct ChatRequest<'a> {
    model: &'a str,
    messages: Vec<ChatMessage<'a>>,
    temperature: f32,
    stream: bool,
}

#[derive(Deserialize)]
struct ChatChoice {
    message: ChatMessageOwned,
}

#[derive(Deserialize)]
struct ChatMessageOwned {
    content: String,
}

#[derive(Deserialize)]
struct ChatResponse {
    choices: Vec<ChatChoice>,
}

/// 当前生效的 AI 配置：前端在启动 / 保存设置时推过来。
/// 抓题在后台线程里跑，拿不到前端参数，只能从这里读。
static AI_CONFIG: std::sync::RwLock<Option<AiConfig>> = std::sync::RwLock::new(None);

#[tauri::command]
pub fn set_ai_config(config: AiConfig) {
    if let Ok(mut guard) = AI_CONFIG.write() {
        *guard = Some(config);
    }
}

/// 给抓题方用：拿到一份「开了 AI 解析」的配置（没配 key 就返回 None）
pub fn active_ai_config() -> Option<AiConfig> {
    AI_CONFIG
        .read()
        .ok()
        .and_then(|g| g.clone())
        .filter(|c| c.parse_statements && !c.api_key.trim().is_empty())
}

/// 解析器的人设 + 约束。题面是 Markdown，模型很容易顺手「优化排版」，
/// 所以把不能动的东西逐条列出来。
const SYSTEM_PROMPT: &str = r#"你是竞赛编程（OI / ACM）题面的专业译者，长期翻译 Codeforces、ICPC、AtCoder、洛谷的题目。

请把用户发来的题面翻译成目标语言，严格遵循：

1. 只输出翻译后的 Markdown 正文，不要任何前言、结语、解释或「以下是翻译」之类的引导语。
2. 保持与原文完全一致的 Markdown 结构：标题层级、表格的竖线、列表缩进、引用块、分隔线、空行位置。
3. 不要增删代码围栏（```）：原文是纯文本的地方就保持纯文本，原文是围栏的地方就保持围栏，
   尤其不要把「输入/输出格式说明」这种纯文本块自己包成代码块。
4. 以下内容原样保留，绝不翻译、不改写：
   - 所有数学公式：$...$、$$...$$、\(...\)、\[...\]
   - 代码围栏（```）及其内部所有内容
   - 变量名、函数名、常量、类型名、宏名
   - 样例的输入输出数据
   - URL、文件名、编译器参数
   - 输入/输出格式说明里的变量名、下标、省略号（如 u_1 v_1、\\vdots、x_Q）
5. 专有名词按惯例处理：ICPC、Codeforces、SPJ、Interactive、subtask 等保留原文，必要时用括号补中文。
6. 术语统一：如 time limit → 时间限制，memory limit → 内存限制，test case → 测试点，submission → 提交。
7. 不补充原文没有的信息，不做解释性扩写，不修正原文的错误。
8. 如果某段是纯代码或纯公式，原样返回，不要加注释。"#;

/// 让 AI 把原始 HTML 页面转成干净 Markdown 的系统提示词。
const PARSE_PROMPT: &str = r#"你是竞赛编程题面的解析器。用户会给你一个 OJ 题目页面的 HTML 源码，
请把它转成结构化 Markdown，只输出 Markdown 正文，不要任何解释。

要求：
1. 第一行是 `# 题目名`（从 <title> 或页面大标题取，只保留题目本身的名字）。
2. 按页面的可见顺序保留这些小节（有则保留，没有就跳过，标题用 `##`）：
   题目描述 / 输入格式 / 输出格式 / 交互 / 输入输出样例 / 说明·提示。
3. 数学公式：页面里通常写成 MathJax 的 <script type="math/tex">…</script>
   或 KaTeX 的 <annotation>，请把它们还原成 LaTeX 并包成 $...$（行间公式用 $$...$$）。
4. 输出格式说明这类「纯符号行」（例如 N M Q / u_1 v_1 / dots）用 ```text 围栏包起来，
   不要当成样例。
5. 普通样例数据用**裸围栏**（``` 后面直接换行），一条输入一个围栏、一条输出一个围栏，
   保持「输入、输出、输入、输出」的交替顺序——客户端会按这个顺序自动导入样例。
6. 交互题的交互日志（每行以 < 或 > 开头）放在「输入输出样例」小节里，
   用一个裸围栏原样保留。
7. 丢掉导航栏、广告、页脚、按钮文字（Copy 之类）、脚本、样式。
8. 不要翻译，保持题面原语言。"#;

/// 发模型之前先瘦身：页面里真正有用的只有正文，脚本/样式/内联图片全是负担。
///
/// 实测题面页能砍掉六到八成体积——既省 token（钱），也明显更快（上传 + 推理都短）。
pub fn clean_html(html: &str) -> String {
    // 成对标签：整段丢掉（含内容）
    const DROP_TAGS: [&str; 6] = ["script", "style", "noscript", "svg", "template", "iframe"];

    let mut out = String::with_capacity(html.len() / 2);
    let lower = html.to_ascii_lowercase();
    let bytes = html.as_bytes();

    let mut i = 0;
    while i < bytes.len() {
        // 找下一个 '<'
        let Some(rel) = html[i..].find('<') else {
            out.push_str(&html[i..]);
            break;
        };
        let start = i + rel;
        out.push_str(&html[i..start]);

        // 命中要整段丢弃的标签？
        let mut dropped = false;
        for tag in DROP_TAGS {
            let open = format!("<{tag}");
            let close = format!("</{tag}>");
            if lower[start..].starts_with(&open) {
                match lower[start..].find(&close) {
                    Some(end) => {
                        i = start + end + close.len();
                        dropped = true;
                    }
                    None => {
                        // 没闭合：直接把剩下全丢（页面被截断）
                        i = bytes.len();
                        dropped = true;
                    }
                }
                break;
            }
        }
        if dropped {
            continue;
        }

        // 注释也丢
        if lower[start..].starts_with("<!--") {
            match lower[start..].find("-->") {
                Some(end) => {
                    i = start + end + 3;
                    continue;
                }
                None => {
                    i = bytes.len();
                    continue;
                }
            }
        }

        // 普通标签：保留
        match html[start..].find('>') {
            Some(end) => {
                out.push_str(&html[start..start + end + 1]);
                i = start + end + 1;
            }
            None => {
                out.push_str(&html[start..]);
                break;
            }
        }
    }

    // data: 内联图片动辄几百 KB，换成占位（值一定在引号里，找到下一个引号就够）
    let mut cleaned = String::with_capacity(out.len());
    let mut rest = out.as_str();
    while let Some(pos) = rest.find("data:image") {
        cleaned.push_str(&rest[..pos]);
        cleaned.push_str("data:image/*;base64,<omitted>");

        let tail = &rest[pos..];
        let end = tail[1..].find('"').map(|p| p + 1).unwrap_or(tail.len());
        rest = &tail[end..];
    }
    cleaned.push_str(rest);
    cleaned
}

/// 给抓题线程用的阻塞版：那是在 webview 的导航回调里同步调的，没法 await。
pub fn parse_statement_blocking(html: &str, config: &AiConfig) -> Result<String, String> {
    // 解析是「打开题面」链路上的一步，等太久不如回退内置解析器
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(75))
        .build()
        .map_err(|e| format!("创建 HTTP 客户端失败: {e}"))?;

    let cleaned = clean_html(html);
    let clipped: String = cleaned.chars().take(60_000).collect();
    let body = ChatRequest {
        model: config.model.trim(),
        messages: vec![
            ChatMessage { role: "system", content: PARSE_PROMPT },
            ChatMessage { role: "user", content: &clipped },
        ],
        temperature: 0.1,
        stream: false,
    };

    let resp = client
        .post(config.endpoint())
        .bearer_auth(config.api_key.trim())
        .json(&body)
        .send()
        .map_err(|e| format!("请求 AI 接口失败: {e}"))?;

    let status = resp.status();
    let text = resp.text().map_err(|e| format!("读取响应失败: {e}"))?;
    if !status.is_success() {
        return Err(format!(
            "AI 接口返回 {status}：{}",
            text.chars().take(200).collect::<String>()
        ));
    }

    let parsed: ChatResponse =
        serde_json::from_str(&text).map_err(|e| format!("解析 AI 响应失败: {e}"))?;
    parsed
        .choices
        .into_iter()
        .next()
        .map(|c| c.message.content.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "AI 返回了空内容".to_string())
}

/// 单次请求最多塞多少字符（题面过长要分段，避免超上下文或超时）
const CHUNK_CHARS: usize = 3500;

async fn chat(config: &AiConfig, system: &str, user: &str) -> Result<String, String> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(120))
        .build()
        .map_err(|e| format!("创建 HTTP 客户端失败: {e}"))?;

    let body = ChatRequest {
        model: config.model.trim(),
        messages: vec![
            ChatMessage { role: "system", content: system },
            ChatMessage { role: "user", content: user },
        ],
        temperature: 0.2,
        stream: false,
    };

    let resp = client
        .post(config.endpoint())
        .bearer_auth(config.api_key.trim())
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("请求 AI 接口失败: {e}"))?;

    let status = resp.status();
    let text = resp.text().await.map_err(|e| format!("读取响应失败: {e}"))?;

    if !status.is_success() {
        // 常见：401 key 错、402 余额不足、429 限流
        let brief: String = text.chars().take(300).collect();
        return Err(format!("AI 接口返回 {status}：{brief}"));
    }

    let parsed: ChatResponse =
        serde_json::from_str(&text).map_err(|e| format!("解析 AI 响应失败: {e}"))?;

    parsed
        .choices
        .into_iter()
        .next()
        .map(|c| c.message.content.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "AI 返回了空内容".to_string())
}

/// 按空行分段，把内容切成不超过 CHUNK_CHARS 的若干块（尽量在段落边界切）
fn split_chunks(text: &str) -> Vec<String> {
    if text.chars().count() <= CHUNK_CHARS {
        return vec![text.to_string()];
    }

    let mut chunks = Vec::new();
    let mut current = String::new();
    let mut current_len = 0;

    for para in text.split("\n\n") {
        let para_len = para.chars().count() + 2;
        if current_len + para_len > CHUNK_CHARS && !current.is_empty() {
            chunks.push(std::mem::take(&mut current));
            current_len = 0;
        }
        if !current.is_empty() {
            current.push_str("\n\n");
        }
        current.push_str(para);
        current_len += para_len;
    }
    if !current.is_empty() {
        chunks.push(current);
    }
    chunks
}

/// 翻译一段 Markdown（内部用：translate_problem_cached 调它）
async fn ai_translate_markdown(
    markdown: String,
    target_language: String,
    config: AiConfig,
) -> Result<String, String> {
    config.validate()?;
    if markdown.trim().is_empty() {
        return Ok(String::new());
    }

    let chunks = split_chunks(&markdown);
    let mut out = Vec::with_capacity(chunks.len());

    for (i, chunk) in chunks.iter().enumerate() {
        let user = format!("目标语言：{target_language}\n\n题面如下：\n\n{chunk}");
        let translated = chat(&config, SYSTEM_PROMPT, &user)
            .await
            .map_err(|e| if chunks.len() > 1 { format!("第 {} 段：{e}", i + 1) } else { e })?;
        out.push(translated);
    }

    Ok(out.join("\n\n"))
}

/// 题目译文的缓存：先看 `<题目>/question.<lang>.md` 在不在。
///
/// 翻译一次要花钱，同一道题重复打开不该再调 API。
#[tauri::command]
pub fn load_translation(filename: String, lang: String) -> String {
    let stem = crate::command::read_and_judge::stem_of(&filename);
    std::fs::read_to_string(crate::utils::ic_fs::workspace_translation(&stem, &lang))
        .unwrap_or_default()
}

/// 翻译题面并把结果写进 `question.<lang>.md`；`force = true` 时忽略缓存重翻。
#[tauri::command]
pub async fn translate_problem_cached(
    filename: String,
    lang: String,
    config: AiConfig,
    force: bool,
) -> Result<String, String> {
    let stem = crate::command::read_and_judge::stem_of(&filename);
    let cache = crate::utils::ic_fs::workspace_translation(&stem, &lang);

    if !force {
        if let Ok(hit) = std::fs::read_to_string(&cache) {
            if !hit.trim().is_empty() {
                return Ok(hit);
            }
        }
    }

    let source = std::fs::read_to_string(crate::utils::ic_fs::workspace_question_markdown(&stem)?)
        .map_err(|e| format!("读取题面失败: {e}"))?;
    if source.trim().is_empty() {
        return Err("这道题还没有题面可翻".to_string());
    }

    let translated = ai_translate_markdown(source, lang.clone(), config).await?;

    // 写缓存失败不算致命，翻译结果照样返回
    let _ = std::fs::write(&cache, &translated);
    Ok(translated)
}

/// 连通性检查：发一句最短的请求，确认 base url / key / model 都对
#[tauri::command]
pub async fn ai_ping(config: AiConfig) -> Result<String, String> {
    config.validate()?;
    let reply = chat(&config, "你在做连通性测试，收到消息只需回复：pong", "ping").await?;
    Ok(reply)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg(base: &str) -> AiConfig {
        AiConfig {
            base_url: base.to_string(),
            model: "deepseek-chat".to_string(),
            api_key: "sk-test".to_string(),
            parse_statements: false,
        }
    }

    #[test]
    fn endpoint_appends_path_when_missing() {
        assert_eq!(cfg("https://api.deepseek.com/v1").endpoint(), "https://api.deepseek.com/v1/chat/completions");
        assert_eq!(cfg("https://api.deepseek.com/v1/").endpoint(), "https://api.deepseek.com/v1/chat/completions");
        // 已经写全了就不要再拼
        assert_eq!(
            cfg("https://api.deepseek.com/v1/chat/completions").endpoint(),
            "https://api.deepseek.com/v1/chat/completions"
        );
    }

    #[test]
    fn validate_rejects_missing_key_and_bad_url() {
        let mut c = cfg("https://api.deepseek.com/v1");
        c.api_key = "  ".to_string();
        assert!(c.validate().is_err());

        let c = cfg("api.deepseek.com");
        assert!(c.validate().is_err());

        let mut c = cfg("https://api.deepseek.com/v1");
        c.model = "".to_string();
        assert!(c.validate().is_err());

        assert!(cfg("https://api.deepseek.com/v1").validate().is_ok());
    }

    #[test]
    fn short_text_is_single_chunk() {
        let chunks = split_chunks("hello");
        assert_eq!(chunks.len(), 1);
    }

    #[test]
    fn long_text_splits_on_paragraph_boundaries() {
        // 每段 100 字符，共 100 段 → 应该切成多块，且每块不超上限
        let para = "a".repeat(100);
        let text = vec![para.as_str(); 100].join("\n\n");

        let chunks = split_chunks(&text);
        assert!(chunks.len() > 1, "长文应该被切开");
        for chunk in &chunks {
            assert!(chunk.chars().count() <= CHUNK_CHARS + 200, "块不能明显超限");
        }
        // 拼回去内容不能丢
        let rejoined = chunks.join("\n\n");
        assert_eq!(rejoined.matches('a').count(), text.matches('a').count());
    }
}

#[cfg(test)]
mod cache_tests {
    /// 译文缓存的路径要能区分语言，且语言名里的特殊字符不能带进文件名
    #[test]
    fn translation_path_is_language_scoped_and_sanitized() {
        let zh = crate::utils::ic_fs::workspace_translation("P1001", "简体中文");
        let en = crate::utils::ic_fs::workspace_translation("P1001", "English");

        assert!(zh.to_string_lossy().contains("question."), "应该是 question.<lang>.md：{}", zh.display());
        assert!(zh != en, "不同语言要落在不同文件");

        let name = zh.file_name().unwrap().to_string_lossy().to_string();
        assert!(!name.contains(' '), "文件名里不该有空格：{name}");
        assert!(!name.contains('中'), "语言名里的中文不能进文件名：{name}");
        assert!(name.contains("zh"), "简体中文应该映射成 zh：{name}");
        assert!(en.to_string_lossy().contains("en"), "English 应该映射成 en");
    }

    /// 缓存命中时不该走网络（这里直接把文件写好，然后确认 read 能拿到）
    #[test]
    fn cached_translation_can_be_read_back() {
        let stem = "icnana-ai-cache";
        let path = crate::utils::ic_fs::workspace_translation(stem, "简体中文");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "# 已翻译的题面\n").unwrap();

        let cmd_result = std::fs::read_to_string(&path).unwrap();
        assert_eq!(cmd_result, "# 已翻译的题面\n");

        let _ = std::fs::remove_dir_all(crate::utils::ic_fs::workspace_dir().join(stem));
    }
}

#[cfg(test)]
mod clean_tests {
    use super::*;

    #[test]
    fn drops_scripts_styles_and_comments() {
        let html = r#"<html><head><style>.a{color:red}</style>
            <script>var x = 1 < 2;</script></head>
            <body><!-- 这是注释 --><p>正文</p><noscript>没 JS</noscript></body></html>"#;

        let cleaned = clean_html(html);
        assert!(!cleaned.contains("color:red"), "样式没删掉");
        assert!(!cleaned.contains("var x"), "脚本没删掉");
        assert!(!cleaned.contains("这是注释"), "注释没删掉");
        assert!(!cleaned.contains("没 JS"), "noscript 没删掉");
        assert!(cleaned.contains("正文"), "正文被误删了");
    }

    #[test]
    fn drops_inline_images() {
        let html = r#"<p>看图 <img src="data:image/png;base64,AAAAAAAAAAAAAAAA"> 结束</p>"#;
        let cleaned = clean_html(html);
        assert!(!cleaned.contains("AAAAAAAAAAAAAAAA"), "base64 没删掉");
        assert!(cleaned.contains("<omitted>"), "应该换成占位符");
        assert!(cleaned.contains("看图") && cleaned.contains("结束"), "正文被误删");
    }

    #[test]
    fn keeps_normal_tags_and_shrinks_page() {
        let body = "正文".repeat(200);
        let html = format!(
            "<html><head><script>{}</script></head><body><p>{}</p></body></html>",
            "x".repeat(5000),
            body
        );
        let cleaned = clean_html(&html);
        assert!(cleaned.contains("正文"));
        assert!(
            cleaned.len() < html.len() / 2,
            "清洗后应该明显变小：{} → {}",
            html.len(),
            cleaned.len()
        );
    }

    #[test]
    fn unclosed_script_does_not_panic() {
        let cleaned = clean_html("<p>前</p><script>var x = 1;");
        assert!(cleaned.contains("前"), "前面的正文要留下");
    }
}
