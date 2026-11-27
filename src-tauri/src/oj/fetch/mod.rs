//! 抓取层：只负责把题目的原始页面拿下来（存成 question.raw.html），不做解析。
//!
//! 分两种：
//!   - 专用抓取器（AtCoder 直接 HTTP、Codeforces 走隐藏 webview 过反爬）
//!   - 通用抓取器（任意 OJ，整页抓下来交给解析层）

pub mod atcoder;
pub mod codeforces;
pub mod generic;
pub mod http;
pub mod luogu;
