//! 通讯题自测：让两份选手程序互相通信。
//!
//! 交互题是「选手 ↔ 交互器」，通讯题是「选手 A ↔ 选手 B」——裁判（也就是本应用）
//! 只负责把 A 的 stdout 转进 B 的 stdin，反之亦然，然后看两边怎么结局。
//!
//! 输掉的口子：
//!   - 只写不读：`send` 等 `receive`，两边永远互等 → 必须有停滞判定，否则只剩 TLE
//!   - 输出爆炸：一方疯狂打印会把另一方的缓冲区灌满 → 按字节数掐
//!
//! 复用了 `interactive.rs` 里的 append / write_to_solution / pump_stdout / drain，
//! 那几条就是「把 stdout 搬进 stdin 并记流水」，拓扑跟这里一模一样。

use std::path::Path;
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use super::interactive::{drain, pump_stdout, write_to_solution};

/// 两边合计最多允许输出这么多字节（单方向的显示仍受 MAX_TRANSCRIPT 限制）
const MAX_TOTAL_BYTES: u64 = 4 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct CommOutcome {
    /// ac / wa / re / tle / deadlock / ole
    pub status: String,
    pub message: String,
    pub transcript: String,
    /// 实际跑了多久
    pub elapsed_ms: u64,
}

pub struct CommOptions {
    pub time_limit_ms: u64,
    /// 两边都活着但流水静默了这么久，判死锁
    pub stall_ms: u64,
}

impl Default for CommOptions {
    fn default() -> Self {
        Self { time_limit_ms: 2000, stall_ms: 5000 }
    }
}

fn spawn(bin: &Path) -> Result<std::process::Child, String> {
    let mut cmd = crate::compiler::hidden_cmd::create_hidden_command_path(bin);
    cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    cmd.spawn()
        .map_err(|e| format!("启动 {} 失败: {e}", bin.display()))
}

