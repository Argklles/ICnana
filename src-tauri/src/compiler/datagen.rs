//! 表单模式的数据生成：按「输入结构」直接造数据。
//!
//! 跟代码模式的区别：这里不编译 testlib 生成器，纯 Rust 生成——
//! 快（毫秒级）、不需要编译器、错误信息也准。
//!
//! 逐点差异靠**参数串**表达（`n=1..10 t.shape=chain`），由
//! `command::gen` 按「第几个测试点命中了哪条规则」传进来。

use serde::{Deserialize, Serialize};

fn default_base() -> u64 {
    1
}

/// 输入结构里的一个字段
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct FormField {
    /// int / ints / perm / tree / string
    pub kind: String,
    /// 字段名：其它字段引用它，逐点参数也用它定位（默认 n / a / t / s / p）
    #[serde(default)]
    pub name: String,
    /// 引用哪个变量当数量（数组/排列/树/字符串用）
    #[serde(default)]
    pub count_from: String,
    /// 值域（ints 用；int 选 custom 时也用它）
    #[serde(default)]
    pub min: u64,
    #[serde(default)]
    pub max: u64,
    /// line = 一行 n 个；each = 每行一个
    #[serde(default)]
    pub layout: String,
    /// tree 的形态：random / chain / star
    #[serde(default)]
    pub shape: String,
    /// 点编号的起点（多数题是 1，有的题从 0 开始）
    #[serde(default = "default_base")]
    pub base: u64,
    /// 单个整数的取值来源：custom（自己填 min~max）/ ref（min~引用变量）
    #[serde(default)]
    pub int_bound: String,
    /// string 的字符集：lower / upper / digit / lowernum / alnum
    #[serde(default)]
    pub charset: String,
}

impl FormField {
    /// 字段的有效名字：没填就按类型给个默认的
    pub fn effective_name(&self, index: usize) -> String {
        let name = self.name.trim();
        if !name.is_empty() {
            return name.to_string();
        }
        match self.kind.as_str() {
            "int" => {
                if index == 0 {
                    "n".to_string()
                } else {
                    format!("v{index}")
                }
            }
            "ints" => "a".to_string(),
            "perm" => "p".to_string(),
            "tree" => "t".to_string(),
            "string" => "s".to_string(),
            _ => format!("f{index}"),
        }
    }
}

/// xorshift64*：不引 rand 依赖，够用且可复现
pub struct Rng {
    state: u64,
}

impl Rng {
    pub fn new(seed: u64) -> Self {
        // 种子 0 会让 xorshift 卡死，兜一下
        Self {
            state: if seed == 0 { 0x9e37_79b9_7f4a_7c15 } else { seed },
        }
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    /// [lo, hi] 闭区间
    pub fn range(&mut self, lo: u64, hi: u64) -> u64 {
        if hi <= lo {
            return lo;
        }
        let span = hi - lo + 1;
        lo + self.next_u64() % span
    }

    /// 打乱一个序列（Fisher-Yates）
    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        if items.len() < 2 {
            return;
        }
        for i in (1..items.len()).rev() {
            let j = (self.next_u64() % (i as u64 + 1)) as usize;
            items.swap(i, j);
        }
    }

    fn pick(&mut self, items: &[u8]) -> u8 {
        let idx = (self.next_u64() % items.len() as u64) as usize;
        items[idx]
    }
}

pub struct FormOptions<'a> {
    pub fields: &'a [FormField],
    /// 逐点参数串，例如 `n=1..10 t.shape=chain`；空串表示全用默认
    pub overrides: &'a str,
    pub seed: u64,
}

