//! 对拍：不断生成小数据，拿标程和你的程序比输出，第一处不同就停。
//!
//! 复用「测试点生成」那套结构和规则，所以不用再配一遍：
//! 想跑小数据就把规则里的 n 调小，想覆盖不同形态就多加几条规则。

use std::fs;
use std::path::PathBuf;
use std::time::Instant;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};

use crate::command::gen::GenSettings;
use crate::compiler::cpp_gcc::{compile_code_with, compile_code_with_flags, run_binary, run_binary_args};
use crate::compiler::datagen::{self, FormOptions};
use crate::compiler::hidden_cmd::testlib_include_dir;
use crate::compiler::options::CompileOptions;
use crate::utils::ic_fs;

/// 对拍参数
#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct StressOptions {
    pub iterations: u32,
    /// 每组数据的时限（毫秒）；标程和选手程序各自都要在这个时间内跑完
    pub time_limit_ms: u64,
    /// 忽略行末空格和末尾空行（对拍惯例）
    #[serde(default = "default_ignore_ws")]
    pub ignore_trailing_ws: bool,
    /// 单组输入上限（字节）：超过就跳过，避免一组大数据把对拍拖死
    #[serde(default = "default_max_input")]
    pub max_input_bytes: u64,
}

fn default_max_input() -> u64 {
    200 * 1024
}

fn default_ignore_ws() -> bool {
    true
}

