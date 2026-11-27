//! AtCoder 题面解析（内置解析器）。
//!
//! AtCoder 是服务端渲染的静态 HTML，`#task-statement` 里分 `.lang-en` / `.lang-ja`。
//! TeX 以原文塞在 `<var>` 里（前端 KaTeX 渲染），这里包成 `$...$` 交给 remark-math。

use scraper::{ElementRef, Html, Selector};

/// 把 AtCoder 题目页 HTML 转成 Markdown
pub fn parse_statement(html: &str) -> Result<String, String> {
    let doc = Html::parse_document(html);

    let title_sel = Selector::parse("title").unwrap();
    let title = doc
        .select(&title_sel)
        .next()
        .map(|t| t.text().collect::<String>())
        .unwrap_or_default();
    // AtCoder 的 <title> 形如 "A - N-choice question - AtCoder Beginner Contest 300"
    // 只砍掉最后那段站点名，题目名里的 " - " 要留着
    // 有的页面带站点后缀（" - AtCoder Beginner Contest 300"），有的不带；
    // 只砍站点名，题目名里的 " - " 要留着
    let title = title.split(" - AtCoder").next().unwrap_or(&title).trim().to_string();

    let statement_sel = Selector::parse("#task-statement").unwrap();
    let statement = doc
        .select(&statement_sel)
        .next()
        .ok_or_else(|| "页面上找不到 #task-statement（题目可能已下架或需要登录）".to_string())?;

    // 优先英文，其次日文，最后拿整块
    let en_sel = Selector::parse(".lang-en").unwrap();
    let ja_sel = Selector::parse(".lang-ja").unwrap();
    let body = statement
        .select(&en_sel)
        .next()
        .or_else(|| statement.select(&ja_sel).next())
        .unwrap_or(statement);

    let mut out = String::new();
    render(body, &mut out, false);
    let body_md = tidy(&out);

    Ok(format!("# {title}\n\n{body_md}\n"))
}

