//! 抓取层：只负责把题目的原始页面拿下来（存成 question.raw.html），不做解析。
//!
//! 分两种：
//!   - 专用抓取器（AtCoder 直接 HTTP、Codeforces 走隐藏 webview 过反爬）
//!   - 通用抓取器（任意 OJ，整页抓下来交给解析层）

pub mod atcoder;
pub mod codeforces;
pub mod generic;
pub mod http;
pub mod luogu;

/// 隐藏 webview 的兜底回收：到点还没收工就销毁，避免标签一直被占用、
/// 后续抓取被静默跳过（"拉取没反应"）。
pub fn schedule_window_cleanup(app: &tauri::AppHandle, label: &'static str, seconds: u64) {
    use tauri::Manager;
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(seconds)).await;
        let app2 = app.clone();
        let _ = app.run_on_main_thread(move || {
            if let Some(w) = app2.get_webview_window(label) {
                let _ = w.close();
            }
        });
    });
}

/// 在主线程创建隐藏 webview：Windows 上窗口创建必须回到主线程，
/// 否则从 worker 线程调用可能和主线程互等（表现为界面卡死）。
pub fn build_hidden_webview<F, G>(
    app: &tauri::AppHandle,
    label: &'static str,
    url: tauri::WebviewUrl,
    on_nav: F,
    on_load: G,
) -> Result<(), String>
where
    F: Fn(tauri::Url) -> bool + Send + 'static,
    G: Fn(tauri::WebviewWindow) + Send + Sync + 'static,
{
    use tauri::Manager;

    let app = app.clone();
    let handle = app.clone();
    handle
        .run_on_main_thread(move || {
            // 残留窗口先清掉
            if let Some(old) = app.get_webview_window(label) {
                let _ = old.close();
            }
            let result = tauri::WebviewWindowBuilder::new(&app, label, url)
            .visible(false)
            .focused(false)
            .on_navigation(move |u| on_nav(u.clone()))
            .on_page_load(move |window, _| on_load(window))
            .build();
        if let Err(e) = result {
            eprintln!("⚠️ 创建隐藏抓取窗口 {label} 失败: {e}");
        }
    })
    .map_err(|e| format!("投递主线程失败: {e}"))
}
