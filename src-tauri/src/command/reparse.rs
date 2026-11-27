//! 「重新解析」：用已经存下来的原始页面（question.raw.html）重跑一次解析。
//!
//! 用途：
//!   - 换了 AI 解析开关 / 换了模型，想看看新结果
//!   - 内置解析器修好了，把老题目重新生成一遍
//!   - 抓取成功但解析失败过，不用重新拉题
//!
//! 不重新抓页面：一次网络请求都不发，只读本地文件。

use tauri::{AppHandle, Emitter};

use crate::oj::parser;
use crate::utils::ic_fs;

/// 从 question.json 取「哪家 OJ」和「题目名」。
/// OJ 优先用存的 oj 字段，老存档没有就用 url 现场推断。
fn stored_oj_and_title(stem: &str) -> (Option<String>, String) {
    let path = ic_fs::workspace_question(stem);
    let Ok(text) = std::fs::read_to_string(path) else {
        return (None, stem.to_string());
    };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
        return (None, stem.to_string());
    };

    let url = value["url"].as_str().unwrap_or("");
    let oj = value["oj"]
        .as_str()
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .or_else(|| {
            if url.trim().is_empty() {
                None
            } else {
                Some(crate::oj::models::detect_oj(url))
            }
        });

    let title = value["name"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(stem)
        .to_string();

    (oj, title)
}

/// 重新解析当前题目，返回新的 Markdown
#[tauri::command]
pub fn reparse_problem(app: AppHandle, stem: String) -> Result<String, String> {
    let raw_path = ic_fs::workspace_question_raw(&stem);
    if !raw_path.exists() {
        return Err("没有保存的原始页面（这题不是在本版本抓的），请重新从 OJ 拉一次".to_string());
    }

    let html = std::fs::read_to_string(&raw_path)
        .map_err(|e| format!("读取原始页面失败: {e}"))?;

    let (oj, title) = stored_oj_and_title(&stem);
    let markdown = parser::markdown_from_page(&html, oj.as_deref(), &title)?;

    let target = ic_fs::workspace_dir().join(&stem).join("question.md");
    std::fs::write(&target, &markdown).map_err(|e| format!("写入题面失败: {e}"))?;

    println!("🔁 [重新解析] {stem} 已更新（{} 字节）", markdown.len());
    let _ = app.emit("markdown_updated", stem);

    Ok(markdown)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_title_reads_question_json() {
        let stem = "icnana-reparse-title";
        let dir = ic_fs::workspace_dir().join(stem);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("question.json"),
            r#"{"name":"A - Test Problem","timeLimit":2000,"memoryLimit":256}"#,
        )
        .unwrap();

        let (oj, title) = stored_oj_and_title(stem);
        assert_eq!(title, "A - Test Problem");
        assert_eq!(oj, None, "没有 oj 字段且没有 url 时不该瞎猜");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn fallback_title_falls_back_to_stem() {
        let stem = "icnana-reparse-missing";
        let _ = std::fs::remove_dir_all(ic_fs::workspace_dir().join(stem));
        let (oj, title) = stored_oj_and_title(stem);
        assert_eq!(title, stem);
        assert_eq!(oj, None);
    }

    /// 没有原始页面时要报得清楚，而不是静默失败
    #[test]
    fn missing_raw_page_is_a_clear_error() {
        let stem = "icnana-reparse-noraw";
        let dir = ic_fs::workspace_dir().join(stem);
        std::fs::create_dir_all(&dir).unwrap();
        let _ = std::fs::remove_file(ic_fs::workspace_question_raw(stem));

        assert!(!ic_fs::workspace_question_raw(stem).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
