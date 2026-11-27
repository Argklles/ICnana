//! 通用抓取器：任何 OJ 都能用。
//!
//! 专用抓取器（CF / AtCoder）是为了绕各自的反爬和页面结构；
//! 换一家没写过的 OJ 时，这里不猜结构，只把整页 HTML 抓下来，
//! 解析交给上层（AI 解析，或认出 OJ 后走内置解析器）。
//!
//! 有了它，「开了 AI 解析」就能覆盖任意 OJ——解析不再依赖我们写过哪家。

use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

use crate::utils::ic_fs;

const WINDOW_LABEL: &str = "generic_fetcher";

/// 单页最多留这么多字符，避免把整站 JS 都塞进题目文件
const MAX_HTML: usize = 400_000;

pub fn spawn_generic_fetcher(app: AppHandle, url: String, stem: String) {
    if app.get_webview_window(WINDOW_LABEL).is_some() {
        return;
    }
    crate::oj::parser::emit_stage("fetching", "正在抓取题面页面…");

    let app_handle = app.clone();
    let stem_save = stem.clone();

    let _ = WebviewWindowBuilder::new(&app, WINDOW_LABEL, WebviewUrl::External(url.parse().unwrap()))
        .visible(false)
        .on_navigation(move |nav_url| {
            let url_str = nav_url.as_str();
            if !url_str.contains("icnana.local/?data=") {
                return true;
            }

            let encoded = url_str.split("data=").last().unwrap_or("");
            if let Ok(decoded) = urlencoding::decode(encoded) {
                match serde_json::from_str::<serde_json::Value>(&decoded) {
                    Ok(data) => {
                        let title = data["title"].as_str().unwrap_or("").to_string();
                        let html: String = data["html"]
                            .as_str()
                            .unwrap_or("")
                            .chars()
                            .take(MAX_HTML)
                            .collect();

                        let dir = ic_fs::workspace_dir().join(&stem_save);
                        let _ = std::fs::create_dir_all(&dir);
                        let _ = std::fs::write(ic_fs::workspace_question_raw(&stem_save), &html);

                        let fallback_title = if title.trim().is_empty() { stem_save.clone() } else { title };
                        match crate::oj::parser::markdown_from_page(&html, None, &fallback_title) {
                            Ok(markdown) => {
                                if std::fs::write(dir.join("question.md"), markdown).is_ok() {
                                    println!("✅ [通用抓取] {} 题面已保存", stem_save);
                                    let _ = app_handle.emit("markdown_updated", stem_save.clone());
                                crate::oj::parser::emit_stage("done", "题面已更新");
                                }
                            }
                            Err(e) => {
                                eprintln!("❌ [通用抓取] {} 解析失败: {e}", stem_save);
                                let _ = app_handle.emit("problem-fetch-failed", e.clone());
                        crate::oj::parser::emit_stage("failed", e);
                            }
                        }
                    }
                    Err(e) => {
                        let _ = app_handle.emit("problem-fetch-failed", format!("页面数据解析失败: {e}"));
                    }
                }
            }

            if let Some(w) = app_handle.get_webview_window(WINDOW_LABEL) {
                let _ = w.close();
            }
            false
        })
        .on_page_load(move |window, _| {
            // 等页面把内容渲染出来（不少 OJ 是前端渲染）
            let script = r#"
                setTimeout(() => {
                    try {
                        const title = document.title.split(' - ')[0].trim();
                        const html = document.body ? document.body.outerHTML : document.documentElement.outerHTML;
                        window.location.href = 'https://icnana.local/?data=' +
                            encodeURIComponent(JSON.stringify({ title, html }));
                    } catch (e) {
                        window.location.href = 'https://icnana.local/?data=' +
                            encodeURIComponent(JSON.stringify({ title: '', html: '' }));
                    }
                }, 2500);
            "#;
            let _ = window.eval(script);
        })
        .build();
}
