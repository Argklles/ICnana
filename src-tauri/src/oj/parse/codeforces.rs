//! Codeforces 题面解析（内置解析器）。
//!
//! 输入是 `.problem-statement` 的 outerHTML（MathJax 已经在前端被替换成 `$...$` 文本），
//! 按 section 抽成 Markdown：
//!   .header                 标题/时限/内存
//!   .input-specification    输入格式
//!   .output-specification   输出格式
//!   .interaction-specification  交互（交互题专有）
//!   .sample-test            样例（交互题里是交互日志）
//!   .note                   说明/提示

use scraper::{ElementRef, Html, Selector};

const SECTION_INPUT: &str = ".input-specification";
const SECTION_OUTPUT: &str = ".output-specification";
const SECTION_INTERACTION: &str = ".interaction-specification";
const SECTION_NOTE: &str = ".note";

/// 元素里的可见文本：块级元素之间补换行，行内元素之间补空格
fn text_of(el: ElementRef) -> String {
    let mut out = String::new();
    walk(el, &mut out);
    tidy(&out)
}

/// CF 把 LaTeX 原文放在 `<script type="math/tex">` 里（前端 MathJax 渲染），
/// 走 HTTP 抓的页面没有渲染过，得自己还原成 `$...$`
fn math_script(el: ElementRef) -> Option<(String, bool)> {
    let value = el.value();
    if value.name() != "script" {
        return None;
    }
    let kind = value.attr("type")?;
    if !kind.starts_with("math/tex") {
        return None;
    }
    let display = kind.contains("mode=display");
    Some((el.text().collect::<String>().trim().to_string(), display))
}

fn walk(el: ElementRef, out: &mut String) {
    for node in el.children() {
        if let Some(text) = node.value().as_text() {
            out.push_str(&text.replace('\u{a0}', " "));
            continue;
        }
        let Some(child) = ElementRef::wrap(node) else { continue };
        let name = child.value().name();

        // 公式脚本：直接换成 $...$ / $$...$$
        if let Some((tex, display)) = math_script(child) {
            if tex.is_empty() {
                continue;
            }
            if display {
                out.push_str(&format!("\n\n$$\n{tex}\n$$\n\n"));
            } else {
                out.push_str(&format!("${tex}$"));
            }
            continue;
        }
        match name {
            "br" => out.push('\n'),
            "p" | "div" | "section" | "li" | "tr" | "h1" | "h2" | "h3" | "h4" => {
                if !out.ends_with('\n') {
                    out.push('\n');
                }
                walk(child, out);
                if !out.ends_with('\n') {
                    out.push('\n');
                }
            }
            "td" | "th" => {
                walk(child, out);
                out.push('\t');
            }
            _ => walk(child, out),
        }
    }
}

fn tidy(text: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut blank = 0;
    for raw in text.lines() {
        let line = raw.split_whitespace().collect::<Vec<_>>().join(" ");
        if line.is_empty() {
            blank += 1;
            if blank > 1 {
                continue;
            }
        } else {
            blank = 0;
        }
        lines.push(line);
    }
    lines.join("\n").trim().to_string()
}

fn section_text(doc: &Html, selector: &str) -> String {
    let Ok(sel) = Selector::parse(selector) else {
        return String::new();
    };
    doc.select(&sel)
        .next()
        .map(|el| text_of(el))
        .unwrap_or_default()
}

/// 样例：`<div class="sample-test"><div class="input"><pre>…</pre></div><div class="output"><pre>…</pre></div>`
fn samples(doc: &Html) -> Vec<(String, String)> {
    let (Ok(test_sel), Ok(pre_sel)) = (Selector::parse(".sample-test"), Selector::parse("pre")) else {
        return Vec::new();
    };
    let (Ok(input_sel), Ok(output_sel)) = (Selector::parse(".input"), Selector::parse(".output")) else {
        return Vec::new();
    };

    let mut out = Vec::new();
    for test in doc.select(&test_sel) {
        let Some(input_box) = test.select(&input_sel).next() else { continue };
        let Some(output_box) = test.select(&output_sel).next() else { continue };
        let input = input_box
            .select(&pre_sel)
            .next()
            .map(|p| p.text().collect::<String>().trim_end().to_string())
            .unwrap_or_default();
        let output = output_box
            .select(&pre_sel)
            .next()
            .map(|p| p.text().collect::<String>().trim_end().to_string())
            .unwrap_or_default();
        out.push((input, output));
    }
    out
}