fn tidy(text: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut blank = 0;
    for raw in text.lines() {
        let line = raw.trim_end().to_string();
        if line.trim().is_empty() {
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

/// 是不是「样例」区块（AtCoder 用 "Sample Input 1" / 「入力例 1」）
fn looks_like_sample(text: &str) -> bool {
    let lower = text.to_lowercase();
    lower.contains("sample") || text.contains("入力例") || text.contains("出力例")
}

/// KaTeX 会把原始 TeX 塞进 <annotation encoding="application/x-tex">
fn find_annotation(el: ElementRef) -> Option<String> {
    let sel = Selector::parse("annotation").unwrap();
    el.select(&sel)
        .next()
        .map(|a| a.text().collect::<String>().trim().to_string())
}

fn render(el: ElementRef, out: &mut String, in_sample: bool) {
    // 同层往下扫时要记住「现在是不是在样例区」：
    // <h3>Sample Input 1</h3> 和它后面的 <pre> 是兄弟节点，必须靠这个变量传递
    let mut sample_ctx = in_sample;

    for node in el.children() {
        if let Some(text) = node.value().as_text() {
            // 不能直接 trim：行内元素之间的空格会被吃掉（"Given $x$ , compute"）
            let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
            let leading = text.starts_with(char::is_whitespace);
            let trailing = text.ends_with(char::is_whitespace);

            if collapsed.is_empty() {
                if !out.ends_with(' ') && !out.ends_with('\n') {
                    out.push(' ');
                }
            } else {
                if leading && !out.ends_with(' ') && !out.ends_with('\n') {
                    out.push(' ');
                }
                out.push_str(&collapsed);
                if trailing {
                    out.push(' ');
                }
            }
            continue;
        }

        let Some(child) = ElementRef::wrap(node) else {
            continue;
        };
        let name = child.value().name();

        match name {
            // AtCoder 服务端把 TeX 原样塞在 <var> 里，由前端 KaTeX 渲染 →
            // 我们直接包成 $...$，交给前端的 remark-math 处理
            "var" => {
                let tex: String = child.text().collect::<String>();
                let tex = tex.trim();
                if !tex.is_empty() {
                    out.push_str(&format!("${tex}$"));
                }
            }

            // 已经在页面里渲染好的 KaTeX：从 annotation 里取回原始 TeX
            "span" if find_annotation(child).is_some() => {
                if let Some(tex) = find_annotation(child) {
                    if child.value().classes().any(|c| c == "katex-display") {
                        out.push_str(&format!("\n\n$$\n{tex}\n$$\n\n"));
                    } else {
                        out.push_str(&format!("${tex}$"));
                    }
                }
            }

            "h2" | "h3" | "h4" | "h5" => {
                let level = match name {
                    "h4" => "###",
                    "h5" => "####",
                    _ => "##",
                };
                let text: String = child.text().collect::<String>();
                let text = text.trim();
                if !text.is_empty() {
                    // 样例小区的标题（Sample Input 1 / 入力例 1）后面跟着的 pre 才是样例
                    sample_ctx = looks_like_sample(text);
                    out.push_str(&format!("\n\n{level} {text}\n\n"));
                }
            }

            "p" => {
                let mut inner = String::new();
                render(child, &mut inner, sample_ctx);
                let inner = inner.trim().to_string();
                if !inner.is_empty() {
                    out.push_str(&format!("\n\n{inner}\n\n"));
                }
            }

            "pre" => {
                let code: String = child.text().collect::<String>();
                let code = code.trim_end();
                // 两种 pre：
                //   样例 → ``` 裸围栏（前端「导入样例」只会抓这种）
                //   格式说明 → ```text（保持等宽排版，但不算样例）
                if sample_ctx {
                    out.push_str(&format!("\n\n```\n{code}\n```\n\n"));
                } else {
                    out.push_str(&format!("\n\n```text\n{code}\n```\n\n"));
                }
            }

            "ul" | "ol" => {
                out.push('\n');
                let li_sel = Selector::parse("li").unwrap();
                for (i, li) in child.select(&li_sel).enumerate() {
                    let mut item = String::new();
                    render(li, &mut item, sample_ctx);
                    let item = item.trim().to_string();
                    if item.is_empty() {
                        continue;
                    }
                    if name == "ol" {
                        out.push_str(&format!("{}. {}\n", i + 1, item));
                    } else {
                        out.push_str(&format!("- {item}\n"));
                    }
                }
                out.push('\n');
            }

            "br" => out.push('\n'),

            _ => {
                // 标题里带 Sample 就把后续内容标成样例区
                render(child, out, sample_ctx);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ABC300A: &str = include_str!("../../../tests/fixtures/atcoder_abc300a.html");

    #[test]
    fn parses_title_and_statement() {
        let md = parse_statement(ABC300A).expect("应当能解析");
        assert!(md.starts_with("# A - N-choice question"), "标题不对：\n{md}");
        assert!(md.len() > 300, "正文太短，可能没抽到内容：{} 字节", md.len());
    }

    #[test]
    fn sample_blocks_become_fenced_code() {
        let md = parse_statement(ABC300A).expect("应当能解析");
        assert!(md.contains("```"), "样例应该是围栏代码块：\n{md}");
    }

    #[test]
    fn missing_statement_is_a_clear_error() {
        let err = parse_statement("<html><body><p>nothing here</p></body></html>").unwrap_err();
        assert!(err.contains("task-statement"), "错误信息要说清原因：{err}");
    }

    /// 公式：KaTeX 的 annotation 要还原成 $...$
    #[test]
    fn katex_is_converted_back_to_dollar() {
        let html = r##"
        <html><head><title>T - X</title></head><body>
        <div id="task-statement"><div class="lang-en">
          <h3>Sample Input 1</h3>
          <p>Given <span class="katex"><span class="katex-mathml"><math>
            <semantics><mrow></mrow><annotation encoding="application/x-tex">a^2+b^2</annotation></semantics>
          </math></span><span class="katex-html">a²</span></span>, compute.</p>
          <pre>1 2</pre>
        </div></div></body></html>
        "##;

        let md = parse_statement(html).expect("应当能解析");
        assert!(md.contains("$a^2+b^2$"), "公式没还原：\n{md}");
        assert!(md.contains("```"), "样例围栏没生成：\n{md}");
    }
}

#[cfg(test)]
mod peek {
    use super::*;

    /// 手动跑：cargo test --lib peek_parsed -- --nocapture
    /// 用来肉眼检查解析出来的 Markdown 长什么样。
    #[test]
    fn peek_parsed() {
        let md = parse_statement(include_str!("../../../tests/fixtures/atcoder_abc300a.html")).unwrap();
        println!("----- 解析结果 -----\n{md}\n----- 结束 -----");
    }
}