/// 按字段表造出一份输入数据
pub fn generate(options: &FormOptions<'_>) -> Result<String, String> {
    if options.fields.is_empty() {
        return Err("输入结构是空的：先加一个字段".to_string());
    }

    let fields = apply_overrides(options.fields, options.overrides)?;
    let mut rng = Rng::new(options.seed);
    let mut out = String::new();
    // 变量表：整数与各字段长度，供后面的字段引用
    let mut vars: Vec<(String, u64)> = Vec::new();

    for (idx, field) in fields.iter().enumerate() {
        let name = field.effective_name(idx);
        match field.kind.as_str() {
            "int" => {
                let value = match field.int_bound.as_str() {
                    "ref" => {
                        let target = field.count_from.trim();
                        if target.is_empty() {
                            return Err(format!(
                                "字段 {name} 选了「上界引用变量」，但没说是哪个变量"
                            ));
                        }
                        // 上界是「关于前面变量的式子」，比如 n/2、n*(n-1)/2
                        let upper = eval_expr(target, &vars)
                            .map_err(|e| format!("字段 {name} 的上界算不出来：{e}"))? as u64;
                        let lower = field.min.min(upper);
                        rng.range(lower, upper)
                    }
                    _ => {
                        if field.min > field.max {
                            return Err(format!(
                                "字段 {name} 的取值区间写反了：{} > {}",
                                field.min, field.max
                            ));
                        }
                        rng.range(field.min, field.max)
                    }
                };
                out.push_str(&format!("{value}\n"));
                vars.push((name, value));
            }
            "ints" => {
                let count = resolve_count(field, &name, &vars)?;
                if field.min > field.max {
                    return Err(format!("字段 {name} 的值域写反了"));
                }
                let values: Vec<u64> = (0..count)
                    .map(|_| rng.range(field.min, field.max))
                    .collect();
                push_numbers(&mut out, &values, &field.layout);
                vars.push((name, count as u64));
            }
            "perm" => {
                let count = resolve_count(field, &name, &vars)?;
                let mut values: Vec<u64> = (1u64..=count.max(1) as u64).collect();
                rng.shuffle(&mut values);
                push_numbers(&mut out, &values, &field.layout);
                vars.push((name, count as u64));
            }
            "tree" => {
                let count = resolve_count(field, &name, &vars)?;
                push_tree(&mut out, &mut rng, count, &field.shape, field.base);
                vars.push((name, count as u64));
            }
            "string" => {
                let count = resolve_count(field, &name, &vars)?;
                let alphabet = charset_bytes(&field.charset);
                let text: String = (0..count).map(|_| rng.pick(alphabet) as char).collect();
                out.push_str(&text);
                out.push('\n');
                vars.push((name, count as u64));
            }
            other => {
                return Err(format!(
                    "字段 {name} 的类型「{other}」还不支持（可选 int/ints/perm/tree/string）"
                ));
            }
        }
    }

    Ok(out)
}

/// 求值「关于变量的式子」，比如 `n/2`、`n*(n-1)/2`、`min(n, 1000)`。
///
/// 只支持整数运算：+ - * / ( )、min(a,b)、max(a,b)，够描述题目里的常见约束。
/// 变量必须是前面已经定义的字段。
pub fn eval_expr(expr: &str, vars: &[(String, u64)]) -> Result<i64, String> {
    let chars: Vec<char> = expr.chars().collect();
    let mut pos = 0usize;
    let mut parser = ExprParser {
        chars: &chars,
        pos: &mut pos,
        vars,
    };
    let value = parser.parse_sum()?;
    parser.skip_spaces();
    if *parser.pos < chars.len() {
        return Err(format!("式子「{expr}」里有看不懂的部分：「{}」", chars[*parser.pos..].iter().collect::<String>().trim()));
    }
    if value < 0 {
        return Err(format!("式子「{expr}」算出来是负数"));
    }
    Ok(value)
}

struct ExprParser<'a> {
    chars: &'a [char],
    pos: &'a mut usize,
    vars: &'a [(String, u64)],
}

impl<'a> ExprParser<'a> {
    fn peek(&self) -> Option<char> {
        self.chars.get(*self.pos).copied()
    }

    fn skip_spaces(&mut self) {
        while matches!(self.peek(), Some(c) if c.is_whitespace()) {
            *self.pos += 1;
        }
    }

    fn eat(&mut self, want: char) -> bool {
        self.skip_spaces();
        if self.peek() == Some(want) {
            *self.pos += 1;
            true
        } else {
            false
        }
    }

