//! 测试点生成：按「范围表」批量造数据，打成 zip 包导出。
//!
//! 三份可选代码，都用 testlib 那套约定：
//!   gen.cpp        生成器，`registerGen(argc, argv, 1)`，规模自己定
//!   validator.cpp  校验器，`registerValidation()`，退出码 0 表示数据合法
//!   std.cpp        标程，普通 cin/cout，用输入算出 .out
//!
//! 约定与 ICnana 其它地方一致的地方：
//!   - 种子 = 基础种子 + 测试点编号（编号从 1 开始）
//!   - 生成器收到 argv：`<seed> [范围表里的附加参数...]`
//!   - 生成完打 `data.zip`（只有数据，顶层就是 k.in/k.out，OJ 能直接导入），
//!     生成详情写到包旁边的 `gen-info.txt`，然后删掉散落的 .in/.out
//!
//! 为什么输出直接重定向到文件、而不走管道：测试点可能有几十 MB，
//! 管道那套 1MB 采集上限不适合；写文件还省一次内存拷贝。

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};

use crate::compiler::cpp_gcc::{compile_code_with_flags, spawn_with_retry};
use crate::compiler::datagen::{self, FormField, FormOptions};
use crate::compiler::hidden_cmd::{create_hidden_command_path, testlib_include_dir};
use crate::compiler::options::CompileOptions;
use crate::utils::ic_fs;

/// 一次最多造多少个测试点（防止手滑写出 5000 组）
const MAX_POINTS: u32 = 200;
/// 单个测试点输入/输出上限
const MAX_FILE_BYTES: u64 = 32 * 1024 * 1024;
/// 生成器时限（造数据本身通常很快，慢的多半是死循环）
const GEN_TIMEOUT: Duration = Duration::from_secs(5);
/// 校验器时限
const VALIDATOR_TIMEOUT: Duration = Duration::from_secs(5);
/// 标程时限：标程可能比题目时限慢得多（O(n log n) 跑到 n=1e6 也要几秒）
const STD_TIMEOUT: Duration = Duration::from_secs(15);

/// 一条参数规则：第 from~to 个测试点用这串参数
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct GenRule {
    pub from: u32,
    pub to: u32,
    /// 表单模式按 `名字=值` 解析；代码模式原样进 argv
    #[serde(default)]
    pub args: String,
}

/// 生成配置：三份代码 + 范围表 + 基础种子
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct GenSettings {
    #[serde(default)]
    pub gen_code: String,
    #[serde(default)]
    pub validator_code: String,
    #[serde(default)]
    pub std_code: String,
    /// 是否用标程出 .out（没勾就只造输入）
    #[serde(default)]
    pub use_std: bool,
    #[serde(default = "default_seed_base")]
    pub seed_base: i64,
    /// 一共造几个测试点
    #[serde(default)]
    pub count: u32,
    /// 逐点参数规则（按编号区间生效，先命中先用）
    #[serde(default)]
    pub rules: Vec<GenRule>,
    /// "code"（写 testlib）或 "form"（点选输入结构）
    #[serde(default)]
    pub mode: String,
    /// 表单模式下的输入结构
    #[serde(default)]
    pub fields: Vec<FormField>,
}

fn default_seed_base() -> i64 {
    0
}

/// 生成结果
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct GenSummary {
    pub points: u32,
    pub zip_path: String,
    /** 本次生成详情（种子、结构、指纹），放在包旁边便于复现 */
    pub info_path: String,
    pub elapsed_ms: u64,
}

/// 读题目目录里的生成配置（没有就返回默认值，前端直接可编辑）
#[tauri::command]
pub fn load_gen(stem: String) -> GenSettings {
    let mut settings = fs::read_to_string(ic_fs::workspace_gen_config(&stem))
        .ok()
        .and_then(|text| serde_json::from_str::<GenSettings>(&text).ok())
        .unwrap_or_else(|| GenSettings {
            seed_base: default_seed_base(),
            ..Default::default()
        });

    // 源码以文件为准（用户可能直接用编辑器改了）
    if let Ok(code) = fs::read_to_string(ic_fs::workspace_gen_cpp(&stem)) {
        settings.gen_code = code;
    }
    if let Ok(code) = fs::read_to_string(ic_fs::workspace_validator_cpp(&stem)) {
        settings.validator_code = code;
    }
    if let Ok(code) = fs::read_to_string(ic_fs::workspace_std_cpp(&stem)) {
        settings.std_code = code;
    }

    settings
}

/// 保存生成配置（代码 + 范围表）
#[tauri::command]
pub fn save_gen(stem: String, settings: GenSettings) -> Result<(), String> {
    ic_fs::ensure_workspace().map_err(|e| e.to_string())?;
    let dir = ic_fs::workspace_dir().join(&stem);
    fs::create_dir_all(&dir).map_err(|e| format!("创建题目目录失败: {e}"))?;

    if !settings.gen_code.trim().is_empty() {
        fs::write(ic_fs::workspace_gen_cpp(&stem), &settings.gen_code)
            .map_err(|e| format!("保存 gen.cpp 失败: {e}"))?;
    }
    if !settings.validator_code.trim().is_empty() {
        fs::write(ic_fs::workspace_validator_cpp(&stem), &settings.validator_code)
            .map_err(|e| format!("保存 validator.cpp 失败: {e}"))?;
    }
    if !settings.std_code.trim().is_empty() {
        fs::write(ic_fs::workspace_std_cpp(&stem), &settings.std_code)
            .map_err(|e| format!("保存 std.cpp 失败: {e}"))?;
    }

    let json = serde_json::to_string_pretty(&settings).map_err(|e| e.to_string())?;
    fs::write(ic_fs::workspace_gen_config(&stem), json)
        .map_err(|e| format!("保存 gen.json 失败: {e}"))
}

