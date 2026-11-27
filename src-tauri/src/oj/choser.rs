use tauri::AppHandle;

use crate::oj::models::*;

/// CC 载荷落盘之后的「补全题面」分发。
/// OJ 识别统一走 models::detect_oj，避免这里再写一份 if-else。
pub fn dispatch_extra_logic(app: AppHandle, payload: CCPayload, stem: String) {
    let url = payload.url.clone();
    println!("🔍 分发器已启动，检测 URL: {}", url);

    // 开了 AI 解析：解析跟 OJ 无关，但**抓取**还是挑便宜的方式——
    // 已知 OJ 用各自的抓取器（AtCoder 直接 HTTP，CF/洛谷本来就要 webview）；
    // 没写过的 OJ 走「先 HTTP，不行再 webview」，避免一上来就开浏览器把界面卡住
    if crate::command::ai::active_ai_config().is_some() && detect_oj(&url) == "other" {
        println!("🤖 已开启 AI 解析，陌生 OJ 走通用抓取：{}", url);
        crate::oj::fetch::http::spawn_http_then_webview(app, url, stem);
        return;
    }

    match detect_oj(&url).as_str() {
        "luogu" => {
            // 洛谷的题面靠 WebView 探针补全，需要 PID（P1000）
            if let Some(pid) = url
                .split('/')
                .last()
                .and_then(|s| s.split('?').next())
                .filter(|s| !s.is_empty())
            {
                println!("🔍 检测到洛谷题目，启动 WebView 补全: {}", pid);
                crate::oj::fetch::luogu::spawn_luogu_fetcher(app, pid.to_string(), stem);
            }
        }
        "codeforces" => {
            println!("🔍 检测到 Codeforces 题目，执行 CF 补全...");
            crate::oj::fetch::codeforces::spawn_cf_fetcher(app, url.clone(), stem);
        }
        "atcoder" => {
            println!("🔍 检测到 AtCoder 题目，执行 AtCoder 补全...");
            crate::oj::fetch::atcoder::spawn_atcoder_fetcher(app, url.clone(), stem);
        }
        // 没写过的 OJ：没有内置解析器，只能提示用户（开 AI 解析会走上面那条通用路径）
        other => {
            if crate::command::ai::active_ai_config().is_some() {
                crate::oj::fetch::http::spawn_http_then_webview(app, url, stem);
            } else {
                println!("ℹ️ 还没有 {other} 的内置解析器，也没开 AI 解析，跳过题面抓取：{url}");
            }
        }
    }
}