    fn parse_sum(&mut self) -> Result<i64, String> {
        let mut value = self.parse_product()?;
        loop {
            self.skip_spaces();
            match self.peek() {
                Some('+') => {
                    *self.pos += 1;
                    value = value.saturating_add(self.parse_product()?);
                }
                Some('-') => {
                    *self.pos += 1;
                    value = value.saturating_sub(self.parse_product()?);
                }
                _ => return Ok(value),
            }
        }
    }

    fn parse_product(&mut self) -> Result<i64, String> {
        let mut value = self.parse_atom()?;
        loop {
            self.skip_spaces();
            match self.peek() {
                Some('*') => {
                    *self.pos += 1;
                    value = value.saturating_mul(self.parse_atom()?);
                }
                Some('/') => {
                    *self.pos += 1;
                    let divisor = self.parse_atom()?;
                    if divisor == 0 {
                        return Err("式子里除以 0".to_string());
                    }
                    value /= divisor;
                }
                _ => return Ok(value),
            }
        }
    }

    fn parse_atom(&mut self) -> Result<i64, String> {
        self.skip_spaces();
        match self.peek() {
            Some('(') => {
                *self.pos += 1;
                let value = self.parse_sum()?;
                if !self.eat(')') {
                    return Err("括号没配上".to_string());
                }
                Ok(value)
            }
            Some(c) if c.is_ascii_digit() => {
                let start = *self.pos;
                while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                    *self.pos += 1;
                }
                let text: String = self.chars[start..*self.pos].iter().collect();
                text.parse::<i64>().map_err(|_| format!("数字「{text}」太大"))
            }
            Some(c) if c.is_ascii_alphabetic() || c == '_' => {
                let start = *self.pos;
                while matches!(self.peek(), Some(c) if c.is_ascii_alphanumeric() || c == '_') {
                    *self.pos += 1;
                }
                let name: String = self.chars[start..*self.pos].iter().collect();

                // min(a, b) / max(a, b)
                if (name == "min" || name == "max") && self.eat('(') {
                    let left = self.parse_sum()?;
                    if !self.eat(',') {
                        return Err(format!("{name}(...) 少了逗号"));
                    }
                    let right = self.parse_sum()?;
                    if !self.eat(')') {
                        return Err(format!("{name}(...) 少了右括号"));
                    }
                    return Ok(if name == "min" {
                        left.min(right)
                    } else {
                        left.max(right)
                    });
                }

                self.vars
                    .iter()
                    .find(|(var, _)| var == &name)
                    .map(|(_, value)| *value as i64)
                    .ok_or_else(|| format!("式子里用到的「{name}」还没定义"))
            }
            Some(c) => Err(format!("式子里出现了不认识的字符「{c}」")),
            None => Err("式子没写完".to_string()),
        }
    }
}

/// 数量来源：引用前面某个变量（整数，或者另一个数组的长度）
fn resolve_count(field: &FormField, name: &str, vars: &[(String, u64)]) -> Result<usize, String> {
    let target = field.count_from.trim();
    if target.is_empty() {
        return Err(format!(
            "字段 {name} 的数量还没选：下拉里挑一个变量（比如 n）"
        ));
    }
    // 数量同样接受式子，比如 n/2
    let value = eval_expr(target, vars)
        .map_err(|e| format!("字段 {name} 的数量算不出来：{e}"))?
        .max(0) as u64;

    if value == 0 {
        return Err(format!("字段 {name} 的数量是 0（引用的 {target} 取到了 0）"));
    }
    if value > 2_000_000 {
        return Err(format!("字段 {name} 的数量 {value} 太大（上限 2000000）"));
    }
    Ok(value as usize)
}

fn push_numbers(out: &mut String, values: &[u64], layout: &str) {
    if layout == "each" {
        for value in values {
            out.push_str(&format!("{value}\n"));
        }
    } else {
        let text: Vec<String> = values.iter().map(|v| v.to_string()).collect();
        out.push_str(&text.join(" "));
        out.push('\n');
    }
}