/// 跑一次通讯题。`input_a` / `input_b` 分别喂给两个程序的私有输入。
pub fn run_communication(
    bin_a: &Path,
    bin_b: &Path,
    input_a: &str,
    input_b: &str,
    options: CommOptions,
) -> Result<CommOutcome, String> {
    let started = Instant::now();

    let mut a = spawn(bin_a)?;
    let mut b = spawn(bin_b)?;

    let a_in = Arc::new(Mutex::new(a.stdin.take().ok_or("A 没有 stdin")?));
    let b_in = Arc::new(Mutex::new(b.stdin.take().ok_or("B 没有 stdin")?));
    let a_out = a.stdout.take().ok_or("A 没有 stdout")?;
    let b_out = b.stdout.take().ok_or("B 没有 stdout")?;
    let a_err = a.stderr.take().ok_or("A 没有 stderr")?;
    let b_err = b.stderr.take().ok_or("B 没有 stderr")?;

    let transcript = Arc::new(Mutex::new(String::new()));

    // 私有输入：写进去但**不要把 stdin drop 掉**，否则对方一连上就收到 EOF
    if !input_a.is_empty() {
        write_to_solution(&a_in, format!("{input_a}\n").as_bytes());
    }
    if !input_b.is_empty() {
        write_to_solution(&b_in, format!("{input_b}\n").as_bytes());
    }

    // 两条水管 + 两个 stderr 收集
    let a2b = pump_stdout(a_out, b_in.clone(), transcript.clone(), "[A→B] ");
    let b2a = pump_stdout(b_out, a_in.clone(), transcript.clone(), "[B→A] ");

    // 抽水线程接手后，主线程立刻放掉自己那两份 writer。
    // 否则一边退出、抽水线程结束时，另一边的 stdin 还因为主线程活着而不能关闭，
    // 对面的 cin >> x 会一直等分隔符/EOF，活活耗到超时。
    drop(a_in);
    drop(b_in);
    let a_err_buf = Arc::new(Mutex::new(String::new()));
    let b_err_buf = Arc::new(Mutex::new(String::new()));
    let a_err_thread = drain(a_err, a_err_buf.clone(), "[A stderr] ");
    let b_err_thread = drain(b_err, b_err_buf.clone(), "[B stderr] ");

    let deadline = started + Duration::from_millis(options.time_limit_ms.max(100));
    let stall = Duration::from_millis(options.stall_ms.max(500));

    let mut a_status = None;
    let mut b_status = None;
    let mut timed_out = false;
    let mut stalled = false;
    let mut last_len = 0usize;
    let mut last_change = Instant::now();

    while a_status.is_none() || b_status.is_none() {
        if Instant::now() > deadline {
            timed_out = true;
            let _ = a.kill();
            let _ = b.kill();
            break;
        }

        if a_status.is_none() {
            a_status = a.try_wait().ok().flatten();
        }
        if b_status.is_none() {
            b_status = b.try_wait().ok().flatten();
        }

        // 停滞检测：两边都还活着，但流水 N 毫秒没动过 → 大概率互等死锁
        let len = transcript.lock().map(|g| g.len()).unwrap_or(0);
        if len != last_len {
            last_len = len;
            last_change = Instant::now();
        } else if a_status.is_none() && b_status.is_none() && last_change.elapsed() > stall {
            stalled = true;
            let _ = a.kill();
            let _ = b.kill();
            break;
        }

        // 输出总量兜底
        if len as u64 > MAX_TOTAL_BYTES {
            let _ = a.kill();
            let _ = b.kill();
            break;
        }

        thread::sleep(Duration::from_millis(5));
    }

    let _ = a.wait();
    let _ = b.wait();

    // 先 kill 再 join：进程死了阻塞的 write 才会返回 EPIPE
    let _ = a2b.join();
    let _ = b2a.join();
    let _ = a_err_thread.join();
    let _ = b_err_thread.join();
    thread::sleep(Duration::from_millis(30));

    let elapsed_ms = started.elapsed().as_millis() as u64;
    let text = transcript.lock().map(|t| t.clone()).unwrap_or_default();
    let a_err_text = a_err_buf.lock().map(|t| t.clone()).unwrap_or_default();
    let b_err_text = b_err_buf.lock().map(|t| t.clone()).unwrap_or_default();

    let combined = format!(
        "{text}{a_err_text}{b_err_text}"
    );

    if timed_out {
        return Ok(CommOutcome {
            status: "tle".to_string(),
            message: format!("超过 {} ms 还没结束", options.time_limit_ms),
            transcript: combined,
            elapsed_ms,
        });
    }

    if stalled {
        return Ok(CommOutcome {
            status: "deadlock".to_string(),
            message: format!(
                "两边都还在运行，但 {} ms 没有任何数据往来——多半是互相在等对方（一方在读、另一方没写）",
                options.stall_ms
            ),
            transcript: combined,
            elapsed_ms,
        });
    }

    if text.len() as u64 > MAX_TOTAL_BYTES {
        return Ok(CommOutcome {
            status: "ole".to_string(),
            message: format!("输出超过 {} MB，已终止", MAX_TOTAL_BYTES / 1024 / 1024),
            transcript: combined,
            elapsed_ms,
        });
    }

    let a_ok = a_status.map(|s| s.success()).unwrap_or(false);
    let b_ok = b_status.map(|s| s.success()).unwrap_or(false);

    let (status, message) = if a_ok && b_ok {
        ("ok", "两边都正常结束")
    } else if !a_ok && !b_ok {
        ("re", "两个程序都异常退出")
    } else if !a_ok {
        ("re", "程序 A 异常退出")
    } else {
        ("re", "程序 B 异常退出")
    };

    Ok(CommOutcome {
        status: status.to_string(),
        message: message.to_string(),
        transcript: combined,
        elapsed_ms,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compiler::cpp_gcc::{compile_code_with, test_compile_lock};
    use crate::compiler::options::CompileOptions;

    fn build(name: &str, code: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("icnana-comm-{name}"));
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("main.cpp");
        let bin = dir.join("main.bin");
        std::fs::write(&src, code).unwrap();
        compile_code_with(&src, &bin, &CompileOptions::from_settings(None)).expect("编译失败");
        bin
    }

    /// A 发一句话，B 加后缀回传，A 收到后退出
    #[test]
    fn two_programs_talk_to_each_other() {
        let _guard = test_compile_lock();

        let a = build(
            "a-pingpong",
            r#"#include <iostream>
#include <string>
int main(){ std::string s; std::cin >> s; std::cout << "A:" << s << std::endl; std::string r; std::cin >> r; std::cout << "got:" << r << std::endl; return 0; }"#,
        );
        let b = build(
            "b-pingpong",
            r#"#include <iostream>
#include <string>
int main(){ std::string s; std::cin >> s; std::cout << s << ":B" << std::endl; return 0; }"#,
        );

        let out = run_communication(&a, &b, "hi", "", CommOptions { time_limit_ms: 5000, stall_ms: 3000 })
            .expect("不该报错");

        assert_eq!(out.status, "ok", "两边都正常退出应该判 ok，实际 {}：{}", out.status, out.message);
        assert!(out.transcript.contains("[A→B] A:hi"), "流水里要有 A 发出的内容：{}", out.transcript);
        assert!(out.transcript.contains("[B→A] A:hi:B"), "流水里要有 B 回传的内容：{}", out.transcript);
    }

    /// 两边都只读不写 → 永远互等，必须判死锁而不是干等到超时
    #[test]
    fn silent_pair_is_reported_as_deadlock() {
        let _guard = test_compile_lock();

        // 只喂一个数，然后两个程序都卡在「读第二个数」上 → 谁也不会再输出
        let wait_both = r#"#include <iostream>
int main(){ int x; std::cin >> x; int y; std::cin >> y; std::cout << y; return 0; }"#;
        let a = build("a-silent", wait_both);
        let b = build("b-silent", wait_both);

        let started = std::time::Instant::now();
        let out = run_communication(&a, &b, "1", "1", CommOptions { time_limit_ms: 20000, stall_ms: 800 })
            .expect("不该报错");

        assert_eq!(out.status, "deadlock", "应该判死锁，实际 {}", out.status);
        assert!(
            started.elapsed() < std::time::Duration::from_secs(10),
            "死锁检测要在停滞窗口后很快返回，而不是等到 20s 超时"
        );
    }

    /// 一方秒退，另一方还在等 → 判 re
    #[test]
    fn one_side_crashing_is_reported_as_re() {
        let _guard = test_compile_lock();

        let a = build(
            "a-crash",
            r#"#include <iostream>
int main(){ std::cout << "bye" << std::endl; return 3; }"#,
        );
        let b = build(
            "b-wait",
            r#"#include <iostream>
int main(){ int x; std::cin >> x; return 0; }"#,
        );

        let out = run_communication(&a, &b, "", "", CommOptions { time_limit_ms: 3000, stall_ms: 800 })
            .expect("不该报错");

        assert_eq!(out.status, "re", "A 非零退出应该判 re，实际 {}", out.status);
    }
}

#[cfg(test)]
mod eof_tests {
    use super::*;
    use crate::compiler::cpp_gcc::{compile_code_with, test_compile_lock};
    use crate::compiler::options::CompileOptions;

    fn build(name: &str, code: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("icnana-comm-{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("main.cpp");
        let bin = dir.join("main.bin");
        std::fs::write(&src, code).unwrap();
        compile_code_with(&src, &bin, &CompileOptions::from_settings(None)).expect("编译失败");
        bin
    }

    /// 一方退出后，另一方必须立刻读到 EOF 并正常结束——
    /// 否则 `cin >> x` 会一直等分隔符，最后被误判成 TLE（实测踩到过）
    #[test]
    fn peer_gets_eof_when_the_other_side_exits() {
        let _guard = test_compile_lock();

        // A：读一个数、算两倍、**不换行**直接输出然后退出
        let a = build(
            "eof-a",
            r#"#include <iostream>
int main(){ int x; std::cin >> x; std::cout << x * 2; return 0; }"#,
        );
        // B：等一个数（这个数只能是 A 发来的，没有换行结尾）
        let b = build(
            "eof-b",
            r#"#include <iostream>
int main(){ int y; std::cin >> y; std::cout << y * 3 << std::endl; return 0; }"#,
        );

        let started = std::time::Instant::now();
        let out = run_communication(&a, &b, "2", "", CommOptions { time_limit_ms: 8000, stall_ms: 5000 })
            .expect("不该报错");

        assert_ne!(out.status, "tle", "不该等到超时：{}", out.message);
        assert!(
            started.elapsed() < std::time::Duration::from_secs(6),
            "应该在 EOF 后立刻结束，实际等了 {:?}",
            started.elapsed()
        );
        assert!(out.transcript.contains("[A→B] 4"), "A 的输出没到 B：{}", out.transcript);
        assert!(out.transcript.contains("12"), "B 没算出结果：{}", out.transcript);
    }
}
