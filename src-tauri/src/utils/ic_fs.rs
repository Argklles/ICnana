use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/*
该命名空间用于确定文件路径。

工作区根目录不再依赖 cwd：
应用启动时由 lib.rs 把系统数据目录（Windows: %APPDATA%\com.icnana，
Linux: ~/.local/share/com.icnana，macOS: ~/Library/Application Support/com.icnana）
写进 WORKSPACE_ROOT，之后所有路径都以它为基准。

没有初始化时（比如单元测试直接调用）回退到旧的相对路径，保证测试和老调用点不炸。
*/

static WORKSPACE_ROOT: OnceLock<PathBuf> = OnceLock::new();

/// 由应用启动流程调用一次，固定工作区根目录
pub fn init_workspace_root(dir: PathBuf) {
    let _ = WORKSPACE_ROOT.set(dir);
}

pub fn workspace_dir() -> PathBuf {
    if let Some(dir) = WORKSPACE_ROOT.get() {
        return dir.clone();
    }
    // 兜底：未初始化的场景（测试、单独跑某个命令）
    PathBuf::from("../workspace")
}

/// 用户自己的数据目录（头像、个人页配置）。
///
/// 放在工作区**旁边**，不跟着题目走：头像和个人信息是全局的，
/// 不该混进某个题目的文件夹，也不该被工作区扫描当成题目。
pub fn user_dir() -> PathBuf {
    let workspace = workspace_dir();
    let base = workspace.parent().map(|p| p.to_path_buf()).unwrap_or(workspace);
    base.join("user")
}

/// 头像文件
pub fn user_avatar() -> PathBuf {
    user_dir().join("avatar.png")
}

/// 个人页配置（昵称、handle、知识点列表）
pub fn user_profile_json() -> PathBuf {
    user_dir().join("profile.json")
}

fn copy_dir_all(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let src = entry.path();
        let dst = to.join(entry.file_name());
        if src.is_dir() {
            copy_dir_all(&src, &dst)?;
        } else {
            fs::copy(&src, &dst)?;
        }
    }
    Ok(())
}

/// 一次性迁移：把老版本留在 cwd 旁边的 `../workspace` 搬到新的数据目录。
/// 只有目标目录为空时才搬，避免覆盖用户已经在新目录里的数据。
pub fn migrate_legacy_workspace(target: &Path) -> Option<usize> {
    migrate_from(Path::new("../workspace"), target)
}

/// 把 `source` 里的内容搬到 `target`（target 为空时才搬）。
/// 用于：老版本的工作区迁移、以及「从 app data 切到绿色模式」时的一次性搬家。
pub fn migrate_from(source: &Path, target: &Path) -> Option<usize> {
    let legacy = source.to_path_buf();
    if !legacy.is_dir() {
        return None;
    }
    if legacy == target {
        return None;
    }

    // 目标目录已经有东西就不动
    let has_content = target
        .read_dir()
        .map(|mut it| it.next().is_some())
        .unwrap_or(false);
    if has_content {
        return None;
    }

    copy_dir_all(&legacy, target).ok()?;

    // 数一下搬了多少个题目文件夹，方便在日志里报一句
    let count = fs::read_dir(target)
        .map(|it| it.flatten().filter(|e| e.path().is_dir()).count())
        .unwrap_or(0);
    Some(count)
}

#[tauri::command]
pub fn get_workspace_question(stem: String) -> Result<serde_json::Value, String> {
    let path = workspace_question(&stem);
    if !path.exists() {
        return Err("找不到该题目的元数据喵~".to_string());
    }
    
    let content = fs::read_to_string(path).map_err(|e| e.to_string())?;
    let json: serde_json::Value = serde_json::from_str(&content).map_err(|e| e.to_string())?;
    
    Ok(json)
}

pub fn get_works_dir(strm: &str, filename: &str) -> PathBuf {
    workspace_dir().join(strm).join(filename)
}

pub fn workspace_cpp(strm: &str) -> PathBuf {
    workspace_dir().join(strm).join("main.cpp")
}

pub fn workspace_bin(strm: &str) -> PathBuf {
    workspace_dir().join(strm).join("main.bin")
}

pub fn workspace_test_cases(strm: &str) -> PathBuf {
    workspace_dir().join(strm).join("cases.json")
}

/// 测试点生成：生成器源码（testlib 写法）
pub fn workspace_gen_cpp(strm: &str) -> PathBuf {
    workspace_dir().join(strm).join("gen.cpp")
}

pub fn workspace_gen_bin(strm: &str) -> PathBuf {
    workspace_dir().join(strm).join("gen.bin")
}

/// 标程源码（可选，用来出答案）
pub fn workspace_std_cpp(strm: &str) -> PathBuf {
    workspace_dir().join(strm).join("std.cpp")
}

pub fn workspace_std_bin(strm: &str) -> PathBuf {
    workspace_dir().join(strm).join("std.bin")
}

/// 数据校验器（testlib validator 写法，可选）
pub fn workspace_validator_cpp(strm: &str) -> PathBuf {
    workspace_dir().join(strm).join("validator.cpp")
}

pub fn workspace_validator_bin(strm: &str) -> PathBuf {
    workspace_dir().join(strm).join("validator.bin")
}

/// 测试点范围配置（范围表 + 起始种子）
pub fn workspace_gen_config(strm: &str) -> PathBuf {
    workspace_dir().join(strm).join("gen.json")
}

/// 测试点文件：`<编号>.in` / `<编号>.out`
pub fn workspace_test_point(strm: &str, index: usize, ext: &str) -> PathBuf {
    workspace_dir().join(strm).join(format!("{index}.{ext}"))
}

/// 交互题用的交互器源码
pub fn workspace_interactor(strm: &str) -> PathBuf {
    workspace_dir().join(strm).join("interactor.cpp")
}