fn push_tree(out: &mut String, rng: &mut Rng, count: usize, shape: &str, base: u64) {
    if count == 0 {
        return;
    }
    out.push_str(&format!("{count}\n"));
    // 点编号是 base..base+count-1：父节点编号也用同一套基
    for node in 2..=count {
        let parent = match shape {
            "chain" => node - 1,
            "star" => 1,
            _ => rng.range(1, (node - 1) as u64) as usize,
        };
        // 内部按 1..count 编号，输出时整体平移到 base..base+count-1
        out.push_str(&format!(
            "{} {}\n",
            (parent as u64).saturating_sub(1) + base,
            (node as u64).saturating_sub(1) + base
        ));
    }
}

fn charset_bytes(charset: &str) -> &'static [u8] {
    match charset {
        "upper" => b"ABCDEFGHIJKLMNOPQRSTUVWXYZ",
        "digit" => b"0123456789",
        "lowernum" => b"abcdefghijklmnopqrstuvwxyz0123456789",
        "alnum" => b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789",
        _ => b"abcdefghijklmnopqrstuvwxyz",
    }
}

/// 把逐点参数串应用到字段表上，得到"这一批测试点该长什么样"
///
/// 语法：`名字=值`（整数）或 `名字.属性=值`（其它字段），空格分隔，例如
/// `n=1..10  t.shape=chain  a.val=1..1e9  a.cnt=n`
/// 一条结构化的覆盖：哪一项、哪个属性、改成什么
#[derive(Clone, Debug, PartialEq)]
pub enum OverrideValue {
    /// 整数/数组的取值范围
    Range(u64, u64),
    /// 输出布局 line / each
    Layout(String),
    /// 树形 random / chain / star
    Shape(String),
    /// 树编号起点
    Base(u64),
    /// 字符串字符集
    Charset(String),
    /// 数量：变量或式子
    Count(String),
    /// 整数改成自定义范围（规则里写 `k=1..10` 时用）
    SwitchCustom,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FieldOverride {
    pub index: usize,
    pub value: OverrideValue,
}

/// 解析逐点参数串（`n=1..10 t.shape=chain`），只做语法到结构的转换，不改字段。
///
/// 表单模式用它生成数据，导出成代码时也用它——**两边共用同一份解析**，
/// 避免「Rust 认这个式子、导出的 C++ 不认」。
pub fn parse_overrides(fields: &[FormField], text: &str) -> Result<Vec<FieldOverride>, String> {
    let mut out = Vec::new();
    if text.trim().is_empty() {
        return Ok(out);
    }

    let names: Vec<String> = fields
        .iter()
        .enumerate()
        .map(|(i, field)| field.effective_name(i))
        .collect();

    for token in text.split_whitespace() {
        let (key, value) = token
            .split_once('=')
            .ok_or_else(|| format!("参数「{token}」少了等号，应该写成 名字=值"))?;
        let value = value.trim();
        let (field_name, prop) = match key.split_once('.') {
            Some((name, prop)) => (name, prop),
            None => (key, ""),
        };

        let index = names.iter().position(|name| name == field_name).ok_or_else(|| {
            format!(
                "参数「{token}」里的字段名「{field_name}」不存在（现在的字段有：{}）",
                names.join("、")
            )
        })?;
        let field = &fields[index];
        let label = &names[index];

        match (field.kind.as_str(), prop) {
            // 整数：写一整段范围（会把这个字段切成自定义范围）
            ("int", "") => {
                let (lo, hi) = parse_range(value).map_err(|e| format!("参数「{token}」：{e}"))?;
                if field.int_bound == "ref" {
                    out.push(FieldOverride { index, value: OverrideValue::SwitchCustom });
                }
                out.push(FieldOverride { index, value: OverrideValue::Range(lo, hi) });
            }
            // 整数：只改下界 / 只改上界
            ("int", "lo") => {
                let lo = parse_num(value).ok_or_else(|| format!("参数「{token}」：下界不是合法数字"))?;
                out.push(FieldOverride { index, value: OverrideValue::Range(lo, field.max) });
            }
            ("int", "hi") => {
                let hi = parse_num(value).ok_or_else(|| format!("参数「{token}」：上界不是合法数字"))?;
                out.push(FieldOverride { index, value: OverrideValue::SwitchCustom });
                out.push(FieldOverride { index, value: OverrideValue::Range(field.min, hi) });
            }
            ("ints", "val") => {
                let (lo, hi) = parse_range(value).map_err(|e| format!("参数「{token}」：{e}"))?;
                out.push(FieldOverride { index, value: OverrideValue::Range(lo, hi) });
            }
            // 只有需要数量的字段才有 .cnt（整数没有）
            ("ints" | "perm" | "tree" | "string", "cnt") => {
                if value.is_empty() {
                    return Err(format!("参数「{token}」：数量不能空着"));
                }
                out.push(FieldOverride { index, value: OverrideValue::Count(value.to_string()) });
            }
            ("ints" | "perm", "layout") => {
                if value != "line" && value != "each" {
                    return Err(format!(
                        "参数「{token}」：布局只能是 line（一行）或 each（每行一个）"
                    ));
                }
                out.push(FieldOverride { index, value: OverrideValue::Layout(value.to_string()) });
            }
            ("tree", "shape") => {
                if !matches!(value, "random" | "chain" | "star") {
                    return Err(format!("参数「{token}」：树形只能是 random / chain / star"));
                }
                out.push(FieldOverride { index, value: OverrideValue::Shape(value.to_string()) });
            }
            ("tree", "base") => {
                let base = value
                    .parse::<u64>()
                    .map_err(|_| format!("参数「{token}」：编号起点要是非负整数"))?;
                out.push(FieldOverride { index, value: OverrideValue::Base(base) });
            }
            ("string", "charset") => {
                if !matches!(value, "lower" | "upper" | "digit" | "lowernum" | "alnum") {
                    return Err(format!(
                        "参数「{token}」：字符集只能是 lower / upper / digit / lowernum / alnum"
                    ));
                }
                out.push(FieldOverride { index, value: OverrideValue::Charset(value.to_string()) });
            }
            (_, "") => {
                return Err(format!(
                    "参数「{token}」：字段 {label} 是 {}，要写成 {label}.属性=值",
                    field.kind
                ));
            }
            (_, other) => {
                return Err(format!(
                    "参数「{token}」：{} 没有「{other}」这个属性",
                    field.kind
                ));
            }
        }
    }

    Ok(out)
}

/// 把覆盖应用到字段表上，得到"这一批测试点该长什么样"
pub fn apply_overrides(fields: &[FormField], overrides: &str) -> Result<Vec<FormField>, String> {
    let mut result = fields.to_vec();
    for item in parse_overrides(fields, overrides)? {
        let field = &mut result[item.index];
        match item.value {
            OverrideValue::Range(lo, hi) => {
                field.min = lo;
                field.max = hi;
            }
            OverrideValue::Layout(layout) => field.layout = layout,
            OverrideValue::Shape(shape) => field.shape = shape,
            OverrideValue::Base(base) => field.base = base,
            OverrideValue::Charset(charset) => field.charset = charset,
            OverrideValue::Count(count) => field.count_from = count,
            OverrideValue::SwitchCustom => field.int_bound = "custom".to_string(),
        }
    }
    Ok(result)
}

/// `5` → (5, 5)；`1..10` → (1, 10)
pub fn parse_range(text: &str) -> Result<(u64, u64), String> {
    match text.split_once("..") {
        Some((lo, hi)) => {
            let lo = parse_num(lo).ok_or_else(|| format!("「{lo}」不是合法数字"))?;
            let hi = parse_num(hi).ok_or_else(|| format!("「{hi}」不是合法数字"))?;
            if lo > hi {
                return Err(format!("区间写反了：{lo} > {hi}"));
            }
            Ok((lo, hi))
        }
        None => {
            let value = parse_num(text).ok_or_else(|| format!("「{text}」不是合法数字"))?;
            Ok((value, value))
        }
    }
}

/// 支持 `100000`、`1e5`、`1E5` 三种写法
pub fn parse_num(text: &str) -> Option<u64> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    if let Some((mantissa, exp)) = text
        .split_once(['e', 'E'])
        .map(|(m, e)| (m, e.trim_start_matches('+')))
    {
        let mantissa: f64 = mantissa.parse().ok()?;
        let exp: i32 = exp.parse().ok()?;
        let value = mantissa * 10f64.powi(exp);
        if value < 0.0 || value > u64::MAX as f64 || !value.is_finite() {
            return None;
        }
        return Some(value.round() as u64);
    }
    text.parse::<u64>().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(kind: &str, name: &str) -> FormField {
        FormField {
            kind: kind.to_string(),
            name: name.to_string(),
            count_from: String::new(),
            min: 1,
            max: 10,
            layout: "line".to_string(),
            shape: "random".to_string(),
            base: 1,
            int_bound: String::new(),
            charset: "lower".to_string(),
        }
    }

