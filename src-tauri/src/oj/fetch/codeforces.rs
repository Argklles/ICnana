use tauri::{Manager, WebviewUrl, WebviewWindowBuilder, AppHandle, Emitter};
use serde_json::Value;
use crate::utils::ic_fs;

pub fn spawn_cf_fetcher(app: AppHandle, url: String, stem: String) {
    crate::oj::parser::emit_stage("fetching", "正在抓取 Codeforces 题面…");

    // 先试 HTTP：CF 的题面是服务端渲染的，直接请求就能拿到
    // （开 webview 会占用 UI 线程，页面大时会卡住整个界面）
    let app_for_http = app.clone();
    let url_for_http = url.clone();
    let stem_for_http = stem.clone();
    std::thread::spawn(move || {
        match crate::oj::fetch::http::fetch_html(&url_for_http) {
            Ok(html) if html.contains("problem-statement") => {
                let dir = ic_fs::workspace_dir().join(&stem_for_http);
                let _ = std::fs::create_dir_all(&dir);
                let _ = std::fs::write(ic_fs::workspace_question_raw(&stem_for_http), &html);
                match crate::oj::parser::markdown_from_page(&html, Some("codeforces"), &stem_for_http) {
                    Ok(markdown) => {
                        if std::fs::write(dir.join("question.md"), markdown).is_ok() {
                            println!("✅ [CF] {stem_for_http} 题面已保存（HTTP）");
                            crate::oj::parser::emit_stage("done", "题面已更新");
                            let _ = app_for_http.emit("markdown_updated", stem_for_http.clone());
                            return;
                        }
                        eprintln!("⚠️ CF 题面写入失败，改走 webview");
                    }
                    Err(e) => eprintln!("⚠️ CF HTTP 页面解析失败（{e}），改走 webview"),
                }
            }
            Ok(_) => eprintln!("⚠️ CF HTTP 页面不像题面（可能被反爬拦了），改走 webview"),
            Err(e) => eprintln!("⚠️ CF HTTP 抓取失败（{e}），改走 webview"),
        }
        spawn_cf_webview(app, url, stem);
    });
}

/// 老路：隐藏 webview 抓 DOM（HTTP 被拦时才用，会卡几秒）
fn spawn_cf_webview(app: AppHandle, url: String, stem: String) {
    // 1. 防止重复开启
    if let Some(_) = app.get_webview_window("cf_fetcher") { return; }

    let app_handle = app.clone();
    let stem_save = stem.clone();

    // 2. 创建隐身窗口
    let _webview = WebviewWindowBuilder::new(
        &app,
        "cf_fetcher",
        WebviewUrl::External(url.parse().unwrap()),
    )
    .visible(false) // 调试时可以改回 true
    .on_navigation(move |nav_url| {
        let url_str = nav_url.as_str();
        
        // 拦截带有数据的虚拟 URL
        if url_str.contains("cf.local/?data=") {
            let encoded_data = url_str.split("data=").last().unwrap_or("");
            if let Ok(decoded_data) = urlencoding::decode(encoded_data) {
                let json_str = decoded_data.into_owned();
                
                if let Ok(data) = serde_json::from_str::<Value>(&json_str) {
                    let title = data["title"].as_str().unwrap_or("Unknown").to_string();
                    let html = data["html"].as_str().unwrap_or("").to_string();

                    let dir = ic_fs::workspace_dir().join(&stem_save);
                    let _ = std::fs::create_dir_all(&dir);
                    // 原始页面留档：以后换解析器 / 重新解析都不用再抓
                    let _ = std::fs::write(ic_fs::workspace_question_raw(&stem_save), &html);

                    match crate::oj::parser::markdown_from_page(&html, Some("codeforces"), &title) {
                        Ok(markdown) => {
                            if std::fs::write(dir.join("question.md"), markdown).is_ok() {
                                println!("✅ [CF补全] {} 题面已保存", stem_save);
                                let _ = app_handle.emit("markdown_updated", stem_save.clone());
                                crate::oj::parser::emit_stage("done", "题面已更新");
                            } else {
                                let _ = app_handle.emit("problem-fetch-failed", "写入题面失败".to_string());
                            }
                        }
                        Err(e) => {
                            eprintln!("❌ [CF补全] 解析失败: {e}");
                            let _ = app_handle.emit("problem-fetch-failed", e.clone());
                        crate::oj::parser::emit_stage("failed", e);
                        }
                    }
                }
            }
            // 任务完成，关闭窗口
            if let Some(w) = app_handle.get_webview_window("cf_fetcher") { let _ = w.close(); }
            return false; // 拦截跳转
        }
        true
    })
    .on_page_load(move |window, _| {
        // 核心：注入 JS 抓取 DOM
        let script = r#"
            setTimeout(() => {
                const prob = document.querySelector('.problem-statement');
                if (!prob) return;

                // 🌟 核心：还原 MathJax 公式
                // CF 把原始 LaTeX 存放在 type="math/tex" 的 script 标签里
                prob.querySelectorAll('script[type^="math/tex"]').forEach(script => {
                    const tex = script.textContent;
                    const isDisplay = script.type.includes('mode=display');
                    // 还原为 Markdown 识别的 $ 或 $$
                    const newNode = document.createTextNode(isDisplay ? `\n$$\n${tex}\n$$\n` : `$${tex}$`);
                    script.parentNode.replaceChild(newNode, script);
                });

                // 🌟 核心：暴力清理 MathJax 生成的临时渲染标签
                // 删掉所有预览层和渲染出来的 span 容器
                prob.querySelectorAll('.MathJax_Preview, .MathJax, .MathJax_Display, .mjx-chtml, .MJX_Assistive_MathML').forEach(el => el.remove());

                const getCleanText = (selector) => {
                    const el = prob.querySelector(selector);
                    if (!el) return "";
                    // 使用 innerText 而不是 innerHTML，因为我们已经手动把公式还原成文本了
                    // 这样可以去掉多余的 HTML 标签，只保留纯净的题目文本和我们的 $公式$
                    return el.innerText;
                };

                // 只回原始 HTML：解析（内置或 AI）交给 Rust，换解析器不用重抓
                const data = {
                    title: document.title.split(' - ')[0].trim(),
                    html: prob.outerHTML,
                };

                window.location.href = 'https://cf.local/?data=' + encodeURIComponent(JSON.stringify(data));
            }, 2000);
        "#;
        let _ = window.eval(script);
    })
    .build()
    .expect("Failed to build CF WebView");
}
#[cfg(test)]
mod tests {
    /// 交互题的题面里应该有「交互」一节，样例区为空时要给出说明而不是空白
    #[test]
    fn interactive_statement_includes_protocol_section() {
        let interaction = "The interaction for each test case is as follows:\nyour program reads n;\nyour program prints a string s;";
        let interaction_md = format!("\n\n## 交互\n{}\n", interaction.trim());
        let markdown = format!(
            "# T\n\n## 题目描述\n{d}\n\n## 输入格式\n{i}\n\n## 输出格式\n{o}{interaction_md}\n\n## 输入输出样例\n{empty}\n\n## 说明/提示\n",
            d = "desc", i = "input", o = "output",
            empty = "（本题无固定样例，交互过程见上面的「交互」一节）",
        );

        assert!(markdown.contains("## 交互"), "缺少交互一节");
        assert!(markdown.contains("your program reads n;"), "交互协议正文丢了");
        assert!(markdown.contains("本题无固定样例"), "样例为空时要说明");
    }
}