/// 交互器编译产物
pub fn workspace_interactor_bin(strm: &str) -> PathBuf {
    workspace_dir().join(strm).join("interactor.bin")
}

/// 交互题自测用的临时测试数据文件（作为交互器的 argv[1]）
/// 通讯题：第二份选手程序（A 是 main.cpp，B 是 peer.cpp）
pub fn workspace_peer_cpp(strm: &str) -> PathBuf {
    workspace_dir().join(strm).join("peer.cpp")
}

pub fn workspace_peer_bin(strm: &str) -> PathBuf {
    workspace_dir().join(strm).join("peer.bin")
}

/// AI 译文的落盘位置：`question.<lang>.md`（lang 用来区分中/英文，避免互相覆盖）
///
/// 换算成文件名前把非法字符剔掉：语言名可能是「简体中文 / English」这种。
pub fn workspace_translation(strm: &str, lang: &str) -> PathBuf {
    workspace_dir().join(strm).join(format!("question.{}.md", lang_tag(lang)))
}

/// 语言 → 文件名里的一段短标识。
///
/// 只留 ASCII 会丢掉「简体中文」这类名字，所以先按常见语言映射成 zh/en，
/// 其它语言退化成哈希，保证不同语言永远落在不同文件、且不产生非法字符。
fn lang_tag(lang: &str) -> String {
    let lower = lang.trim().to_lowercase();

    if lower.contains('中') || lower.contains("zh") || lower.contains("chinese") {
        return "zh".to_string();
    }
    if lower.contains("english") || lower == "en" {
        return "en".to_string();
    }
    if lower.contains('日') || lower.contains("ja") || lower.contains("japanese") {
        return "ja".to_string();
    }

    let ascii: String = lower.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    if !ascii.is_empty() {
        return ascii;
    }

    let mut hash: u64 = 1469598103934665603;
    for byte in lang.bytes() {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(1099511628211);
    }
    format!("l{:x}", hash & 0xffff_ffff)
}

/// 通讯题里 B 程序的私有输入（A 用样例）
pub fn workspace_peer_input(strm: &str) -> PathBuf {
    workspace_dir().join(strm).join("peer.in")
}

pub fn workspace_interactive_input(strm: &str) -> PathBuf {
    workspace_dir().join(strm).join("interactive.in")
}

pub fn workspace_question(strm: &str) -> PathBuf {
    workspace_dir().join(strm).join("question.json")
}

/// 确保 workspace 目录存在
pub fn ensure_workspace() -> std::io::Result<()> {
    fs::create_dir_all(workspace_dir())
}

/// 内置默认代码模板（与前端 src/config/constants.ts 的 DEFAULT_TEMPLATE 保持一致）
pub const BUILTIN_TEMPLATE: &str = r#"// 开始编写你的代码喵！！
#include <bits/stdc++.h>
using namespace std;

typedef long long ll;

int main() {
  ios::sync_with_stdio(false);
  cin.tie(nullptr);

  return 0;
}"#;

/// 收藏夹 / 自定义集合的索引文件（只存文件夹名的引用）
pub fn collections_path() -> PathBuf {
    workspace_dir().join("collections.json")
}

/// 用户自定义模板的落盘位置。
/// 放在工作区根部且以 . 开头：`list_workspace_files` 只扫目录，不会把它当成题目。
pub fn template_path() -> PathBuf {
    workspace_dir().join(".code_template.cpp")
}

/// 读取用户设置的代码模板；没有配置过就退回内置模板
pub fn load_code_template() -> String {
    match fs::read_to_string(template_path()) {
        Ok(content) if !content.trim().is_empty() => content,
        _ => BUILTIN_TEMPLATE.to_string(),
    }
}

/// 抓下来的原始页面（HTML）。留着它，换解析器 / 重新解析时不用再抓一遍。
pub fn workspace_question_raw(strm: &str) -> PathBuf {
    workspace_dir().join(strm).join("question.raw.html")
}

/// 题面文件的路径（不读内容，给需要自己处理错误的调用方）
pub fn workspace_question_markdown(strm: &str) -> Result<PathBuf, String> {
    Ok(workspace_dir().join(strm).join("question.md"))
}

#[tauri::command]
pub fn load_question_markdown(filename: String) -> Result<String, String> {
    // 🌟 这里是重点！改成去找 question.md
    let path = workspace_dir().join(&filename).join("question.md");
    
    if !path.exists() {
        return Ok("".to_string()); // 找不到就返回空
    }

    std::fs::read_to_string(path)
        .map_err(|e| format!("读取 Markdown 失败喵: {}", e))
}
/// 把题面 Markdown 写进 `<题目>/question.md`（导入外部 md 时用）
#[tauri::command]
pub fn save_question_markdown(filename: String, content: String) -> Result<(), String> {
    let dir = workspace_dir().join(&filename);
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建题目目录失败: {e}"))?;
    std::fs::write(dir.join("question.md"), content)
        .map_err(|e| format!("写入题面失败: {e}"))
}
//计算mark文件路径
#[cfg(test)]
mod markdown_tests {
    use super::*;

    /// 导入 md：写进去要能原样读回来（含中文和公式）
    #[test]
    fn save_and_load_question_markdown_roundtrip() {
        let stem = "icnana-md-import";
        let content = "# 标题\n\n行内公式 $a+b$，中文也没问题。\n";

        save_question_markdown(stem.to_string(), content.to_string()).unwrap();
        let loaded = load_question_markdown(stem.to_string()).unwrap();

        assert_eq!(loaded, content, "写入和读回的内容要一致");

        let _ = std::fs::remove_dir_all(workspace_dir().join(stem));
    }
}