/// 试跑结果：生成的输入 +（勾了标程时的）标程输出
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PreviewOutcome {
    pub input: String,
    pub output: Option<String>,
}

/// 试跑一组：只造第一个测试点，把输入的前几 KB 返回给终端看。
///
/// 不打包、不写 cases、不改任何东西——就是让人确认「生成器/表单到底在造什么」。
#[tauri::command]
pub async fn preview_generate(
    app: AppHandle,
    stem: String,
    settings: GenSettings,
) -> Result<PreviewOutcome, String> {
    tauri::async_runtime::spawn_blocking(move || preview_blocking(app, stem, settings))
        .await
        .map_err(|e| format!("试跑线程异常: {e}"))?
}

fn preview_blocking(
    app: AppHandle,
    stem: String,
    settings: GenSettings,
) -> Result<PreviewOutcome, String> {
    ic_fs::ensure_workspace().map_err(|e| e.to_string())?;
    validate_settings(&settings)?;

    let overrides = settings
        .rules
        .iter()
        .find(|rule| 1 >= rule.from && 1 <= rule.to)
        .map(|rule| rule.args.trim().to_string())
        .unwrap_or_default();
    let seed = settings.seed_base.wrapping_add(1);

    let preview = if settings.mode.trim() == "form" {
        if settings.fields.is_empty() {
            return Err("输入结构是空的".to_string());
        }
        datagen::generate(&FormOptions {
            fields: &settings.fields,
            overrides: &overrides,
            // Rng 收 u64：负数按补码解释，仍然是确定值
            seed: seed as u64,
        })?
    } else {
        if settings.gen_code.trim().is_empty() {
            return Err("还没有写生成器（gen.cpp）".to_string());
        }
        emit_stage(&app, "compile", "试跑：编译生成器…".to_string(), None);

        let dir = ic_fs::workspace_dir().join(&stem);
        fs::create_dir_all(&dir).map_err(|e| format!("创建题目目录失败: {e}"))?;
        fs::write(ic_fs::workspace_gen_cpp(&stem), &settings.gen_code)
            .map_err(|e| format!("保存 gen.cpp 失败: {e}"))?;

        let opts = CompileOptions::from_settings(None);
        let includes: Vec<PathBuf> = testlib_include_dir().into_iter().collect();
        compile_code_with_flags(
            &ic_fs::workspace_gen_cpp(&stem),
            &ic_fs::workspace_gen_bin(&stem),
            &opts,
            &includes,
            &stack_flags(),
        )
        .map_err(|e| format!("生成器编译失败：\n{e}"))?;

        let out_path = dir.join("preview.in");
        run_tool(
            &ic_fs::workspace_gen_bin(&stem),
            &gen_args(seed, 1, &overrides),
            None,
            Some(out_path.as_path()),
            GEN_TIMEOUT,
        )
        .map_err(|e| {
            let _ = fs::remove_file(&out_path);
            format!("生成器失败：{e}")
        })?;

        let text = fs::read_to_string(&out_path).unwrap_or_default();
        let _ = fs::remove_file(&out_path);
        text
    };

    if preview.trim().is_empty() {
        return Err("生成器没有输出任何东西".to_string());
    }

    // 勾了标程就把答案也算出来一起显示
    let mut output: Option<String> = None;
    if settings.use_std && !settings.std_code.trim().is_empty() {
        let dir = ic_fs::workspace_dir().join(&stem);
        fs::create_dir_all(&dir).map_err(|e| format!("创建题目目录失败: {e}"))?;
        fs::write(ic_fs::workspace_std_cpp(&stem), &settings.std_code)
            .map_err(|e| format!("保存 std.cpp 失败: {e}"))?;

        let opts = CompileOptions::from_settings(None);
        let includes: Vec<PathBuf> = testlib_include_dir().into_iter().collect();
        emit_stage(&app, "compile", "试跑：编译标程…".to_string(), None);
        compile_code_with_flags(
            &ic_fs::workspace_std_cpp(&stem),
            &ic_fs::workspace_std_bin(&stem),
            &opts,
            &includes,
            &stack_flags(),
        )
        .map_err(|e| format!("标程编译失败：\n{e}"))?;

        let in_path = dir.join("preview.in");
        let out_path = dir.join("preview.out");
        fs::write(&in_path, &preview).map_err(|e| format!("写入临时输入失败: {e}"))?;

        emit_stage(&app, "running", "试跑：标程运行中…".to_string(), None);
        let result = run_tool(
            &ic_fs::workspace_std_bin(&stem),
            &[],
            Some(in_path.as_path()),
            Some(out_path.as_path()),
            STD_TIMEOUT,
        );
        let answer = fs::read_to_string(&out_path).unwrap_or_default();
        let _ = fs::remove_file(&in_path);
        let _ = fs::remove_file(&out_path);

        if let Err(e) = result {
            // 失败路径同样要清掉临时文件，否则会一直堆在题目目录里
            let _ = fs::remove_file(dir.join("preview.in"));
            let _ = fs::remove_file(dir.join("preview.out"));
            return Err(format!("标程运行失败：{e}"));
        }
        output = Some(answer);
    }

    // 终端里只显示前 8KB，够看清格式，又不会把界面刷爆
    let clip = |text: &str| -> String { text.chars().take(8 * 1024).collect() };
    Ok(PreviewOutcome {
        input: clip(&preview),
        output: output.map(|text| clip(&text)),
    })
}

/// 把当前设置导出成生成器源码（前端点「导出成代码」时调）
#[tauri::command]
pub fn export_gen_code(settings: GenSettings) -> Result<String, String> {
    render_gen_code(&settings)
}

