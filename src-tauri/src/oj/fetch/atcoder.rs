//! AtCoder 题面抓取。
//!
//! 早先是「开一个隐藏 webview → 注入 JS → 跳到假域名把数据带回来」，
//! 这套依赖隐藏窗口能正常执行 JS，在 WebKitGTK 上时好时坏；一旦页面上
//! 没有 `#task-statement`，JS 里只 console.error，Rust 端什么都收不到，
//! 表现就是「点了没反应」，连失败原因都看不到。
//!
//! 现在改成后端直接发 HTTP + scraper 解析：AtCoder 的题面是服务端渲染的
//! 静态 HTML，不需要浏览器；出错也能明确告诉用户原因。

use tauri::{AppHandle, Emitter};

use crate::utils::ic_fs;

const USER_AGENT: &str =
    "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120 Safari/537.36";

/// 抓题面并在后台线程里落盘，成功/失败都发事件给前端
pub fn spawn_atcoder_fetcher(app: AppHandle, url: String, stem: String) {
    crate::oj::parser::emit_stage("fetching", "正在抓取 AtCoder 题面…");
    std::thread::spawn(move || match fetch_raw(&url) {
        Ok(html) => {
            let dir = ic_fs::workspace_dir().join(&stem);
            if let Err(e) = std::fs::create_dir_all(&dir) {
                emit_error(&app, &format!("创建题目目录失败: {e}"));
                return;
            }

            // 原始页面留档：换解析器 / 重新解析都不用再抓
            let _ = std::fs::write(ic_fs::workspace_question_raw(&stem), &html);

            let markdown = match crate::oj::parser::markdown_from_page(&html, Some("atcoder"), &stem) {
                Ok(md) => md,
                Err(e) => {
                    emit_error(&app, &e);
                    return;
                }
            };

            match std::fs::write(dir.join("question.md"), &markdown) {
                Ok(_) => {
                    println!("✅ [AtCoder] {} 题面已保存（{} 字节）", stem, markdown.len());
                    let _ = app.emit("markdown_updated", stem);
                }
                Err(e) => emit_error(&app, &format!("写入题面失败: {e}")),
            }
        }
        Err(e) => {
            eprintln!("❌ [AtCoder] {stem} 抓取失败: {e}");
            emit_error(&app, &e);
        }
    });
}

fn emit_error(app: &AppHandle, message: &str) {
    let _ = app.emit("problem-fetch-failed", message.to_string());
}

/// 只负责把页面抓下来（解析交给 `oj::parser`）
pub fn fetch_raw(url: &str) -> Result<String, String> {
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .user_agent(USER_AGENT)
        .build()
        .map_err(|e| format!("创建 HTTP 客户端失败: {e}"))?;

    let resp = client
        .get(url)
        .send()
        .map_err(|e| format!("请求 AtCoder 失败: {e}"))?;

    let status = resp.status();
    if !status.is_success() {
        return Err(format!("AtCoder 返回 {status}（题目可能需要登录或已删除）"));
    }

    resp.text().map_err(|e| format!("读取页面失败: {e}"))
}

