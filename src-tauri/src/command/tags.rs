//! 题目的算法标签（手动打）+ 分类统计。
//!
//! 标签存在每道题的 question.json 里（`tags` 数组），
//! 不额外建库：题目文件删掉，标签自然跟着走。

use std::fs;

use crate::utils::ic_fs;

/// 读一道题的标签
#[tauri::command]
pub fn get_problem_tags(stem: String) -> Result<Vec<String>, String> {
    let path = ic_fs::workspace_question(&stem);
    let text = fs::read_to_string(&path).map_err(|e| format!("读取 question.json 失败: {e}"))?;
    let json: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("question.json 格式有问题: {e}"))?;
    Ok(json["tags"]
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default())
}

/// 覆盖设置一道题的标签（保留 question.json 里的其它字段）
#[tauri::command]
pub fn set_problem_tags(stem: String, tags: Vec<String>) -> Result<(), String> {
    let path = ic_fs::workspace_question(&stem);
    if !path.exists() {
        return Err(format!("题目「{stem}」还没有 question.json"));
    }

    let text = fs::read_to_string(&path).map_err(|e| format!("读取 question.json 失败: {e}"))?;
    let mut json: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("question.json 格式有问题: {e}"))?;

    // 去重 + 去空白，顺序按传入的来
    let mut cleaned: Vec<String> = Vec::new();
    for tag in tags {
        let tag = tag.trim().to_string();
        if !tag.is_empty() && !cleaned.contains(&tag) {
            cleaned.push(tag);
        }
    }

    // 原来的标签，用来算「这次新记了哪些」
    let previous: Vec<String> = json["tags"]
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();

    let object = json
        .as_object_mut()
        .ok_or_else(|| "question.json 不是一个对象".to_string())?;
    object.insert(
        "tags".to_string(),
        serde_json::Value::Array(cleaned.iter().map(|t| serde_json::Value::String(t.clone())).collect()),
    );

    let text = serde_json::to_string_pretty(&json).map_err(|e| e.to_string())?;
    fs::write(&path, text).map_err(|e| format!("写入 question.json 失败: {e}"))?;

    // 记录本题 → 顺手更新知识点回访（新算法补进去，已有的记成今天）
    let added: Vec<String> = cleaned
        .iter()
        .filter(|tag| !previous.contains(tag))
        .cloned()
        .collect();
    crate::command::user::touch_topics(&added)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// tags 去重、去空白、保序
    #[test]
    fn tags_are_cleaned_and_ordered() {
        let input = vec!["二分".to_string(), " 二分 ".to_string(), "".to_string(), "dp".to_string()];
        let mut cleaned: Vec<String> = Vec::new();
        for tag in input {
            let tag = tag.trim().to_string();
            if !tag.is_empty() && !cleaned.contains(&tag) {
                cleaned.push(tag);
            }
        }
        assert_eq!(cleaned, vec!["二分", "dp"]);
    }
}