    fn structure() -> Vec<FormField> {
        let mut n = field("int", "n");
        n.min = 1;
        n.max = 10;
        let mut a = field("ints", "a");
        a.count_from = "n".to_string();
        a.min = 1;
        a.max = 100;
        vec![n, a]
    }

    fn options<'a>(fields: &'a [FormField], overrides: &'a str, seed: u64) -> FormOptions<'a> {
        FormOptions {
            fields,
            overrides,
            seed,
        }
    }

    #[test]
    fn same_seed_same_output() {
        let fields = structure();
        let a = generate(&options(&fields, "", 42)).unwrap();
        let b = generate(&options(&fields, "", 42)).unwrap();
        assert_eq!(a, b, "同种子必须完全复现");
    }

    #[test]
    fn different_seed_different_output() {
        let fields = structure();
        assert_ne!(
            generate(&options(&fields, "", 1)).unwrap(),
            generate(&options(&fields, "", 2)).unwrap()
        );
    }

    #[test]
    fn override_changes_scale() {
        let fields = structure();
        let small = generate(&options(&fields, "n=1..3", 7)).unwrap();
        let big = generate(&options(&fields, "n=50..60", 7)).unwrap();

        let small_n: u64 = small.lines().next().unwrap().parse().unwrap();
        let big_n: u64 = big.lines().next().unwrap().parse().unwrap();
        assert!((1..=3).contains(&small_n), "n 应该落在 1..3：{small_n}");
        assert!((50..=60).contains(&big_n), "n 应该落在 50..60：{big_n}");
    }