/// 在系统文件管理器里打开题目目录（生成完想看 data.zip 用）
#[tauri::command]
pub fn open_problem_folder(stem: String) -> Result<(), String> {
    let dir = ic_fs::workspace_dir().join(&stem);
    if !dir.exists() {
        return Err("题目目录还不存在".to_string());
    }

    #[cfg(target_os = "windows")]
    let mut cmd = std::process::Command::new("explorer");
    #[cfg(target_os = "macos")]
    let mut cmd = std::process::Command::new("open");
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut cmd = std::process::Command::new("xdg-open");

    cmd.arg(&dir);
    cmd.spawn().map_err(|e| format!("打开目录失败: {e}"))?;
    Ok(())
}

/// 按范围表批量生成测试点，打包成 data.zip，然后删掉散落的 .in/.out。
#[tauri::command]
pub async fn generate_test_data(
    app: AppHandle,
    stem: String,
    settings: GenSettings,
) -> Result<GenSummary, String> {
    // 编译 + 跑几百次进程，别堵 IPC 线程
    tauri::async_runtime::spawn_blocking(move || generate_blocking(app, stem, settings))
        .await
        .map_err(|e| format!("生成线程异常: {e}"))?
}

fn generate_blocking(
    app: AppHandle,
    stem: String,
    settings: GenSettings,
) -> Result<GenSummary, String> {
    let started = Instant::now();
    ic_fs::ensure_workspace().map_err(|e| e.to_string())?;

    let total = settings.count;
    validate_settings(&settings)?;

    let form_mode = settings.mode.trim() == "form";
    if form_mode {
        if settings.fields.is_empty() {
            return Err("输入结构是空的：先在右边「输入结构」里加一个字段".to_string());
        }
    } else if settings.gen_code.trim().is_empty() {
        return Err("还没有写生成器（gen.cpp）".to_string());
    }

    let dir = ic_fs::workspace_dir().join(&stem);
    fs::create_dir_all(&dir).map_err(|e| format!("创建题目目录失败: {e}"))?;

    // ── 1. 代码与配置落盘 ──
    fs::write(ic_fs::workspace_gen_cpp(&stem), &settings.gen_code)
        .map_err(|e| format!("保存 gen.cpp 失败: {e}"))?;
    let has_validator = !settings.validator_code.trim().is_empty();
    if has_validator {
        fs::write(ic_fs::workspace_validator_cpp(&stem), &settings.validator_code)
            .map_err(|e| format!("保存 validator.cpp 失败: {e}"))?;
    }
    let has_std = settings.use_std && !settings.std_code.trim().is_empty();
    if has_std {
        fs::write(ic_fs::workspace_std_cpp(&stem), &settings.std_code)
            .map_err(|e| format!("保存 std.cpp 失败: {e}"))?;
    }
    fs::write(
        ic_fs::workspace_gen_config(&stem),
        serde_json::to_string_pretty(&settings).map_err(|e| e.to_string())?,
    )
    .map_err(|e| format!("保存 gen.json 失败: {e}"))?;

    // ── 2. 编译 ──
    let opts = CompileOptions::from_settings(None);
    let includes: Vec<PathBuf> = testlib_include_dir().into_iter().collect();
    let flags = stack_flags();

    let gen_bin = ic_fs::workspace_gen_bin(&stem);
    if !form_mode {
        emit_stage(&app, "compile", "编译生成器…".to_string(), None);
        let gen_src = ic_fs::workspace_gen_cpp(&stem);
        compile_code_with_flags(&gen_src, &gen_bin, &opts, &includes, &flags)
            .map_err(|e| format!("生成器编译失败：\n{e}"))?;
    }

    let validator_bin = if has_validator {
        emit_stage(&app, "compile", "编译校验器…".to_string(), None);
        let bin = ic_fs::workspace_validator_bin(&stem);
        compile_code_with_flags(
            &ic_fs::workspace_validator_cpp(&stem),
            &bin,
            &opts,
            &includes,
            &flags,
        )
        .map_err(|e| format!("校验器编译失败：\n{e}"))?;
        Some(bin)
    } else {
        None
    };

    let std_bin = if has_std {
        emit_stage(&app, "compile", "编译标程…".to_string(), None);
        let bin = ic_fs::workspace_std_bin(&stem);
        compile_code_with_flags(&ic_fs::workspace_std_cpp(&stem), &bin, &opts, &includes, &flags)
            .map_err(|e| format!("标程编译失败：\n{e}"))?;
        Some(bin)
    } else {
        None
    };

    // 清掉上次可能残留的散落测试点（编号未必和这次相同，混着放会看不出哪份是新的）
    cleanup_stale_points(&stem);

    // ── 3. 逐个测试点 ──
    let mut points: Vec<PointInfo> = Vec::new();

    for index in 1..=total {
        let seed = settings.seed_base.wrapping_add(index as i64);
        // 找命中这条编号的规则（先命中的先赢）
        let rule = settings
            .rules
            .iter()
            .find(|rule| index >= rule.from && index <= rule.to);
        let overrides = rule.map(|r| r.args.trim().to_string()).unwrap_or_default();

        emit_stage(
            &app,
            "running",
            if overrides.is_empty() {
                format!("第 {index}/{total} 个测试点（种子 {seed}）")
            } else {
                format!("第 {index}/{total} 个测试点（种子 {seed}，参数 {overrides}）")
            },
            Some((index, total)),
        );

        let in_path = ic_fs::workspace_test_point(&stem, index as usize, "in");

        // 3.1 生成输入
        if form_mode {
            let text = datagen::generate(&FormOptions {
                fields: &settings.fields,
                overrides: &overrides,
                // Rng 收 u64：负数按补码解释，仍然是确定值
                seed: seed as u64,
            })
            .map_err(|e| format!("第 {index} 个测试点生成失败：{e}"))?;
            fs::write(&in_path, text).map_err(|e| format!("写入第 {index} 个测试点失败: {e}"))?;
        } else {
            let args = gen_args(seed, index, &overrides);
            run_tool(&gen_bin, &args, None, Some(in_path.as_path()), GEN_TIMEOUT)
                .map_err(|e| format!("第 {index} 个测试点生成失败：{e}"))?;
        }

        // 3.2 大小保护
        let in_size = fs::metadata(&in_path).map(|m| m.len()).unwrap_or(0);
        if in_size > MAX_FILE_BYTES {
            let _ = fs::remove_file(&in_path);
            return Err(format!(
                "第 {index} 个测试点输入过大（{} MB，上限 {} MB）——检查生成器是不是把规模写炸了",
                in_size / 1024 / 1024,
                MAX_FILE_BYTES / 1024 / 1024
            ));
        }

        // 3.3 校验器
        if let Some(bin) = &validator_bin {
            if let Err(e) = run_tool(bin, &[], Some(in_path.as_path()), None, VALIDATOR_TIMEOUT) {
                let _ = fs::remove_file(&in_path);
                return Err(format!("第 {index} 个测试点数据不合法（validator 报错）：{e}"));
            }
        }

        // 3.4 标程出答案
        let mut out_size = 0u64;
        if let Some(bin) = &std_bin {
            let out_path = ic_fs::workspace_test_point(&stem, index as usize, "out");
            run_tool(bin, &[], Some(in_path.as_path()), Some(out_path.as_path()), STD_TIMEOUT)
                .map_err(|e| format!("第 {index} 个测试点标程失败：{e}"))?;
            out_size = fs::metadata(&out_path).map(|m| m.len()).unwrap_or(0);
            if out_size > MAX_FILE_BYTES {
                let _ = fs::remove_file(&in_path);
                let _ = fs::remove_file(&out_path);
                return Err(format!(
                    "第 {index} 个测试点输出过大（{} MB，上限 {} MB）",
                    out_size / 1024 / 1024,
                    MAX_FILE_BYTES / 1024 / 1024
                ));
            }
        }

        points.push(PointInfo {
            index,
            seed,
            args: overrides.clone(),
            in_bytes: in_size,
            out_bytes: out_size,
        });
    }

    // ── 4. 打包（只放数据） + info 落到包旁边 ──
    emit_stage(&app, "zip", "正在打包…".to_string(), None);
    let info = build_info(&settings, &points, has_validator, has_std);
    let info_path = dir.join("gen-info.txt");
    fs::write(&info_path, &info).map_err(|e| format!("写入 gen-info.txt 失败: {e}"))?;

    let zip_path = dir.join("data.zip");
    write_zip(&zip_path, &stem, &points).map_err(|e| format!("打包失败: {e}"))?;

    // ── 5. 清理散落的测试点文件（数据已经在包里了）──
    for point in &points {
        let _ = fs::remove_file(ic_fs::workspace_test_point(&stem, point.index as usize, "in"));
        let _ = fs::remove_file(ic_fs::workspace_test_point(&stem, point.index as usize, "out"));
    }

    let summary = GenSummary {
        points: points.len() as u32,
        zip_path: zip_path.to_string_lossy().to_string(),
        info_path: info_path.to_string_lossy().to_string(),
        elapsed_ms: started.elapsed().as_millis() as u64,
    };

    println!(
        "✅ [测试点] {} 个测试点已打包（{} ms）→ {}",
        summary.points, summary.elapsed_ms, summary.zip_path
    );
    emit_stage(
        &app,
        "done",
        format!("{} 个测试点已打包", summary.points),
        Some((total, total)),
    );

    Ok(summary)
}