/// 交互题没有 sample-test 时，交互日志（`< 2` / `> +-`）藏在普通 pre 里
fn interaction_log(doc: &Html) -> String {
    let Ok(pre_sel) = Selector::parse("pre") else {
        return String::new();
    };
    doc.select(&pre_sel)
        .map(|p| p.text().collect::<String>().trim().to_string())
        .filter(|text| {
            if text.is_empty() {
                return false;
            }
            let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
            !lines.is_empty() && lines.iter().all(|l| {
                let t = l.trim_start();
                t.starts_with('<') || t.starts_with('>')
            })
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn parse(html: &str) -> Result<String, String> {
    let doc = Html::parse_document(html);

    let title = {
        let sel = Selector::parse(".problem-statement .header .title").ok();
        sel.and_then(|s| doc.select(&s).next())
            .map(text_of)
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| "Unknown".to_string())
    };

    // 描述：.header 后面的第一个 div
    let description = {
        let Ok(sel) = Selector::parse(".problem-statement > div") else {
            return Err("解析页面结构失败".to_string());
        };
        doc.select(&sel)
            .filter(|el| !el.value().classes().any(|c| c == "header"))
            .map(text_of)
            .find(|t| !t.is_empty())
            .unwrap_or_default()
    };

    let input_fmt = section_text(&doc, SECTION_INPUT);
    let output_fmt = section_text(&doc, SECTION_OUTPUT);
    let interaction = section_text(&doc, SECTION_INTERACTION);
    let note = section_text(&doc, SECTION_NOTE);

    let mut md = format!("# {title}\n\n## 题目描述\n{description}\n");

    if !input_fmt.is_empty() {
        md.push_str(&format!("\n## 输入格式\n{input_fmt}\n"));
    }
    if !output_fmt.is_empty() {
        md.push_str(&format!("\n## 输出格式\n{output_fmt}\n"));
    }
    if !interaction.is_empty() {
        md.push_str(&format!("\n## 交互\n{interaction}\n"));
    }

    let pairs = samples(&doc);
    md.push_str("\n## 输入输出样例\n");
    if !pairs.is_empty() {
        for (i, (input, output)) in pairs.iter().enumerate() {
            if !input.trim().is_empty() {
                md.push_str(&format!("\n#### 样例输入 #{}\n```\n{input}\n```\n", i + 1));
            }
            if !output.trim().is_empty() {
                md.push_str(&format!("\n#### 样例输出 #{}\n```\n{output}\n```\n", i + 1));
            }
        }
    } else {
        let log = interaction_log(&doc);
        if log.is_empty() {
            md.push_str("\n（本题无固定样例，交互过程见上面的「交互」一节）\n");
        } else {
            md.push_str(&format!(
                "\n交互日志（`<` 是程序读到的，`>` 是程序输出的）：\n\n```\n{log}\n```\n"
            ));
        }
    }

    if !note.is_empty() {
        md.push_str(&format!("\n## 说明/提示\n{note}\n"));
    }

    Ok(md)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_page() -> &'static str {
        r#"
        <div class="problem-statement">
          <div class="header"><div class="title">A. Watermelon</div></div>
          <div><p>Given $w$, decide whether it can be split.</p></div>
          <div class="input-specification"><p>The first line contains $w$.</p></div>
          <div class="output-specification"><p>Print YES or NO.</p></div>
          <div class="sample-test">
            <div class="input"><div class="title">Input</div><pre>8
</pre></div>
            <div class="output"><div class="title">Output</div><pre>YES
</pre></div>
          </div>
          <div class="note"><p>Sample note</p></div>
        </div>
        "#
    }

    #[test]
    fn parses_basic_sections() {
        let md = parse(sample_page()).expect("应当能解析");
        assert!(md.starts_with("# A. Watermelon"), "标题不对：\n{md}");
        assert!(md.contains("## 题目描述"));
        assert!(md.contains("## 输入格式"));
        assert!(md.contains("## 输出格式"));
        assert!(md.contains("## 输入输出样例"));
        assert!(md.contains("## 说明/提示"));
    }

    #[test]
    fn samples_are_fenced_in_order() {
        let md = parse(sample_page()).expect("应当能解析");
        let input_pos = md.find("```\n8\n```").expect("样例输入没抽出来");
        let output_pos = md.find("```\nYES\n```").expect("样例输出没抽出来");
        assert!(input_pos < output_pos, "输入要排在输出前面（导入样例靠这个顺序）");
    }

    /// 交互题：抓 Interaction 段，并用交互日志代替样例
    #[test]
    fn interactive_problem_keeps_protocol_and_log() {
        let html = r#"
        <div class="problem-statement">
          <div class="header"><div class="title">B2. Stones</div></div>
          <div><p>This is an interactive problem.</p></div>
          <div class="interaction-specification"><p>Read $n$, print $s$, read $k$.</p></div>
          <pre>&lt; 2
&gt; +-
&lt; 0</pre>
        </div>
        "#;

        let md = parse(html).expect("应当能解析");
        assert!(md.contains("## 交互"), "缺少交互一节：\n{md}");
        assert!(md.contains("Read $n$, print $s$"), "交互协议正文丢了");
        assert!(md.contains("交互日志"), "应该用交互日志代替样例：\n{md}");
        assert!(md.contains("> +-"), "交互日志内容要原样保留");
    }
}

#[cfg(test)]
mod math_tests {
    use super::*;

    /// HTTP 抓下来的 CF 页面里，公式是未渲染的 math/tex 脚本
    #[test]
    fn mathjax_scripts_become_dollar_math() {
        let html = r#"
        <div class="problem-statement">
          <div class="header"><div class="title">A. X</div></div>
          <div><p>Given <script type="math/tex">n</script> and <script type="math/tex; mode=display">\sum i</script>.</p></div>
        </div>
        "#;
        let md = parse(html).expect("应当能解析");
        assert!(md.contains("$n$"), "行内公式没还原：\n{md}");
        assert!(md.contains("$$"), "行间公式没还原：\n{md}");
        assert!(md.contains("\\sum i"), "公式内容丢了：\n{md}");
    }
}