    #[test]
    fn override_changes_tree_shape() {
        let mut n = field("int", "n");
        n.min = 6;
        n.max = 6;
        let mut t = field("tree", "t");
        t.count_from = "n".to_string();
        let fields = vec![n, t];

        let chain = generate(&options(&fields, "t.shape=chain", 3)).unwrap();
        let star = generate(&options(&fields, "t.shape=star", 3)).unwrap();

        assert!(chain.contains("1 2"), "链式第一条边应是 1 2：\n{chain}");
        assert!(star.contains("1 6"), "菊花最后一跳应是 1 6：\n{star}");
    }

    #[test]
    fn override_with_unknown_field_is_a_clear_error() {
        let fields = structure();
        let err = generate(&options(&fields, "m=1..5", 1)).unwrap_err();
        assert!(err.contains("不存在"), "要说清字段名不对：{err}");
        assert!(err.contains('n'), "要列出现有字段：{err}");
    }

    #[test]
    fn override_with_malformed_value_is_rejected() {
        let fields = structure();
        let err = generate(&options(&fields, "n=abc", 1)).unwrap_err();
        assert!(err.contains("合法数字"), "要指出值不合法：{err}");
    }

    #[test]
    fn scientific_notation_is_supported() {
        assert_eq!(parse_num("1e5"), Some(100000));
        assert_eq!(parse_num("1E3"), Some(1000));
        assert_eq!(parse_num("100000"), Some(100000));
        assert_eq!(parse_range("1..1e5"), Ok((1, 100000)));
    }