fn validate_settings(settings: &GenSettings) -> Result<(), String> {
    if settings.count == 0 {
        return Err("测试点数量是 0：至少造一个".to_string());
    }
    if settings.count > MAX_POINTS {
        return Err(format!(
            "一次最多 {MAX_POINTS} 个测试点，现在是 {} 个",
            settings.count
        ));
    }
    for (i, rule) in settings.rules.iter().enumerate() {
        if rule.from == 0 {
            return Err(format!("第 {} 条规则的「从第几个」不能是 0", i + 1));
        }
        if rule.from > rule.to {
            return Err(format!(
                "第 {} 条规则写反了：从 {} 到 {}",
                i + 1,
                rule.from,
                rule.to
            ));
        }
        if rule.to > settings.count {
            return Err(format!(
                "第 {} 条规则到第 {} 个，但一共只造 {} 个",
                i + 1,
                rule.to,
                settings.count
            ));
        }
    }
    Ok(())
}

/// 把「输入结构 + 规则」渲染成一份可编译的生成器源码。
///
/// 模板固定在 `resources/gen_template.cpp` 里（逻辑只写一遍），
/// 这里只负责把结构表和规则表填进去——不再由前端拼字符串。
pub fn render_gen_code(settings: &GenSettings) -> Result<String, String> {
    // 先看结构本身有没有问题：一次列全，前端拿去做弹窗
    let problems = export_problems(settings);
    if !problems.is_empty() {
        return Err(problems.join("\n"));
    }

    let mut fields_src = String::from("static const FieldSpec FIELDS[] = {\n");
    for (index, field) in settings.fields.iter().enumerate() {
        let name = field.effective_name(index);
        let (ref_bound, count_from) = if field.int_bound == "ref" && !field.count_from.trim().is_empty() {
            (1, field.count_from.trim())
        } else {
            (0, field.count_from.trim())
        };
        let kind = match field.kind.as_str() {
            "int" => "KIND_INT",
            "ints" => "KIND_INTS",
            "perm" => "KIND_PERM",
            "tree" => "KIND_TREE",
            "string" => "KIND_STRING",
            other => return Err(format!("导出暂不支持字段类型「{other}」")),
        };
        fields_src.push_str(&format!(
            "    {{{kind}, {}, {}, {}, {}, {}, {}, {}, {}, {ref_bound}}},\n",
            c_literal(&name),
            c_literal(count_from),
            field.min,
            field.max,
            c_literal(if field.layout.is_empty() { "line" } else { &field.layout }),
            c_literal(if field.shape.is_empty() { "random" } else { &field.shape }),
            field.base,
            c_literal(if field.charset.is_empty() { "lower" } else { &field.charset }),
        ));
    }
    fields_src.push_str("};");

    // 规则 → 覆盖表
    let mut overrides_src = String::from("static const OverrideSpec OVERRIDES[] = {\n");
    let mut rules_src = String::from("static const RuleSpec RULES[] = {\n");
    let mut override_total = 0usize;
    let mut usable = 0usize;

    for rule in &settings.rules {
        let parsed = crate::compiler::datagen::parse_overrides(&settings.fields, &rule.args)?;
        if parsed.is_empty() {
            continue;
        }
        let first = override_total;
        for item in &parsed {
            let (kind, a, b, text) = match &item.value {
                crate::compiler::datagen::OverrideValue::Range(lo, hi) => ("OV_RANGE", *lo as i64, *hi as i64, String::new()),
                crate::compiler::datagen::OverrideValue::Layout(v) => ("OV_LAYOUT", 0, 0, v.clone()),
                crate::compiler::datagen::OverrideValue::Shape(v) => ("OV_SHAPE", 0, 0, v.clone()),
                crate::compiler::datagen::OverrideValue::Base(v) => ("OV_BASE", *v as i64, 0, String::new()),
                crate::compiler::datagen::OverrideValue::Charset(v) => ("OV_CHARSET", 0, 0, v.clone()),
                crate::compiler::datagen::OverrideValue::Count(v) => ("OV_COUNT", 0, 0, v.clone()),
                crate::compiler::datagen::OverrideValue::SwitchCustom => ("OV_CUSTOM", 0, 0, String::new()),
            };
            overrides_src.push_str(&format!(
                "    {{{}, {kind}, {a}, {b}, {}}},\n",
                item.index,
                c_literal(&text)
            ));
            override_total += 1;
        }
        rules_src.push_str(&format!(
            "    {{ {}, {}, {first}, {} }},\n",
            rule.from,
            rule.to,
            parsed.len()
        ));
        usable += 1;
    }
    overrides_src.push_str("};");
    rules_src.push_str("};");

    let template = include_str!("../../resources/gen_template.cpp");
    let mut code = template.to_string();

    // 规则按编号顺序渲染，保证「先命中先用」跟表单模式一致
    code = code.replace("// __FIELDS__", &fields_src);
    code = code.replace("// __RULES__", &rules_src);
    code = code.replace("// __OVERRIDES__", &overrides_src);

    let mut head = String::from("// 由 ICnana 生成：上面的结构表来自输入结构和参数规则\n");
    head.push_str(&format!(
        "// 一共 {} 个字段、{usable} 条规则、{override_total} 条覆盖\n",
        settings.fields.len()
    ));
    let skipped = settings.rules.len().saturating_sub(usable);
    if skipped > 0 {
        head.push_str(&format!("// 有 {skipped} 条规则没填参数，已跳过\n"));
    }
    head.push_str("// 注意：这里用的是 testlib 的随机数，同一个种子造出来的数据跟表单模式不同\n\n");
    Ok(format!("{head}{code}"))
}

