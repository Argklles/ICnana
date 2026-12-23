use axum::{extract::State, Json};
use tauri::{AppHandle, Manager, Emitter};

use crate::oj::models::CCPayload;
use crate::oj::{choser, get_cc};

/*
    Competitive Companion 数据打包传递
*/

#[derive(Clone)]
pub struct AppState {
    pub app_handle: AppHandle,
}

pub async fn handle_companion(
    State(state): State<AppState>,
    Json(payload): Json<CCPayload>,
) -> axum::http::StatusCode {
    let started = std::time::Instant::now();
    println!("🎉 收到新靶场情报: {} - {}", payload.group, payload.name);

    let app = state.app_handle.clone();

    // 1. 写文件放 blocking 线程：别占 tokio worker，出错也只影响这一次请求
    let payload_for_write = payload.clone();
    let stem = match tokio::task::spawn_blocking(move || get_cc::process_cc_payload(payload_for_write)).await {
        Ok(Ok(stem)) => stem,
        Ok(Err(e)) => {
            eprintln!("💥 处理并保存题目数据失败: {e}");
            return axum::http::StatusCode::INTERNAL_SERVER_ERROR;
        }
        Err(e) => {
            eprintln!("💥 落盘线程异常: {e}");
            return axum::http::StatusCode::INTERNAL_SERVER_ERROR;
        }
    };
    println!("💾 题目档案已落盘: {}（{:?}）", stem, started.elapsed());

    // 2. 策略分发：抓题面的补全逻辑（不阻塞响应）
    let app_for_dispatch = app.clone();
    let payload_clone = payload.clone();
    let stem_clone = stem.clone();
    tauri::async_runtime::spawn(async move {
        choser::dispatch_extra_logic(app_for_dispatch, payload_clone, stem_clone);
    });

    // 3. 通知前端加载新题目
    if let Err(e) = app.emit("oj_problem_received", stem) {
        eprintln!("💥 转发给前端失败: {e}");
        return axum::http::StatusCode::INTERNAL_SERVER_ERROR;
    }

    // 4. 窗口唤醒：必须投回主线程（不能在 worker 线程直接调窗口 API）
    let app_for_window = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(window) = app_for_window.get_webview_window("main") {
            let _ = window.unminimize();
            let _ = window.show();
            let _ = window.set_focus();
        }
    });

    println!("✅ 拉取请求处理完成（{:?}）", started.elapsed());
    axum::http::StatusCode::OK
}