    #[test]
    fn number_parse_covers_ranges() {
        assert_eq!(parse_range("7"), Ok((7, 7)));
        assert_eq!(parse_range("1..10"), Ok((1, 10)));
        assert!(parse_range("10..1").is_err(), "写反要报错");
    }

    #[test]
    fn tree_can_start_from_zero() {
        let mut n = field("int", "n");
        n.min = 4;
        n.max = 4;
        let mut t = field("tree", "t");
        t.count_from = "n".to_string();
        t.shape = "chain".to_string();
        let fields = vec![n, t];

        let out = generate(&options(&fields, "t.base=0", 7)).unwrap();
        assert!(out.contains("0 1"), "编号应从 0 开始：\n{out}");
    }

    #[test]
    fn missing_count_reference_is_a_clear_error() {
        let mut a = field("ints", "a");
        a.count_from = String::new();
        let fields = vec![a];
        let err = generate(&options(&fields, "", 1)).unwrap_err();
        assert!(err.contains("数量还没选"), "要提示选变量：{err}");
    }

    #[test]
    fn charset_override_applies() {
        let mut n = field("int", "n");
        n.min = 5;
        n.max = 5;
        let mut s = field("string", "s");
        s.count_from = "n".to_string();
        let fields = vec![n, s];

        let out = generate(&options(&fields, "s.charset=digit", 11)).unwrap();
        let line = out.lines().nth(1).unwrap();
        assert!(
            line.chars().all(|c| c.is_ascii_digit()),
            "应该全是数字：{line}"
        );
    }

    #[test]
    fn layout_override_applies() {
        let mut n = field("int", "n");
        n.min = 3;
        n.max = 3;
        let mut a = field("ints", "a");
        a.count_from = "n".to_string();
        let fields = vec![n, a];

        let out = generate(&options(&fields, "a.layout=each", 5)).unwrap();
        assert_eq!(out.lines().count(), 4, "n 一行 + 3 行数据：\n{out}");
    }

    #[test]
    fn expression_bounds_are_supported() {
        // n = 100，k ∈ [1, n/2] 应该永远不超过 50
        let mut n = field("int", "n");
        n.min = 100;
        n.max = 100;
        let mut k = field("int", "k");
        k.int_bound = "ref".to_string();
        k.count_from = "n/2".to_string();
        k.min = 1;
        let fields = vec![n, k];

        for seed in 1..=20 {
            let out = generate(&options(&fields, "", seed)).unwrap();
            let values: Vec<u64> = out.lines().map(|l| l.parse().unwrap()).collect();
            assert_eq!(values[0], 100);
            assert!((1..=50).contains(&values[1]), "k 应落在 1..50：{}", values[1]);
        }
    }

    #[test]
    fn expression_with_parentheses_and_functions() {
        let vars = vec![("n".to_string(), 10u64), ("m".to_string(), 4u64)];
        assert_eq!(eval_expr("n*(n-1)/2", &vars).unwrap(), 45);
        assert_eq!(eval_expr("min(n, m)", &vars).unwrap(), 4);
        assert_eq!(eval_expr("max(n, m) + 1", &vars).unwrap(), 11);
        assert!(eval_expr("n/0", &vars).is_err(), "除以 0 要报错");
        assert!(eval_expr("x+1", &vars).is_err(), "未定义变量要报错");
        assert!(eval_expr("n+", &vars).is_err(), "式子不完整要报错");
    }

    #[test]
    fn array_count_accepts_expression() {
        let mut n = field("int", "n");
        n.min = 10;
        n.max = 10;
        let mut a = field("ints", "a");
        a.count_from = "n/2".to_string();
        let fields = vec![n, a];

        let out = generate(&options(&fields, "", 5)).unwrap();
        let count = out.lines().nth(1).unwrap().split_whitespace().count();
        assert_eq!(count, 5, "n=10 时数组长度应是 5：\n{out}");
    }