/// 导出前检查结构：这些情况导出的代码会「能跑但数据不对」，所以直接拦下
fn export_problems(settings: &GenSettings) -> Vec<String> {
    let mut problems = Vec::new();
    if settings.fields.is_empty() {
        problems.push("输入结构是空的：先在左边加一个字段".to_string());
        return problems;
    }
    for (index, field) in settings.fields.iter().enumerate() {
        let name = field.effective_name(index);
        match field.kind.as_str() {
            "int" => {
                if field.int_bound == "ref" && field.count_from.trim().is_empty() {
                    problems.push(format!("字段 {name} 选了「上界写式子」，但式子还空着"));
                }
            }
            "ints" | "perm" | "tree" | "string" => {
                if field.count_from.trim().is_empty() {
                    problems.push(format!("字段 {name} 的「数量 / 长度」还没填"));
                }
            }
            other => problems.push(format!("字段 {name} 的类型「{other}」不支持导出")),
        }
    }
    problems
}

/// 转成 C 字符串字面量（只转义反斜杠、引号和换行）
fn c_literal(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for ch in text.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            _ => out.push(ch),
        }
    }
    out.push('"');
    out
}

/// 清掉题目目录里形如 `3.in` / `3.out` 的散落测试点。
///
/// 只认「文件名全是数字」的，别误删 `interactive.in`、`peer.in` 这些。
fn cleanup_stale_points(stem: &str) {
    let dir = ic_fs::workspace_dir().join(stem);
    let Ok(entries) = fs::read_dir(&dir) else {
        return;
    };
    let mut removed = 0;
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let name = path.file_name().map(|n| n.to_string_lossy().to_string());
        if let Some(name) = name {
            if is_test_point_file(&name) {
                if fs::remove_file(&path).is_ok() {
                    removed += 1;
                }
            }
        }
    }
    if removed > 0 {
        println!("🧹 清掉 {removed} 个上次残留的测试点文件");
    }
}

