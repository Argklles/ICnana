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
/// 记录「哪些示例题已经铺过」：升级后新增的示例能补上，
/// 用户主动删掉的不再复活。
const MARKER_FILE: &str = ".examples.json";

/// 旧版本的示例目录名 → 现在的 ASCII 名。
/// 改名后要能认出工作区里已经铺过的旧目录，避免重复铺一份。
const LEGACY_STEMS: [(&str, &str); 4] = [
    ("示范-1-手动对答", "example-1-manual"),
    ("示范-2-testlib", "example-2-testlib"),
    ("示范-3-矩阵猜序列", "example-3-matrix"),
    ("示范-4-通讯-构造排列", "example-4-communication"),
];

/// 这个示例之前用过的所有目录名
fn legacy_names_of(stem: &str) -> Vec<&'static str> {
    LEGACY_STEMS
        .iter()
        .filter(|(_, current)| *current == stem)
        .map(|(legacy, _)| *legacy)
        .collect()
}

/// 「示例」集合：已存在就复用，不存在才新建
fn ensure_collection(name: &str) -> Option<collections::Collection> {
    // list_collections 返回 Vec，不用 Result
    let list = collections::list_collections();
    if let Some(found) = list.into_iter().find(|c| c.name == name) {
        return Some(found);
    }
    collections::create_collection(name.to_string()).ok()
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
struct SeedMarker {
    #[serde(default)]
    seeded: Vec<String>,
}

fn read_marker(workspace: &Path) -> SeedMarker {
    fs::read_to_string(workspace.join(MARKER_FILE))
        .ok()
        .and_then(|text| serde_json::from_str::<SeedMarker>(&text).ok())
        .unwrap_or_default()
}

/// 读一个题目目录里的 question.json 标题
fn question_title(dir: &Path) -> Option<String> {
    let text = fs::read_to_string(dir.join("question.json")).ok()?;
    let json: serde_json::Value = serde_json::from_str(&text).ok()?;
    json["name"].as_str().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// 工作区里已有的全部题目名
fn workspace_problem_titles(workspace: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(workspace) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .filter_map(|entry| question_title(&entry.path()))
        .collect()
}

fn write_marker(workspace: &Path, marker: &SeedMarker) {
    if let Ok(text) = serde_json::to_string_pretty(marker) {
        let _ = fs::write(workspace.join(MARKER_FILE), text);
    }
}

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

/// 把示例题铺进工作区，返回这次新铺了几道。
///
/// 逐道判断：标记文件里没有、工作区里也没有的才复制。
/// 因此升级新增的示例会自动补上，用户删掉过的不会复活。
pub fn seed_examples(workspace: &Path) -> usize {
    let Some(root) = examples_root() else {
        return 0;
    };
    seed_from(&root, workspace)
}

/// 真正干活的部分（单独拆出来，方便测试用临时目录）
fn seed_from(root: &Path, workspace: &Path) -> usize {
    let mut marker = read_marker(workspace);
    let mut added: Vec<String> = Vec::new();
    // 工作区里已有的题目名：示例目录改名后不再重复铺一遍
    let existing_titles = workspace_problem_titles(workspace);

    let Ok(entries) = fs::read_dir(root) else {
        return 0;
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let Some(stem) = path.file_name().and_then(|s| s.to_str()).map(|s| s.to_string()) else {
            continue;
        };

        // 已经铺过：跳过（用户删了就是不要）
        if marker.seeded.contains(&stem) {
            continue;
        }

        let target = workspace.join(&stem);
        if target.exists() {
            // 工作区里已经有同名目录：不覆盖，只记账
            marker.seeded.push(stem);
            continue;
        }

        // 老版本的示例用的是中文目录名：已经铺过就只记账；
        // 同时把重复的那份清掉（只删示例自己的旧目录，别的目录不动）
        let mut duplicated = false;
        for legacy in legacy_names_of(&stem) {
            let legacy_path = workspace.join(legacy);
            if legacy_path.is_dir() {
                duplicated = true;
                let _ = fs::remove_dir_all(&legacy_path);
            }
        }
        if duplicated {
            marker.seeded.push(stem);
            continue;
        }

        // 名字撞车（用户自己建了同名题目）时也不覆盖
        if let Some(title) = question_title(&path) {
            if existing_titles.contains(&title) {
                marker.seeded.push(stem);
                continue;
            }
        }

        if copy_tree(&path, &target).is_ok() {
            added.push(stem.clone());
            marker.seeded.push(stem);
        }
    }

    write_marker(workspace, &marker);

    // 「示例」集合：这次新铺的、以及以前铺过但没进集合的，都补进去
    let collection = ensure_collection(COLLECTION_NAME);
    if let Some(collection) = collection {
        let mut members: Vec<String> = added.clone();
        for stem in &marker.seeded {
            if workspace.join(stem).is_dir() && !members.contains(stem) {
                members.push(stem.clone());
            }
        }
        for stem in members {
            let _ = collections::toggle_in_collection(collection.id.clone(), stem, true);
        }
    }

    added.len()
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

    /// 新建一个假示例目录：示范-a / 示范-b
    fn fake_examples(tag: &str) -> PathBuf {
        let root = temp_dir(&format!("ex-{tag}"));
        for name in ["示范-a", "示范-b"] {
            let dir = root.join(name);
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("main.cpp"), "int main(){}").unwrap();
        }
        root
    }

    #[test]
    fn seeds_missing_examples_even_with_existing_problems() {
        let root = fake_examples("basic");
        let ws = temp_dir("ws-basic");
        // 工作区里已经有一道自己的题
        fs::create_dir_all(ws.join("P1001")).unwrap();
        fs::write(ws.join("P1001").join("main.cpp"), "int main(){}").unwrap();

        assert_eq!(seed_from(&root, &ws), 2, "工作区非空也要补示例");
        assert!(ws.join("示范-a").join("main.cpp").exists());

        // 再跑一次：不重复铺
        assert_eq!(seed_from(&root, &ws), 0);

        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&ws);
    }

    #[test]
    fn new_example_is_added_but_deleted_one_stays_deleted() {
        let root = fake_examples("upgrade");
        let ws = temp_dir("ws-upgrade");
        assert_eq!(seed_from(&root, &ws), 2);

        // 用户删掉示范-b，升级包里又新增示范-c
        fs::remove_dir_all(ws.join("示范-b")).unwrap();
        let extra = root.join("示范-c");
        fs::create_dir_all(&extra).unwrap();
        fs::write(extra.join("main.cpp"), "int main(){}").unwrap();

        assert_eq!(seed_from(&root, &ws), 1, "只补新增的示范-c");
        assert!(!ws.join("示范-b").exists(), "删掉的示例不该复活");
        assert!(ws.join("示范-c").exists());

        let _ = fs::remove_dir_all(&root);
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

#[cfg(test)]
mod rename_tests {
    use super::*;

    fn write_problem(dir: &Path, title: &str) {
        fs::create_dir_all(dir).unwrap();
        fs::write(dir.join("main.cpp"), "int main(){}").unwrap();
        fs::write(
            dir.join("question.json"),
            format!("{{\"name\":\"{title}\"}}"),
        )
        .unwrap();
    }

    /// 旧的中文目录会按映射认出来并删除，不再铺第二份
    #[test]
    fn legacy_dir_is_cleaned_up() {
        let root = std::env::temp_dir().join("icnana-seed-root-legacy");
        let ws = std::env::temp_dir().join("icnana-seed-ws-legacy");
        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&ws);

        write_problem(&root.join("example-1-manual"), "示范-1 手动对答");
        write_problem(&ws.join("示范-1-手动对答"), "示范-1-手动对答");

        assert_eq!(seed_from(&root, &ws), 0, "旧目录存在时不该再铺一份");
        assert!(!ws.join("示范-1-手动对答").exists(), "旧目录应被清理");
        assert!(!ws.join("example-1-manual").exists());

        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&ws);
    }

    /// 老版本的示例是中文目录名：改名后不能在工作区里铺第二份
    #[test]
    fn renamed_example_is_not_duplicated() {
        let root = std::env::temp_dir().join("icnana-seed-root-rename");
        let ws = std::env::temp_dir().join("icnana-seed-ws-rename");
        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&ws);

        write_problem(&root.join("example-1-manual"), "示范-1 手动对答");
        // 用户工作区里已经有老名字的同一道题
        write_problem(&ws.join("示范-1-手动对答"), "示范-1 手动对答");

        assert_eq!(seed_from(&root, &ws), 0, "同一道题不该铺第二份");
        assert!(!ws.join("example-1-manual").exists());

        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&ws);
    }
}