    #[test]
    fn bad_enumerated_value_is_rejected() {
        let mut n = field("int", "n");
        n.min = 6;
        n.max = 6;
        let mut t = field("tree", "t");
        t.count_from = "n".to_string();
        let fields = vec![n, t];

        let err = generate(&options(&fields, "t.shape=chean", 1)).unwrap_err();
        assert!(err.contains("random"), "要列出可选值：{err}");
    }
}

#[cfg(test)]
mod override_tests {
    use super::*;

    fn field(kind: &str, name: &str) -> FormField {
        FormField {
            kind: kind.to_string(),
            name: name.to_string(),
            count_from: String::new(),
            min: 1,
            max: 10,
            layout: "line".to_string(),
            shape: "random".to_string(),
            base: 1,
            int_bound: String::new(),
            charset: "lower".to_string(),
        }
    }

    /// 整数是「上界写式子」时，规则里写整段范围要把它切成自定义范围
    #[test]
    fn range_rule_switches_ref_field_to_custom() {
        let mut k = field("int", "k");
        k.int_bound = "ref".to_string();
        k.count_from = "n/2".to_string();
        let fields = vec![k];

        let parsed = parse_overrides(&fields, "k=1..10").unwrap();
        assert!(
            parsed.iter().any(|o| o.value == OverrideValue::SwitchCustom),
            "应该产生一条「切成自定义」的覆盖"
        );

        let applied = apply_overrides(&fields, "k=1..10").unwrap();
        assert_eq!(applied[0].int_bound, "custom", "范围规则后应改走自定义");
        assert_eq!((applied[0].min, applied[0].max), (1, 10));
    }

    /// 只改下界时保留式子
    #[test]
    fn lo_rule_keeps_ref_upper_bound() {
        let mut k = field("int", "k");
        k.int_bound = "ref".to_string();
        k.count_from = "n/2".to_string();
        let fields = vec![k];

        let applied = apply_overrides(&fields, "k.lo=3").unwrap();
        assert_eq!(applied[0].int_bound, "ref", "只改下界，上界还是式子");
        assert_eq!(applied[0].min, 3);
    }

    /// 只改上界时切成自定义
    #[test]
    fn hi_rule_switches_to_custom() {
        let mut k = field("int", "k");
        k.int_bound = "ref".to_string();
        k.count_from = "n/2".to_string();
        let fields = vec![k];

        let applied = apply_overrides(&fields, "k.hi=7").unwrap();
        assert_eq!(applied[0].int_bound, "custom");
        assert_eq!(applied[0].max, 7);
    }

    #[test]
    fn parse_produces_structured_values() {
        let fields = vec![field("int", "n"), field("tree", "t")];
        let parsed = parse_overrides(&fields, "n=1..5 t.shape=chain t.base=0").unwrap();
        assert_eq!(parsed.len(), 3);
        assert_eq!(parsed[0].value, OverrideValue::Range(1, 5));
        assert_eq!(parsed[1].value, OverrideValue::Shape("chain".to_string()));
        assert_eq!(parsed[2].value, OverrideValue::Base(0));
    }
}

#[cfg(test)]
mod cnt_scope_tests {
    use super::*;

    fn field(kind: &str, name: &str) -> FormField {
        FormField {
            kind: kind.to_string(),
            name: name.to_string(),
            count_from: String::new(),
            min: 1,
            max: 10,
            layout: "line".to_string(),
            shape: "random".to_string(),
            base: 1,
            int_bound: String::new(),
            charset: "lower".to_string(),
        }
    }

    /// 整数没有 .cnt，写了要明确拒绝（不然会偷偷改掉它的上界表达式）
    #[test]
    fn int_field_rejects_cnt_override() {
        let fields = vec![field("int", "n")];
        let err = parse_overrides(&fields, "n.cnt=5").unwrap_err();
        assert!(err.contains("cnt"), "错误要提到 cnt：{err}");
    }

    #[test]
    fn array_field_accepts_cnt_override() {
        let fields = vec![field("int", "n"), field("ints", "a")];
        let parsed = parse_overrides(&fields, "a.cnt=n/2").unwrap();
        assert!(parsed
            .iter()
            .any(|o| o.value == OverrideValue::Count("n/2".to_string())));
    }
}