/// `3.in` / `12.out` → true；`interactive.in`、`peer.in`、`data.zip` → false
fn is_test_point_file(name: &str) -> bool {
    // 试跑留下的临时文件也一并回收
    if name.starts_with("preview.") {
        return name.ends_with(".in") || name.ends_with(".out");
    }
    let Some(stem) = name.strip_suffix(".in").or_else(|| name.strip_suffix(".out")) else {
        return false;
    };
    !stem.is_empty() && stem.chars().all(|c| c.is_ascii_digit())
}

/// 生成器的命令行：`<seed> <编号> [规则参数...]`
///
/// 编号一定要传：这样「导出成代码」时能按编号写 if 分支，规则照样复现。
fn gen_args(seed: i64, index: u32, overrides: &str) -> Vec<String> {
    let mut args = vec![seed.to_string(), index.to_string()];
    for extra in overrides.split_whitespace() {
        args.push(extra.to_string());
    }
    args
}

/// 让标程/校验器有个大栈（递归写法在大数据上会爆）
///
/// 只给工具链用，不给选手程序——选手在 OJ 上是默认栈，
/// 本地放宽会掩盖他真正的爆栈问题。
fn stack_flags() -> Vec<String> {
    if cfg!(windows) {
        // MinGW 的 ld 支持直接指定栈大小
        vec!["-Wl,--stack,268435456".to_string()]
    } else {
        // Linux 上链接期没有这个开关，交给系统默认（8MB），递归过深会崩但可接受
        Vec::new()
    }
}

/// 跑一个工具程序：输入/输出都走文件，不经过管道。
///
/// `stdout_path = None` 表示输出丢弃（校验器不需要输出）。
fn run_tool(
    bin: &Path,
    args: &[String],
    stdin_path: Option<&Path>,
    stdout_path: Option<&Path>,
    timeout: Duration,
) -> Result<(), String> {
    let mut cmd = create_hidden_command_path(bin);
    cmd.args(args);

    match stdin_path {
        Some(path) => {
            let file = fs::File::open(path).map_err(|e| format!("打开输入文件失败: {e}"))?;
            cmd.stdin(Stdio::from(file));
        }
        None => {
            cmd.stdin(Stdio::null());
        }
    }

    match stdout_path {
        Some(path) => {
            let file = fs::File::create(path).map_err(|e| format!("创建输出文件失败: {e}"))?;
            cmd.stdout(Stdio::from(file));
        }
        None => {
            cmd.stdout(Stdio::null());
        }
    }

    cmd.stderr(Stdio::piped());

    let mut child = spawn_with_retry(&mut cmd)
        .map_err(|e| format!("启动失败: {e}（{}）", bin.display()))?;

    // stderr 单独抽水，避免它写满 64KB 管道后卡住
    let stderr_handle = child.stderr.take().map(|mut pipe| {
        let (tx, rx) = mpsc::channel::<String>();
        std::thread::spawn(move || {
            let mut kept = String::new();
            let mut buf = [0u8; 8192];
            loop {
                match pipe.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        if kept.len() < 64 * 1024 {
                            kept.push_str(&String::from_utf8_lossy(&buf[..n]));
                        }
                    }
                    Err(_) => break,
                }
            }
            let _ = tx.send(kept);
        });
        rx
    });

    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let stderr = stderr_handle
                    .and_then(|rx| rx.recv_timeout(Duration::from_secs(2)).ok())
                    .unwrap_or_default();

                if status.success() {
                    return Ok(());
                }
                let code = status.code().unwrap_or(-1);
                let detail = stderr.trim();
                return Err(if detail.is_empty() {
                    format!("退出码 {code}")
                } else {
                    format!("退出码 {code}：{detail}")
                });
            }
            Ok(None) => {
                if started.elapsed() > timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(format!("超过 {} ms 还没结束", timeout.as_millis()));
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(e) => return Err(format!("等待进程异常: {e}")),
        }
    }
}

#[derive(Debug, Clone)]
struct PointInfo {
    index: u32,
    seed: i64,
    args: String,
    in_bytes: u64,
    out_bytes: u64,
}

/// 生成详情：包里的第一个文件，出问题时靠它复现
fn build_info(
    settings: &GenSettings,
    points: &[PointInfo],
    has_validator: bool,
    has_std: bool,
) -> String {
    let mut info = String::new();
    info.push_str("ICnana 测试点生成详情\n");
    info.push_str("====================\n\n");
    info.push_str(&format!("测试点个数: {}\n", points.len()));
    info.push_str(&format!("基础种子:   {}\n", settings.seed_base));
    if settings.mode.trim() == "form" {
        info.push_str("模式:       表单（Rust 直接生成，未使用 testlib）\n");
        info.push_str(&format!("输入结构:   {}\n", describe_fields(&settings.fields)));
    } else {
        info.push_str("模式:       代码（testlib 生成器）\n");
        info.push_str(&format!(
            "生成器:     gen.cpp  fnv1a={}\n",
            fnv1a(settings.gen_code.as_bytes())
        ));
    }
    info.push_str(&format!(
        "校验器:     {}\n",
        if has_validator {
            format!("validator.cpp  fnv1a={}", fnv1a(settings.validator_code.as_bytes()))
        } else {
            "无".to_string()
        }
    ));
    info.push_str(&format!(
        "标程:       {}\n",
        if has_std {
            format!("std.cpp  fnv1a={}", fnv1a(settings.std_code.as_bytes()))
        } else {
            "无（只造了输入）".to_string()
        }
    ));
    info.push_str("\n种子计算: 第 n 个测试点 = 基础种子 + n\n");
    info.push_str("复现条件: 生成器（含上面的指纹）与基础种子一致，即可造出同一批数据\n\n");

    info.push_str("每个测试点:\n");
    info.push_str("#    种子      参数                     输入/输出\n");
    for point in points {
        info.push_str(&format!(
            "{:<4} {:<9} {:<24} {}\n",
            point.index,
            point.seed,
            if point.args.trim().is_empty() {
                "-".to_string()
            } else {
                point.args.trim().to_string()
            },
            format!(
                "{}{}",
                human_size(point.in_bytes),
                if point.out_bytes > 0 {
                    format!(" / {}", human_size(point.out_bytes))
                } else {
                    String::new()
                }
            ),
        ));
    }

    info.push_str(&format!("\n一共 {} 个测试点\n", settings.count));
    if settings.rules.is_empty() {
        info.push_str("参数规则: 无（全部用字段默认设置）\n");
    } else {
        info.push_str("参数规则:\n");
        for (i, rule) in settings.rules.iter().enumerate() {
            info.push_str(&format!(
                "  #{i}: 第 {}~{} 个 → {}\n",
                rule.from,
                rule.to,
                if rule.args.trim().is_empty() {
                    "(默认)".to_string()
                } else {
                    rule.args.trim().to_string()
                }
            ));
        }
    }

    info
}

