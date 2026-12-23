//! 题面解析入口：把抓到的原始 HTML 变成 Markdown。
//!
//! 两条路：
//!   1. 用户开了「AI 解析题面」并且填了 key → 交给模型（页面结构变了也不用改代码）
//!   2. 否则走内置解析器（按 OJ 认出页面结构，快、免费、离线可用）
//!
//! AI 失败时自动回退内置解析器——拉题不能因为模型抽风就整个失败。

use std::sync::OnceLock;

use tauri::{AppHandle, Emitter};

use crate::command::ai;
use crate::oj::parse::atcoder;
use crate::oj::parse::codeforces;
use crate::oj::parse::luogu;

/// 抓题进度：抓取线程拿不到 UI，只能靠事件推给前端
static PROGRESS_APP: OnceLock<AppHandle> = OnceLock::new();

pub fn init_progress(app: AppHandle) {
    let _ = PROGRESS_APP.set(app);
}

/// stage: fetching / parsing / ai / builtin / done / failed
pub fn emit_stage(stage: &str, message: impl Into<String>) {
    if let Some(app) = PROGRESS_APP.get() {
        let _ = app.emit(
            "problem-fetch-status",
            serde_json::json!({ "stage": stage, "message": message.into() }),
        );
    }
}

/// 只在拿不到 OJ 信息时才靠页面特征猜（老存档 / 手动导入的页面）
fn sniff_oj(html: &str) -> &'static str {
    if html.contains("task-statement") {
        "atcoder"
    } else if html.contains("problem-statement") {
        "codeforces"
    } else {
        "unknown"
    }
}

/// 原始页面 → Markdown。
///
/// `oj` 是拉题时就已经知道的信息（CC 的 url 里就有），不用再从 HTML 里嗅；
/// 只有重新解析老存档时才可能拿不到，那种情况再退化成 sniff。
pub fn markdown_from_page(
    html: &str,
    oj: Option<&str>,
    fallback_title: &str,
) -> Result<String, String> {
    if html.trim().is_empty() {
        return Err("拿到的页面是空的（可能需要登录，或页面结构变了）".to_string());
    }

    // 1) 开了 AI 解析就先试它
    if let Some(config) = ai::active_ai_config() {
        let cleaned = ai::clean_html(html);
        emit_stage("ai", format!("AI 解析中…（页面 {} KB → 清洗后 {} KB）", html.len() / 1024, cleaned.len() / 1024));
        match ai::parse_statement_blocking(html, &config) {
            Ok(markdown) if !markdown.trim().is_empty() => {
                println!("🤖 题面由 AI 解析（{} 字符 → {} 字符）", html.len(), markdown.len());
                emit_stage("done", "题面已更新");
                return Ok(ensure_title(markdown, fallback_title));
            }
            Ok(_) => eprintln!("⚠️ AI 返回空内容，回退内置解析器"),
            Err(e) => eprintln!("⚠️ AI 解析失败（{e}），回退内置解析器"),
        }
    }

    // 2) 内置解析器
    let oj = oj.unwrap_or_else(|| sniff_oj(html));
    emit_stage("builtin", format!("用内置解析器（{oj}）"));
    let markdown = match oj {
        "atcoder" => atcoder::parse_statement(html)?,
        "codeforces" => codeforces::parse(html)?,
        "luogu" => luogu::parse(html)?,
        other => {
            emit_stage("failed", format!("没有 {other} 的内置解析器"));
            return Err(format!(
                "还没有 {other} 的内置解析器，可以打开「用 AI 解析题面」试试"
            ));
        }
    };

    emit_stage("done", "题面已更新");
    Ok(ensure_title(markdown, fallback_title))
}

/// AI 有时会忘记输出 `# 标题`，这里补一下
fn ensure_title(markdown: String, fallback_title: &str) -> String {
    if markdown.trim_start().starts_with("# ") {
        markdown
    } else {
        format!("# {fallback_title}\n\n{markdown}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sniffs_atcoder_page() {
        assert_eq!(sniff_oj("<div id=\"task-statement\"></div>"), "atcoder");
    }

    #[test]
    fn sniffs_codeforces_page() {
        assert_eq!(sniff_oj("<div class=\"problem-statement\"></div>"), "codeforces");
    }

    /// 给了 OJ 就别再嗅 HTML：哪怕页面里同时出现另一家的特征，也按参数走
    #[test]
    fn explicit_oj_wins_over_sniffing() {
        let html = r#"<div class="problem-statement"><div class="header"><div class="title">T</div></div>
                      <div>desc</div><span>task-statement</span></div>"#;
        let md = markdown_from_page(html, Some("codeforces"), "T").expect("应当按 CF 解析");
        assert!(md.contains("# T"), "应按 CF 解析器处理：\n{md}");
    }

    #[test]
    fn unsupported_oj_is_a_clear_error() {
        let err = markdown_from_page("<html><body>x</body></html>", Some("nowcoder"), "T").unwrap_err();
        assert!(err.contains("nowcoder"), "错误要带上 OJ 名：{err}");
    }

    #[test]
    fn empty_page_is_a_clear_error() {
        assert!(markdown_from_page("   ", None, "T").is_err());
    }

    #[test]
    fn ai_output_without_title_gets_one() {
        let out = ensure_title("## 题目描述\n内容".to_string(), "A - Test");
        assert!(out.starts_with("# A - Test"));
    }
}
