//! 洛谷题面解析（内置解析器）。
//!
//! 洛谷把整道题的数据塞在页面的 `<script id="lentille-context" type="application/json">`
//! 里（前端拿它渲染），所以不需要爬 DOM——直接把这个 JSON 取出来拼 Markdown。
//! 好处是：字段是结构化的，题面里已经是 `$...$` 形式的 LaTeX，不用还原。

use serde_json::Value;

/// 从页面 HTML 里取出 lentille-context 的题目对象
pub fn extract_problem(html: &str) -> Option<Value> {
    let start_pattern = "id=\"lentille-context\" type=\"application/json\">";
    let start = html.find(start_pattern)? + start_pattern.len();
    let tail = &html[start..];
    let end = tail.find("</script>")?;

    let full: Value = serde_json::from_str(&tail[..end]).ok()?;
    Some(full["data"]["problem"].clone())
}

fn as_text(value: &Value) -> String {
    value.as_str().unwrap_or("").trim().to_string()
}

pub fn parse(html: &str) -> Result<String, String> {
    let problem = extract_problem(html)
        .ok_or_else(|| "洛谷页面里没有找到题目数据（可能需要登录或题目已下架）".to_string())?;

    // 洛谷的题名在 problem.name（contenu 里的 name 是同一份，但老版本只有后者）
    let title = {
        let top = as_text(&problem["name"]);
        if top.is_empty() {
            as_text(&problem["contenu"]["name"])
        } else {
            top
        }
    };

    // 不同时期/语言下这个字段叫 contenu 或 content
    let content = if problem["contenu"].is_object() {
        &problem["contenu"]
    } else if problem["content"].is_object() {
        &problem["content"]
    } else {
        &problem
    };

    let description = as_text(&content["description"]);
    let input_format = as_text(&content["formatI"]);
    let output_format = as_text(&content["formatO"]);
    let hint = as_text(&content["hint"]);

    let mut md = format!(
        "# {}\n\n## 题目描述\n{}\n",
        if title.is_empty() { "Unknown".to_string() } else { title },
        description
    );

    if !input_format.is_empty() {
        md.push_str(&format!("\n## 输入格式\n{input_format}\n"));
    }
    if !output_format.is_empty() {
        md.push_str(&format!("\n## 输出格式\n{output_format}\n"));
    }

    md.push_str("\n## 输入输出样例\n");

    let samples = problem["samples"]
        .as_array()
        .or_else(|| content["samples"].as_array());

    match samples {
        Some(list) if !list.is_empty() => {
            for (i, sample) in list.iter().enumerate() {
                // 洛谷有时给字符串、有时给数字，统一转成字符串
                let text = |v: &Value| -> String {
                    v.as_str()
                        .map(|s| s.to_string())
                        .unwrap_or_else(|| v.to_string())
                };
                let input = text(&sample[0]);
                let output = text(&sample[1]);
                if !input.trim().is_empty() {
                    md.push_str(&format!("\n#### 样例输入 #{}\n```\n{input}\n```\n", i + 1));
                }
                if !output.trim().is_empty() {
                    md.push_str(&format!("\n#### 样例输出 #{}\n```\n{output}\n```\n", i + 1));
                }
            }
        }
        _ => md.push_str("\n（这题没有样例）\n"),
    }

    if !hint.is_empty() {
        md.push_str(&format!("\n## 说明/提示\n{hint}\n"));
    }

    Ok(md)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(problem: &str) -> String {
        format!(
            r#"<html><body><script id="lentille-context" type="application/json">{problem}</script></body></html>"#
        )
    }

    #[test]
    fn parses_problem_json() {
        let html = page(
            r#"{"data":{"problem":{"name":"测试题","samples":[["5","120"]],"contenu":{
                "description":"给定 $n$，求 $n!$。",
                "formatI":"一行一个整数 $n$。",
                "formatO":"输出答案。",
                "hint":"注意 $n \\le 10^5$。"
            }}}}"#,
        );

        let md = parse(&html).expect("应当能解析");
        assert!(md.starts_with("# 测试题"), "标题不对：\n{md}");
        assert!(md.contains("## 题目描述"));
        assert!(md.contains("## 输入格式"));
        assert!(md.contains("## 输出格式"));
        assert!(md.contains("```\n5\n```"), "样例输入没抽出来：\n{md}");
        assert!(md.contains("```\n120\n```"), "样例输出没抽出来：\n{md}");
        assert!(md.contains("## 说明/提示"));
        // LaTeX 原样保留
        assert!(md.contains("$n!$"), "公式被破坏了：\n{md}");
    }

    #[test]
    fn missing_context_is_a_clear_error() {
        let err = parse("<html><body>nothing</body></html>").unwrap_err();
        assert!(err.contains("题目数据"), "错误要说清原因：{err}");
    }
}