/// 把输入结构写成一行话塞进 gen-info.txt，方便日后照着复现
fn describe_fields(fields: &[FormField]) -> String {
    let parts: Vec<String> = fields
        .iter()
        .enumerate()
        .map(|(i, field)| {
            let count = if field.count_from.trim().is_empty() {
                "规模".to_string()
            } else {
                field.count_from.trim().to_string()
            };
            match field.kind.as_str() {
                "int" => {
                    if field.int_bound == "ref" {
                        format!("{}. 整数（{} ~ {}）", i + 1, field.min, field.count_from.trim())
                    } else {
                        format!("{}. 整数（{}~{}）", i + 1, field.min, field.max)
                    }
                }
                "ints" => format!("{}. {} 个整数 ∈ [{}, {}]（{}）", i + 1, count, field.min, field.max, field.layout),
                "perm" => format!("{}. 1~{} 的排列", i + 1, count),
                "tree" => format!("{}. {} 个点的树（{}）", i + 1, count, field.shape),
                "string" => format!("{}. 长度 {} 的字符串（{}）", i + 1, count, field.charset),
                other => format!("{}. 未支持类型 {other}", i + 1),
            }
        })
        .collect();
    parts.join("；")
}

fn human_size(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / 1024.0 / 1024.0)
    } else if bytes >= 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

/// FNV-1a：不想为一行指纹引入 sha2 依赖
fn fnv1a(bytes: &[u8]) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")
}

/// 只写数据：zip 顶层直接是 `k.in` / `k.out`，OJ 那边解压就能用
fn write_zip(zip_path: &Path, stem: &str, points: &[PointInfo]) -> Result<(), String> {
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    let file = fs::File::create(zip_path).map_err(|e| format!("创建 zip 失败: {e}"))?;
    let mut writer = zip::ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);

    for point in points {
        for ext in ["in", "out"] {
            let path = ic_fs::workspace_test_point(stem, point.index as usize, ext);
            if !path.exists() {
                continue;
            }
            let data = fs::read(&path).map_err(|e| format!("读取 {} 失败: {e}", path.display()))?;
            writer
                .start_file(format!("{}.{ext}", point.index), options)
                .map_err(|e| format!("写入 {}.{ext} 失败: {e}", point.index))?;
            writer
                .write_all(&data)
                .map_err(|e| format!("写入 {}.{ext} 失败: {e}", point.index))?;
        }
    }

    writer.finish().map_err(|e| format!("收尾 zip 失败: {e}"))?;
    Ok(())
}