/// 第一处不一致的现场
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct StressMismatch {
    pub index: u32,
    pub seed: i64,
    pub input: String,
    pub expected: String,
    pub actual: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct StressResult {
    /// 实际跑完多少组
    pub done: u32,
    /// 第一处不一致（没发现就是 None）
    pub mismatch: Option<StressMismatch>,
    /// 中途出错的说明（编译失败、生成失败…）
    pub error: Option<String>,
    /// 因为太大/超时被跳过的组数
    pub skipped: u32,
    /// 是否被用户中途停止
    pub cancelled: bool,
    pub elapsed_ms: u64,
}

/// 对拍取消标志：前端点「停止」时置 true，循环里每轮检查一次
static CANCEL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[tauri::command]
pub fn cancel_stress() {
    CANCEL.store(true, std::sync::atomic::Ordering::SeqCst);
}

#[tauri::command]
pub async fn run_stress(
    app: AppHandle,
    stem: String,
    settings: GenSettings,
    options: StressOptions,
) -> Result<StressResult, String> {
    tauri::async_runtime::spawn_blocking(move || stress_blocking(app, stem, settings, options))
        .await
        .map_err(|e| format!("对拍线程异常: {e}"))?
}

fn stress_blocking(
    app: AppHandle,
    stem: String,
    settings: GenSettings,
    options: StressOptions,
) -> Result<StressResult, String> {
    let started = Instant::now();
    // 先复位：编译阶段就点「停止」也要生效
    CANCEL.store(false, std::sync::atomic::Ordering::SeqCst);
    ic_fs::ensure_workspace().map_err(|e| e.to_string())?;

    let plan = settings.count.max(1);
    let iterations = options.iterations.clamp(1, 1000).min(plan);
    let time_limit = options.time_limit_ms.clamp(100, 60_000);
    let form_mode = settings.mode.trim() == "form";

    let dir = ic_fs::workspace_dir().join(&stem);
    fs::create_dir_all(&dir).map_err(|e| format!("创建题目目录失败: {e}"))?;

    // ── 1. 准备三份程序 ──
    emit(&app, "compile", "编译你的程序…", None);

    let main_src = ic_fs::workspace_cpp(&stem);
    if !main_src.exists() {
        return Err("还没有 main.cpp".to_string());
    }
    let main_bin = ic_fs::workspace_bin(&stem);
    let opts = CompileOptions::from_settings(None);
    compile_code_with(&main_src, &main_bin, &opts)
        .map_err(|e| format!("你的程序编译失败：\n{e}"))?;

    if settings.std_code.trim().is_empty() {
        return Err("对拍需要标程：在「测试点生成 → 代码 → 标程」里写一份".to_string());
    }
    emit(&app, "compile", "编译标程…", None);
    fs::write(ic_fs::workspace_std_cpp(&stem), &settings.std_code)
        .map_err(|e| format!("保存 std.cpp 失败: {e}"))?;
    let std_bin = ic_fs::workspace_std_bin(&stem);
    let includes: Vec<PathBuf> = testlib_include_dir().into_iter().collect();
    compile_code_with_flags(&ic_fs::workspace_std_cpp(&stem), &std_bin, &opts, &includes, &[])
        .map_err(|e| format!("标程编译失败：\n{e}"))?;

    // 代码模式下还要编译生成器
    let gen_bin = if form_mode {
        None
    } else {
        if settings.gen_code.trim().is_empty() {
            return Err("代码模式下还没有写生成器（gen.cpp）".to_string());
        }
        emit(&app, "compile", "编译生成器…", None);
        fs::write(ic_fs::workspace_gen_cpp(&stem), &settings.gen_code)
            .map_err(|e| format!("保存 gen.cpp 失败: {e}"))?;
        let bin = ic_fs::workspace_gen_bin(&stem);
        compile_code_with_flags(
            &ic_fs::workspace_gen_cpp(&stem),
            &bin,
            &opts,
            &includes,
            &[],
        )
        .map_err(|e| format!("生成器编译失败：\n{e}"))?;
        Some(bin)
    };

    // ── 2. 逐组对拍 ──
    let max_input = options.max_input_bytes.max(1024);
    let mut skipped: u32 = 0;
    let mut last_emit = Instant::now() - std::time::Duration::from_millis(1000);

    for index in 1..=iterations {
        if CANCEL.load(std::sync::atomic::Ordering::SeqCst) {
            emit(&app, "done", &format!("已停止（跑到第 {index} 组）"), Some((index, iterations)));
            return Ok(StressResult {
                done: index - 1,
                mismatch: None,
                error: None,
                skipped,
                cancelled: true,
                elapsed_ms: started.elapsed().as_millis() as u64,
            });
        }

        let seed = settings.seed_base.wrapping_add(index as i64);
        let overrides = settings
            .rules
            .iter()
            .find(|rule| index >= rule.from && index <= rule.to)
            .map(|rule| rule.args.trim().to_string())
            .unwrap_or_default();

        // 进度按时间节流：至少隔 200ms 报一次（组数少时基本逐组可见）
        let now = Instant::now();
        if now.duration_since(last_emit).as_millis() >= 200 || index == iterations {
            last_emit = now;
            emit(
                &app,
                "running",
                &format!(
                    "第 {index}/{iterations} 组（种子 {seed}，已用 {:.1}s）",
                    started.elapsed().as_millis() as f64 / 1000.0
                ),
                Some((index, iterations)),
            );
        }

        // 2.1 造输入
        let input = match &gen_bin {
            None => datagen::generate(&FormOptions {
                fields: &settings.fields,
                overrides: &overrides,
                seed: seed as u64,
            })
            .map_err(|e| format!("第 {index} 组生成失败：{e}"))?,
            Some(bin) => {
                let args: Vec<String> = std::iter::once(seed.to_string())
                    .chain(std::iter::once(index.to_string()))
                    .chain(overrides.split_whitespace().map(|s| s.to_string()))
                    .collect();
                let (out, _, _) = run_binary_args(bin, "", &args, time_limit, 0)
                    .map_err(|e| format!("第 {index} 组生成器失败：{e}"))?;
                out.text
            }
        };

        if input.len() as u64 > max_input {
            skipped += 1;
            emit(
                &app,
                "skip",
                &format!(
                    "第 {index} 组输入 {} KB，超过 {} KB 上限，跳过（把规则里的规模调小）",
                    input.len() / 1024,
                    max_input / 1024
                ),
                Some((index, iterations)),
            );
            continue;
        }

        if input.trim().is_empty() {
            return Ok(StressResult {
                done: index - 1,
                mismatch: None,
                error: Some(format!("第 {index} 组生成器没有输出")),
                skipped,
                cancelled: false,
                elapsed_ms: started.elapsed().as_millis() as u64,
            });
        }

        // 2.2 标程算期望
        let expected = match run_binary(&std_bin, &input, time_limit, 0) {
            Ok((out, _, _)) => out.text,
            Err(e) => {
                // 标程自己挂了：说明这组数据太狠，跳过
                skipped += 1;
                emit(&app, "skip", &format!("第 {index} 组标程超时/出错（{e}），跳过"), Some((index, iterations)));
                continue;
            }
        };

        // 2.3 你的程序算实际
        let actual = match run_binary(&main_bin, &input, time_limit, 0) {
            Ok((out, _, _)) => out.text,
            Err(e) => {
                // 你的程序挂了一般就是要找的问题，直接报出来
                return Ok(StressResult {
                    done: index,
                    mismatch: Some(StressMismatch {
                        index,
                        seed,
                        input,
                        expected,
                        actual: format!("（运行失败）{e}"),
                    }),
                    error: None,
                    skipped,
                    cancelled: false,
                    elapsed_ms: started.elapsed().as_millis() as u64,
                });
            }
        };

        if !same_output(&expected, &actual, options.ignore_trailing_ws) {
            return Ok(StressResult {
                done: index,
                mismatch: Some(StressMismatch {
                    index,
                    seed,
                    input,
                    expected,
                    actual,
                }),
                error: None,
                skipped,
                cancelled: false,
                elapsed_ms: started.elapsed().as_millis() as u64,
            });
        }
    }

    emit(
        &app,
        "done",
        &format!(
            "{iterations} 组全部一致{}",
            if skipped > 0 {
                format!("（跳过 {skipped} 组）")
            } else {
                String::new()
            }
        ),
        Some((iterations, iterations)),
    );
    Ok(StressResult {
        done: iterations,
        mismatch: None,
        error: None,
        skipped,
        cancelled: false,
        elapsed_ms: started.elapsed().as_millis() as u64,
    })
}

/// 输出比较：默认忽略行末空格和末尾空行
pub fn same_output(expected: &str, actual: &str, ignore_trailing_ws: bool) -> bool {
    if ignore_trailing_ws {
        normalise(expected) == normalise(actual)
    } else {
        expected == actual
    }
}

fn normalise(text: &str) -> String {
    let mut lines: Vec<&str> = text.lines().map(|line| line.trim_end()).collect();
    while matches!(lines.last(), Some(line) if line.is_empty()) {
        lines.pop();
    }
    lines.join("\n")
}

fn emit(app: &AppHandle, stage: &str, message: &str, progress: Option<(u32, u32)>) {
    let payload = serde_json::json!({
        "stage": stage,
        "message": message,
        "done": progress.map(|(d, _)| d),
        "total": progress.map(|(_, t)| t),
    });
    let _ = app.emit("stress-progress", payload);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trailing_spaces_are_ignored_by_default() {
        assert!(same_output("1 2  \n3\n\n", "1 2\n3\n", true));
    }

    #[test]
    fn strict_mode_notices_trailing_spaces() {
        assert!(!same_output("1 2  \n3\n", "1 2\n3\n", false));
    }

    #[test]
    fn different_values_are_not_equal() {
        assert!(!same_output("1\n", "2\n", true));
    }

    #[test]
    fn missing_trailing_newline_is_fine() {
        assert!(same_output("42\n", "42", true));
    }
}
