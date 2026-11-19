//! 首次启动时把自带的示例题铺进工作区。
//!
//! 安装包只带 resources/examples/（几道交互题样板），新用户装完打开是空工作区，
//! 交互题功能完全没东西可试。这里在「一道题都没有」时把它们复制进 workspace，
//! 并建一个「示例」集合方便找到。

use std::fs;
use std::path::{Path, PathBuf};

use crate::command::collections;
use crate::compiler::hidden_cmd;

const EXAMPLES_REL: [&str; 2] = ["resources", "examples"];
const COLLECTION_NAME: &str = "示例";

/// 找到 examples 目录：优先打包后的资源目录，其次 exe 旁边 / 开发期 cwd
fn examples_root() -> Option<PathBuf> {
    let mut candidates = hidden_cmd::resource_candidates(&EXAMPLES_REL);

    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("resources").join("examples"));
            candidates.push(dir.join("examples"));
        }
    }
    candidates.push(PathBuf::from("resources").join("examples"));
    candidates.push(PathBuf::from("src-tauri").join("resources").join("examples"));

    candidates.into_iter().find(|p| p.is_dir())
}

/// 工作区里是否已经有题目（有 main.cpp 或 question.json 的子目录）
fn has_problems(workspace: &Path) -> bool {
    let Ok(entries) = fs::read_dir(workspace) else {
        return false;
    };
    entries.flatten().any(|entry| {
        let path = entry.path();
        path.is_dir() && (path.join("main.cpp").exists() || path.join("question.json").exists())
    })
}

/// 递归复制，跳过编译产物（.bin 换台机器就没用，还会让包变大）
fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let name = entry.file_name();
        if name.to_string_lossy().ends_with(".bin") {
            continue;
        }

        let src = entry.path();
        let dst = to.join(&name);
        if src.is_dir() {
            copy_tree(&src, &dst)?;
        } else {
            fs::copy(&src, &dst)?;
        }
    }
    Ok(())
}

/// 把示例题铺进工作区，返回复制了几道题。工作区非空时什么都不做。
pub fn seed_examples(workspace: &Path) -> usize {
    if has_problems(workspace) {
        return 0;
    }

    let Some(root) = examples_root() else {
        return 0;
    };

    let mut stems: Vec<String> = Vec::new();
    let Ok(entries) = fs::read_dir(&root) else {
        return 0;
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let Some(stem) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if copy_tree(&path, &workspace.join(stem)).is_ok() {
            stems.push(stem.to_string());
        }
    }

    // 建一个「示例」集合，把这几道收进去（已经有同名集合就跳过）
    if !stems.is_empty() {
        if let Ok(collection) = collections::create_collection(COLLECTION_NAME.to_string()) {
            for stem in &stems {
                let _ = collections::toggle_in_collection(collection.id.clone(), stem.clone(), true);
            }
        }
    }

    stems.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("icnana-seed-{tag}"));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn empty_workspace_is_not_considered_has_problems() {
        let ws = temp_dir("ws-empty");
        assert!(!has_problems(&ws));
        let _ = fs::remove_dir_all(&ws);
    }

    #[test]
    fn detects_existing_problem_folder() {
        let ws = temp_dir("ws-some");
        let dir = ws.join("P1001");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("main.cpp"), "int main(){}").unwrap();
        assert!(has_problems(&ws));
        let _ = fs::remove_dir_all(&ws);
    }

    #[test]
    fn copy_tree_skips_binaries() {
        let src = temp_dir("src");
        let dst = temp_dir("dst");
        fs::create_dir_all(&src).unwrap();
        fs::write(src.join("main.cpp"), "int main(){}").unwrap();
        fs::write(src.join("main.bin"), b"\x7fELF").unwrap();

        copy_tree(&src, &dst).unwrap();

        assert!(dst.join("main.cpp").exists(), "源码要复制过去");
        assert!(!dst.join("main.bin").exists(), "编译产物不该复制");

        let _ = fs::remove_dir_all(&src);
        let _ = fs::remove_dir_all(&dst);
    }
}