fn emit_stage(app: &AppHandle, stage: &str, message: String, progress: Option<(u32, u32)>) {
    let payload = serde_json::json!({
        "stage": stage,
        "message": message,
        "done": progress.map(|(d, _)| d),
        "total": progress.map(|(_, t)| t),
    });
    let _ = app.emit("gen-progress", payload);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(from: u32, to: u32, args: &str) -> GenRule {
        GenRule {
            from,
            to,
            args: args.to_string(),
        }
    }

    #[test]
    fn gen_args_carry_seed_index_and_params() {
        let args = gen_args(8475, 3, "n=1..10 t.shape=chain");
        assert_eq!(args, vec!["8475", "3", "n=1..10", "t.shape=chain"]);
    }

    #[test]
    fn gen_args_without_params() {
        assert_eq!(gen_args(1, 2, "   "), vec!["1", "2"]);
    }

    #[test]
    fn zero_count_is_rejected() {
        let settings = GenSettings::default();
        let err = validate_settings(&settings).unwrap_err();
        assert!(err.contains("数量是 0"), "要说清没填数量：{err}");
    }

    #[test]
    fn too_many_points_is_rejected() {
        let settings = GenSettings {
            count: MAX_POINTS + 1,
            ..Default::default()
        };
        let err = validate_settings(&settings).unwrap_err();
        assert!(err.contains("最多"), "错误要带上限：{err}");
    }

    #[test]
    fn reversed_rule_is_rejected() {
        let settings = GenSettings {
            count: 10,
            rules: vec![rule(8, 3, "")],
            ..Default::default()
        };
        let err = validate_settings(&settings).unwrap_err();
        assert!(err.contains("写反了"), "要指出区间反了：{err}");
    }

    #[test]
    fn rule_beyond_count_is_rejected() {
        let settings = GenSettings {
            count: 5,
            rules: vec![rule(1, 8, "")],
            ..Default::default()
        };
        let err = validate_settings(&settings).unwrap_err();
        assert!(err.contains("一共只造"), "要说清超出总数：{err}");
    }

    #[test]
    fn rule_at_index_zero_is_rejected() {
        let settings = GenSettings {
            count: 5,
            rules: vec![rule(0, 2, "")],
            ..Default::default()
        };
        let err = validate_settings(&settings).unwrap_err();
        assert!(err.contains("不能是 0"), "编号从 1 开始：{err}");
    }

    #[test]
    fn info_mentions_reproduction_recipe() {
        let settings = GenSettings {
            seed_base: 8472,
            count: 3,
            rules: vec![rule(1, 2, "n=1..10 t.shape=chain")],
            gen_code: "int main(){}".to_string(),
            ..Default::default()
        };
        let points = vec![PointInfo {
            index: 1,
            seed: 8473,
            args: "n=1..10 t.shape=chain".to_string(),
            in_bytes: 1024,
            out_bytes: 2048,
        }];

        let info = build_info(&settings, &points, false, false);
        assert!(info.contains("基础种子:   8472"), "要写基础种子：\n{info}");
        assert!(info.contains("8473"), "要写每个点的种子：\n{info}");
        assert!(info.contains("fnv1a="), "要写生成器指纹：\n{info}");
        assert!(info.contains("复现条件"), "要说清怎么复现：\n{info}");
        assert!(info.contains("t.shape=chain"), "要写这一点的参数：\n{info}");
    }

    #[test]
    fn only_numbered_files_are_treated_as_test_points() {
        assert!(is_test_point_file("1.in"));
        assert!(is_test_point_file("42.out"));
        assert!(!is_test_point_file("interactive.in"), "交互器的输入不能删");
        assert!(!is_test_point_file("peer.in"), "通讯题的输入不能删");
        assert!(is_test_point_file("preview.in"), "试跑的临时文件要能回收");
        assert!(is_test_point_file("preview.out"));
        assert!(!is_test_point_file("preview.cpp"), "但不是什么都删");
        assert!(!is_test_point_file("data.zip"));
        assert!(!is_test_point_file("1.in.bak"));
        assert!(!is_test_point_file(".in"));
    }

    #[test]
    fn fingerprint_is_stable_and_sensitive() {
        assert_eq!(fnv1a(b"abc"), fnv1a(b"abc"));
        assert_ne!(fnv1a(b"abc"), fnv1a(b"abd"));
    }
}

#[cfg(test)]
mod render_tests {
    use super::*;
    use crate::compiler::cpp_gcc::{compile_code_with_flags, test_compile_lock};
    use crate::compiler::hidden_cmd::testlib_include_dir;
    use crate::compiler::options::CompileOptions;

    fn sample() -> GenSettings {
        let mut n = FormField {
            kind: "int".to_string(),
            name: "n".to_string(),
            count_from: String::new(),
            min: 3,
            max: 3,
            layout: "line".to_string(),
            shape: "random".to_string(),
            base: 1,
            int_bound: String::new(),
            charset: "lower".to_string(),
        };
        n.min = 3;
        n.max = 3;

        let mut a = n.clone();
        a.kind = "ints".to_string();
        a.name = "a".to_string();
        a.count_from = "n".to_string();
        a.min = 1;
        a.max = 9;

        let mut t = n.clone();
        t.kind = "tree".to_string();
        t.name = "t".to_string();
        t.count_from = "n".to_string();
        t.shape = "chain".to_string();

        GenSettings {
            fields: vec![n, a, t],
            rules: vec![GenRule {
                from: 1,
                to: 2,
                args: "n=2..2 t.base=0".to_string(),
            }],
            ..Default::default()
        }
    }

    #[test]
    fn renders_tables_and_keeps_template() {
        let code = render_gen_code(&sample()).expect("应当能渲染");
        assert!(code.contains("static const FieldSpec FIELDS[]"), "缺字段表");
        assert!(code.contains("static const RuleSpec RULES[]"), "缺规则表");
        assert!(code.contains("OV_BASE"), "缺覆盖项");
        assert!(!code.contains("// __FIELDS__"), "字段表占位符没替换");
        assert!(!code.contains("// __RULES__"), "规则表占位符没替换");
        assert!(!code.contains("// __OVERRIDES__"), "覆盖表占位符没替换");
    }

    /// 渲染出来的代码要能真的编译并跑出预期结构
    #[test]
    fn rendered_code_compiles_and_runs() {
        let _guard = test_compile_lock();
        let code = render_gen_code(&sample()).expect("应当能渲染");

        let dir = std::env::temp_dir().join("icnana-gen-render");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("gen.cpp");
        let bin = dir.join("gen.bin");
        std::fs::write(&src, &code).unwrap();

        let opts = CompileOptions::from_settings(None);
        let includes: Vec<std::path::PathBuf> = testlib_include_dir().into_iter().collect();
        compile_code_with_flags(&src, &bin, &opts, &includes, &[])
            .unwrap_or_else(|e| panic!("渲染出的代码编译失败：\n{e}"));

        // 第 1 个测试点命中了规则：n=2，树编号从 0
        let out = std::process::Command::new(&bin)
            .arg("12345")
            .arg("1")
            .output()
            .expect("运行失败");
        let text = String::from_utf8_lossy(&out.stdout).to_string();
        let mut lines = text.lines();
        assert_eq!(lines.next().unwrap(), "2", "n 应该是 2：\n{text}");
        let array_line = lines.next().unwrap();
        assert_eq!(array_line.split_whitespace().count(), 2, "数组应有 2 个数：\n{text}");
        assert_eq!(lines.next().unwrap(), "2", "树点数行：\n{text}");
        assert_eq!(lines.next().unwrap(), "0 1", "编号应从 0 开始：\n{text}");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
