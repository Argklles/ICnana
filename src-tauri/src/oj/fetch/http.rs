//! 直接发 HTTP 取页面。
//!
//! 大多数 OJ 的题面是服务端渲染的，用不着开浏览器——HTTP 快、不占 UI 线程、
//! 出错也好诊断。只有前端渲染的站（洛谷）或需要过反爬的站（CF）才用 webview。
//!
//! 通用抓取器会先试这里，失败了再回退 webview，避免「点一下卡三秒」。

use crate::utils::ic_fs;

const USER_AGENT: &str =
    "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120 Safari/537.36";

/// 只取 HTML，不做解析
pub fn fetch_html(url: &str) -> Result<String, String> {
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .user_agent(USER_AGENT)
        .build()
        .map_err(|e| format!("创建 HTTP 客户端失败: {e}"))?;

    let resp = client.get(url).send().map_err(|e| format!("请求失败: {e}"))?;
    let status = resp.status();
    if !status.is_success() {
        return Err(format!("页面返回 {status}"));
    }
    resp.text().map_err(|e| format!("读取页面失败: {e}"))
}

/// 带 cookie 的抓取：有些站（洛谷）第一次请求会 302 设 cookie，
/// 必须跟着存下来再请求一次才能拿到真正的页面。
pub fn fetch_html_with_cookies(url: &str) -> Result<String, String> {
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .user_agent(USER_AGENT)
        .cookie_store(true)
        .build()
        .map_err(|e| format!("创建 HTTP 客户端失败: {e}"))?;

    let resp = client.get(url).send().map_err(|e| format!("请求失败: {e}"))?;
    let status = resp.status();
    if !status.is_success() {
        return Err(format!("页面返回 {status}"));
    }
    resp.text().map_err(|e| format!("读取页面失败: {e}"))
}

/// 「先 HTTP，抓不到再 webview」的通用路径。
///
/// 抓成功就直接解析落盘；失败（比如洛谷那种前端渲染的站，HTTP 拿到的是空壳）
/// 再退回隐藏 webview。
pub fn spawn_http_then_webview(app: tauri::AppHandle, url: String, stem: String) {
    use tauri::Emitter;

    let app_for_thread = app.clone();
    std::thread::spawn(move || {
        crate::oj::parser::emit_stage("fetching", "正在抓取题面页面…");

        match fetch_html(&url) {
            Ok(html) if looks_like_statement(&html) => {
                let dir = ic_fs::workspace_dir().join(&stem);
                let _ = std::fs::create_dir_all(&dir);
                let _ = std::fs::write(ic_fs::workspace_question_raw(&stem), &html);

                match crate::oj::parser::markdown_from_page(&html, None, &stem) {
                    Ok(markdown) => {
                        if std::fs::write(dir.join("question.md"), markdown).is_ok() {
                            println!("✅ [HTTP 抓取] {stem} 题面已保存");
                            crate::oj::parser::emit_stage("done", "题面已更新");
                            let _ = app_for_thread.emit("markdown_updated", stem.clone());
                        }
                    }
                    Err(e) => {
                        // 解析失败也可能是页面太瘦（前端渲染），交给 webview 再来一次
                        eprintln!("⚠️ HTTP 页面解析失败（{e}），改走 webview");
                        crate::oj::fetch::generic::spawn_generic_fetcher(app, url, stem);
                    }
                }
            }
            Ok(_) => {
                eprintln!("⚠️ HTTP 拿到的页面不像题面（可能需要 JS 渲染），改走 webview");
                crate::oj::fetch::generic::spawn_generic_fetcher(app, url, stem);
            }
            Err(e) => {
                eprintln!("⚠️ HTTP 抓取失败（{e}），改走 webview");
                crate::oj::fetch::generic::spawn_generic_fetcher(app, url, stem);
            }
        }
    });
}

/// 判断 HTTP 拿到的页面是不是「有货」的题面页：
/// 太短、或者满屏只有「请开启 JavaScript」这类，就说明得靠浏览器。
fn looks_like_statement(html: &str) -> bool {
    if html.len() < 2000 {
        return false;
    }
    let lower = html.to_ascii_lowercase();
    // 常见的前端渲染空壳标志
    const SHELL_MARKERS: [&str; 4] = [
        "please enable javascript",
        "you need to enable javascript",
        "enable javascript to run this app",
        "请开启 javascript",
    ];
    if SHELL_MARKERS.iter().any(|m| lower.contains(m)) {
        return false;
    }
    // 至少要有一段像正文的结构
    lower.contains("<p") || lower.contains("<pre") || lower.contains("<h1") || lower.contains("<h2")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiny_page_is_not_a_statement() {
        assert!(!looks_like_statement("<html></html>"));
    }

    #[test]
    fn js_shell_is_not_a_statement() {
        let page = format!(
            "<html><body><p>Please enable JavaScript to continue.</p>{}</body></html>",
            "x".repeat(3000)
        );
        assert!(!looks_like_statement(&page));
    }

    #[test]
    fn real_statement_page_passes() {
        let page = format!(
            "<html><body><h1>A. Test</h1><p>{}</p></body></html>",
            "正文".repeat(2000)
        );
        assert!(looks_like_statement(&page));
    }
}
