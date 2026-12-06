use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct TestCase {
    pub input: String,
    pub output: String,
    pub actual: String,
    pub status: String,
    /// 这一轮运行耗时（毫秒），没跑过就是 None
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time_ms: Option<u64>,
    /// 这一轮运行的峰值内存（KB），目前只有 Windows 能拿到
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory_kb: Option<u64>,
}
//打包数据（输入输出，测评状态，代码输出）用的结构体；
//注意字段要和前端对齐，所以统一走 camelCase（time_ms → timeMs）

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn testcase_uses_camel_case_and_skips_empty_metrics() {
        let tc = TestCase {
            input: "1".into(),
            output: "2".into(),
            actual: "2".into(),
            status: "ac".into(),
            time_ms: Some(12),
            memory_kb: None,
        };
        let json = serde_json::to_string(&tc).unwrap();

        assert!(json.contains("\"timeMs\":12"), "前端读不到，实际: {json}");
        assert!(!json.contains("time_ms"), "不该出现下划线写法: {json}");
        assert!(!json.contains("memory_kb"), "None 的字段不该序列化: {json}");
    }
}


/*
    Competitive Companion 数据结构(用于从插件拉取样例)
*/
#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct CCTestCase {
    pub input: String,
    pub output: String,
}

// CC 完整数据包结构
#[derive(Debug, Deserialize, Serialize, Clone)]
#[serde(rename_all = "camelCase")] // 关键！告诉 Serde 自动处理驼峰命名
pub struct CCPayload {
    pub name: String,           // 题目名称，例如 "A. Theatre Square"
    pub group: String,          // 分组/来源，例如 "Codeforces - Codeforces Beta Round 1"
    pub url: String,            // 题目原始链接
    pub memory_limit: i32,      // 内存限制 (单位通常是 MB)
    pub time_limit: i32,        // 时间限制 (单位是 ms)
    pub interactive: bool,      // 是否是交互题
    pub tests: Vec<CCTestCase>,     // 这就是你要落盘的物理样例！
    pub test_type: String,      // 通常是 "single" 或 "multiNumber"
}

/// 提取后用于存储在 question.json 的纯净元数据
#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct QuestionMeta {
    pub name: String,
    pub group: String,
    pub url: String,
    pub time_limit: u64,
    pub memory_limit: u64,
    /// normal / interactive / communication，老存档缺省按普通题处理
    #[serde(default = "default_problem_type")]
    pub problem_type: String,
}

pub fn default_problem_type() -> String {
    "normal".to_string()
}

/// 侧边栏用的文件条目：携带来源 OJ 与收藏状态
#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceFile {
    /// 文件夹名，也就是切换 / 删除时用的唯一标识
    pub stem: String,
    /// 手动打的算法标签
    #[serde(default)]
    pub tags: Vec<String>,
    /// 展示名（题目名，没有元数据时回退成 stem）
    pub name: String,
    pub url: String,
    /// luogu / codeforces / atcoder / other
    pub oj: String,
    pub favorite: bool,
}

/// 根据题目链接判断来源 OJ。
/// 老存档没有 oj 字段，列表时用它现场推断，保证升级后也能自动归类。
pub fn detect_oj(url: &str) -> String {
    let u = url.to_lowercase();
    let oj = if u.contains("luogu.com.cn") {
        "luogu"
    } else if u.contains("codeforces.com") {
        "codeforces"
    } else if u.contains("atcoder.jp") {
        "atcoder"
    } else if u.contains("nowcoder.com") {
        "nowcoder"
    } else {
        "other"
    };
    oj.to_string()
}
/// 时间限制的合理区间（毫秒）：100ms ~ 1 分钟。
/// 竞赛题极少超过 1 分钟；超过的基本是单位搞错（微秒）或字段被塞了别的东西，
/// 那种情况宁可回落默认值，也不要让判题等上几小时。
pub const MIN_TIME_LIMIT: u64 = 100;
pub const MAX_TIME_LIMIT: u64 = 60_000;
/// 内存限制的合理区间（MB）：16MB ~ 64GB
pub const MIN_MEMORY_LIMIT: u64 = 16;
pub const MAX_MEMORY_LIMIT: u64 = 65_536;

/// 清洗 CC 传来的时间限制。
///
/// 有些 OJ 的 CC 适配器会把奇怪的东西塞进 timeLimit（牛客实测给的是题目 ID×1000，
/// 换算下来 91 小时），直接拿来当超时会让判题永远不结束。
pub fn sanitize_time_limit(raw: u64) -> u64 {
    const DEFAULT: u64 = 2000;
    if raw == 0 {
        return DEFAULT;
    }
    // 看起来像「微秒」的话降一级试试（毫秒 = 微秒 / 1000）；
    // 再离谱就认栽——不能靠不断除以 1000 去"凑"一个合理值
    for candidate in [raw, raw / 1_000] {
        if (MIN_TIME_LIMIT..=MAX_TIME_LIMIT).contains(&candidate) {
            return candidate;
        }
    }
    DEFAULT
}

/// 清洗内存限制；同样兜住「单位搞错」和「明显是别的字段」的情况
pub fn sanitize_memory_limit(raw: u64) -> u64 {
    const DEFAULT: u64 = 256;
    if raw == 0 {
        return DEFAULT;
    }
    for candidate in [raw, raw / 1024] {
        if (MIN_MEMORY_LIMIT..=MAX_MEMORY_LIMIT).contains(&candidate) {
            return candidate;
        }
    }
    DEFAULT
}

#[cfg(test)]
mod limit_tests {
    use super::*;

    #[test]
    fn absurd_time_limit_falls_back_to_default() {
        // 牛客那种「pid × 1000」
        assert_eq!(sanitize_time_limit(328_374_000), 2000);
        assert_eq!(sanitize_time_limit(0), 2000);
    }

    #[test]
    fn normal_time_limits_pass_through() {
        assert_eq!(sanitize_time_limit(1000), 1000);
        assert_eq!(sanitize_time_limit(3000), 3000);
    }

    #[test]
    fn microsecond_time_limit_is_rescaled() {
        // 2_000_000 微秒 = 2 秒
        assert_eq!(sanitize_time_limit(2_000_000), 2000);
    }

    #[test]
    fn memory_limits_are_clamped() {
        assert_eq!(sanitize_memory_limit(256), 256);
        assert_eq!(sanitize_memory_limit(262_144), 256); // KB → MB
        assert_eq!(sanitize_memory_limit(4), 256);       // 明显不对，回落默认
        assert_eq!(sanitize_memory_limit(0), 256);
    }
}
