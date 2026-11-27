//! 洛谷题面抓取。
//!
//! 洛谷的题面是前端渲染的，页面里塞着 `lentille-context` JSON，所以必须用
//! 真实浏览器把页面跑起来才能拿到完整 DOM —— 仍走隐藏 webview。
//!
//! 但只做「抓」这一件事：抓到原始 HTML 存下来，解析交给 `oj::parser`
//! （所以洛谷现在也支持 AI 解析和「重新解析」了）。

use tauri::{Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

use crate::utils::ic_fs;

const WINDOW_LABEL: &str = "luogu_fetcher";

pub fn spawn_luogu_fetcher(app: tauri::AppHandle, pid: String, stem: String) {
    crate::oj::parser::emit_stage("fetching", "正在抓取洛谷题面…");

    // 先试 HTTP：洛谷把题目数据塞在页面里的 lentille-context JSON 中，
    // 带 cookie 请求一次就能拿到，不用开 webview（开 webview 会卡住界面）
    let app_for_http = app.clone();
    let stem_for_http = stem.clone();
    let pid_for_http = pid.clone();
    std::thread::spawn(move || {
        let url = format!("https://www.luogu.com.cn/problem/{pid_for_http}");
        if let Ok(html) = crate::oj::fetch::http::fetch_html_with_cookies(&url) {
            if html.contains("lentille-context") {
                let dir = ic_fs::workspace_dir().join(&stem_for_http);
                let _ = std::fs::create_dir_all(&dir);
                let _ = std::fs::write(ic_fs::workspace_question_raw(&stem_for_http), &html);
                match crate::oj::parser::markdown_from_page(&html, Some("luogu"), &stem_for_http) {
                    Ok(markdown) => {
                        if std::fs::write(dir.join("question.md"), markdown).is_ok() {
                            println!("✅ [洛谷] {stem_for_http} 题面已保存（HTTP）");
                            crate::oj::parser::emit_stage("done", "题面已更新");
                            let _ = app_for_http.emit("markdown_updated", stem_for_http.clone());
                            return;
                        }
                        eprintln!("⚠️ 洛谷题面写入失败，改走 webview");
                    }
                    Err(e) => eprintln!("⚠️ 洛谷 HTTP 页面解析失败（{e}），改走 webview"),
                }
            } else {
                eprintln!("⚠️ 洛谷 HTTP 页面里没有题目数据，改走 webview");
            }
        } else {
            eprintln!("⚠️ 洛谷 HTTP 抓取失败，改走 webview");
        }
        spawn_luogu_webview(app, pid, stem);
    });
}

/// 老路：开隐藏 webview 把页面跑起来再抓 DOM（HTTP 拿不到时才用，会卡几秒）
fn spawn_luogu_webview(app: tauri::AppHandle, pid: String, stem: String) {
    if app.get_webview_window(WINDOW_LABEL).is_some() {
        return;
    }

    let url = format!("https://www.luogu.com.cn/problem/{pid}");
    let app_handle = app.clone();

    let _ = WebviewWindowBuilder::new(&app, WINDOW_LABEL, WebviewUrl::External(url.parse().unwrap()))
        .visible(false)
        .on_navigation(move |nav_url| {
            let url_str = nav_url.as_str();
            if !url_str.contains("luogu.local/?data=") {
                return true;
            }

            let encoded = url_str.split("data=").last().unwrap_or("");
            if let Ok(decoded) = urlencoding::decode(encoded) {
                let html = decoded.into_owned();

                let dir = ic_fs::workspace_dir().join(&stem);
                let _ = std::fs::create_dir_all(&dir);
                // 原始页面留档：换解析器 / 重新解析都不用再抓
                let _ = std::fs::write(ic_fs::workspace_question_raw(&stem), &html);

                match crate::oj::parser::markdown_from_page(&html, Some("luogu"), &stem) {
                    Ok(markdown) => {
                        if std::fs::write(dir.join("question.md"), markdown).is_ok() {
                            println!("✅ [洛谷] {} 题面已保存", stem);
                            let _ = app_handle.emit("markdown_updated", stem.clone());
                            crate::oj::parser::emit_stage("done", "题面已更新");
                        }
                    }
                    Err(e) => {
                        eprintln!("❌ [洛谷] {} 解析失败: {e}", stem);
                        let _ = app_handle.emit("problem-fetch-failed", e.clone());
                        crate::oj::parser::emit_stage("failed", e);
                    }
                }
            }

            if let Some(w) = app_handle.get_webview_window(WINDOW_LABEL) {
                let _ = w.close();
            }
            false
        })
        .on_page_load(move |window, _| {
            let _ = window.eval(
                "
                setTimeout(() => {
                    const content = document.documentElement.outerHTML;
                    window.location.href = 'https://luogu.local/?data=' + encodeURIComponent(content);
                }, 1200);
                ",
            );
        })
        .build();
}
