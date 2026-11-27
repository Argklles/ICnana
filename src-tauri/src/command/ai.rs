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

/// 翻译器的人设 + 约束。题面是 Markdown，模型很容易顺手「优化排版」，
/// 所以把不能动的东西逐条列出来。
const SYSTEM_PROMPT: &str = r#"你是竞赛编程（OI / ACM）题面的专业译者，长期翻译 Codeforces、ICPC、AtCoder、洛谷的题目。

请把用户发来的题面翻译成目标语言，严格遵循：

1. 只输出翻译后的 Markdown 正文，不要任何前言、结语、解释或「以下是翻译」之类的引导语。
2. 保持与原文完全一致的 Markdown 结构：标题层级、表格的竖线、列表缩进、引用块、分隔线、空行位置。
3. 以下内容原样保留，绝不翻译、不改写：
   - 所有数学公式：$...$、$$...$$、\(...\)、\[...\]
   - 代码围栏（```）及其内部所有内容
   - 变量名、函数名、常量、类型名、宏名
   - 样例的输入输出数据
   - URL、文件名、编译器参数
4. 专有名词按惯例处理：ICPC、Codeforces、SPJ、Interactive、subtask 等保留原文，必要时用括号补中文。
5. 术语统一：如 time limit → 时间限制，memory limit → 内存限制，test case → 测试点，submission → 提交。
6. 不补充原文没有的信息，不做解释性扩写，不修正原文的错误。
7. 如果某段是纯代码或纯公式，原样返回，不要加注释。"#;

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

/// 翻译一段 Markdown（不读写文件，纯通道测试也用它）
#[tauri::command]
pub async fn ai_translate_markdown(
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

        let mut c = cfg("api.deepseek.com");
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
