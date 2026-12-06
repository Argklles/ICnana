//! 用户自己的本地数据：头像 + 个人页配置。
//!
//! 都放在工作区旁边的 `user/` 目录里（`ic_fs::user_dir()`）：
//!   avatar.png    头像（前端裁好 256×256 的 PNG，直接存字节）
//!   profile.json  昵称、各站 handle、知识点回访列表
//!
//! 为什么不放 localStorage：头像是二进制文件，放浏览器存储要转 base64，
//! 越攒越大；而且用户换台机器拷走目录时希望个人信息一起跟着走。

use std::fs;

use serde::{Deserialize, Serialize};

use crate::utils::ic_fs;

/// 一条知识点：名字 + 标签 + 上次练的时间（Unix 毫秒，0 = 从未）
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct TopicEntry {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub last_practiced_at: u64,
}

/// 个人页配置
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct UserProfile {
    #[serde(default)]
    pub nickname: String,
    #[serde(default)]
    pub cf_handle: String,
    #[serde(default)]
    pub atcoder_id: String,
    #[serde(default)]
    pub topics: Vec<TopicEntry>,
    /// 上次拉到的两站数据（离线也能显示，带拉取时间）
    #[serde(default)]
    pub snapshot: Option<ProfileSnapshot>,
}

/// 头像上限：256×256 的 PNG 极小，留 2MB 足够，防止选了张巨图直接写盘
const MAX_AVATAR_BYTES: usize = 2 * 1024 * 1024;

/// 读个人配置（命令和内部逻辑共用）
pub(crate) fn read_profile() -> UserProfile {
    fs::read_to_string(ic_fs::user_profile_json())
        .ok()
        .and_then(|text| serde_json::from_str::<UserProfile>(&text).ok())
        .unwrap_or_default()
}

/// 写个人配置
pub(crate) fn write_profile(profile: &UserProfile) -> Result<(), String> {
    let dir = ic_fs::user_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("创建用户目录失败: {e}"))?;
    let text = serde_json::to_string_pretty(profile).map_err(|e| e.to_string())?;
    fs::write(ic_fs::user_profile_json(), text).map_err(|e| format!("保存个人信息失败: {e}"))
}

/// 记录本题用到的算法：新算法补进知识点，已有的刷新成「今天练过」
pub(crate) fn touch_topics(tags: &[String]) -> Result<(), String> {
    if tags.is_empty() {
        return Ok(());
    }
    let mut profile = read_profile();
    let now = now_ms();
    let mut changed = false;

    for tag in tags {
        let tag = tag.trim();
        if tag.is_empty() {
            continue;
        }
        match profile.topics.iter_mut().find(|topic| topic.name == tag) {
            Some(topic) => {
                if topic.last_practiced_at != now {
                    topic.last_practiced_at = now;
                    changed = true;
                }
            }
            None => {
                profile.topics.push(TopicEntry {
                    id: format!("{now}-{}", profile.topics.len()),
                    name: tag.to_string(),
                    tags: Vec::new(),
                    last_practiced_at: now,
                });
                changed = true;
            }
        }
    }

    if changed {
        write_profile(&profile)?;
    }
    Ok(())
}

#[tauri::command]
pub fn load_user_profile() -> UserProfile {
    read_profile()
}

#[tauri::command]
pub fn save_user_profile(profile: UserProfile) -> Result<(), String> {
    write_profile(&profile)
}

/// 读头像：返回 base64（前端拼成 data URL 显示）
#[tauri::command]
pub fn load_avatar() -> Option<String> {
    let path = ic_fs::user_avatar();
    let bytes = fs::read(path).ok()?;
    if bytes.is_empty() {
        return None;
    }
    Some(base64_encode(&bytes))
}

/// 存头像：前端传 PNG 字节（已裁成正方形）
#[tauri::command]
pub fn save_avatar(bytes: Vec<u8>) -> Result<(), String> {
    if bytes.is_empty() {
        return Err("头像数据为空".to_string());
    }
    if bytes.len() > MAX_AVATAR_BYTES {
        return Err(format!(
            "头像太大（{} KB），上限 {} KB",
            bytes.len() / 1024,
            MAX_AVATAR_BYTES / 1024
        ));
    }
    // PNG 魔数：89 50 4E 47
    if bytes.len() < 8 || &bytes[..4] != b"\x89PNG" {
        return Err("头像必须是 PNG 数据".to_string());
    }

    let dir = ic_fs::user_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("创建用户目录失败: {e}"))?;
    fs::write(ic_fs::user_avatar(), bytes).map_err(|e| format!("保存头像失败: {e}"))
}

#[tauri::command]
pub fn delete_avatar() -> Result<(), String> {
    let path = ic_fs::user_avatar();
    if path.exists() {
        fs::remove_file(path).map_err(|e| format!("删除头像失败: {e}"))?;
    }
    Ok(())
}

/// 极简 base64 编码：不想为此加依赖，头像字节量很小
fn base64_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((bytes.len() + 2) / 3 * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let triple = (b0 << 16) | (b1 << 8) | b2;

        out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((triple >> 6) & 0x3F) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(triple & 0x3F) as usize] as char
        } else {
            '='
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_known_values() {
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
        assert_eq!(base64_encode(b"foob"), "Zm9vYg==");
        assert_eq!(base64_encode(b"fooba"), "Zm9vYmE=");
        assert_eq!(base64_encode(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn avatar_must_be_png_and_not_huge() {
        assert!(save_avatar(b"not a png".to_vec()).is_err());
        assert!(save_avatar(Vec::new()).is_err());

        let huge = vec![0u8; MAX_AVATAR_BYTES + 1];
        assert!(save_avatar(huge).is_err());
    }

    #[test]
    fn profile_survives_round_trip() {
        let profile = UserProfile {
            nickname: "小月".to_string(),
            cf_handle: "Argklles".to_string(),
            atcoder_id: "Argklles".to_string(),
            topics: vec![TopicEntry {
                id: "t1".to_string(),
                name: "线段树 lazy".to_string(),
                tags: vec!["数据结构".to_string()],
                last_practiced_at: 1_700_000_000_000,
            }],
            snapshot: None,
        };
        let text = serde_json::to_string(&profile).unwrap();
        let back: UserProfile = serde_json::from_str(&text).unwrap();
        assert_eq!(back.nickname, "小月");
        assert_eq!(back.topics.len(), 1);
        assert_eq!(back.topics[0].name, "线段树 lazy");
    }
}

// ───────────── 各 OJ 的数据拉取 ─────────────

/// 单个站点的统计
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct SiteStats {
    #[serde(default)]
    pub handle: String,
    #[serde(default)]
    pub rating: Option<i64>,
    #[serde(default)]
    pub max_rating: Option<i64>,
    #[serde(default)]
    pub solved: Option<u64>,
    /// 最近一次提交的时间（Unix 毫秒）
    #[serde(default)]
    pub last_practice_ms: Option<u64>,
    /// 这一站失败时的原因（其它站照常显示）
    #[serde(default)]
    pub error: Option<String>,
}

/// 一次拉取的结果
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct ProfileSnapshot {
    #[serde(default)]
    pub cf: Option<SiteStats>,
    #[serde(default)]
    pub atcoder: Option<SiteStats>,
    #[serde(default)]
    pub fetched_at_ms: u64,
}

const UA: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 Chrome/120 Safari/537.36";

fn http_client() -> Result<reqwest::blocking::Client, String> {
    reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .user_agent(UA)
        // 部分网络环境下 HTTP/2 会被中途重置（Windows 上表现为 os error 10054），
        // 统一走 HTTP/1.1 更稳
        .http1_only()
        .build()
        .map_err(|e| format!("创建 HTTP 客户端失败: {e}"))
}

/// 发一个 GET 并取回文本；失败重试一次（偶发的连接重置）
fn get_text(client: &reqwest::blocking::Client, url: &str) -> Result<String, String> {
    let mut last_error = String::new();
    for attempt in 0..2 {
        match client.get(url).send() {
            Ok(resp) if resp.status().is_success() => {
                return resp.text().map_err(|e| format!("读取响应失败: {e}"))
            }
            Ok(resp) => last_error = format!("返回 {}", resp.status()),
            Err(e) => last_error = format!("{e}"),
        }
        if attempt == 0 {
            std::thread::sleep(std::time::Duration::from_millis(400));
        }
    }
    Err(last_error)
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Codeforces：rating 走官方 API；已解决题数按最近 1 万条提交统计（API 没有直接字段）
fn fetch_codeforces(client: &reqwest::blocking::Client, handle: &str) -> SiteStats {
    let mut stats = SiteStats {
        handle: handle.to_string(),
        ..Default::default()
    };

    let info_url = format!("https://codeforces.com/api/user.info?handles={handle}");
    match get_text(client, &info_url) {
        Ok(text) => {
            let text = text;
            match serde_json::from_str::<serde_json::Value>(&text) {
                Ok(json) => {
                    if json["status"] != "OK" {
                        let comment = json["comment"].as_str().unwrap_or("接口返回失败");
                        stats.error = Some(comment.to_string());
                        return stats;
                    }
                    let user = &json["result"][0];
                    stats.rating = user["rating"].as_i64();
                    stats.max_rating = user["maxRating"].as_i64();
                }
                Err(e) => {
                    stats.error = Some(format!("解析用户信息失败: {e}"));
                    return stats;
                }
            }
        }
        Err(e) => {
            stats.error = Some(format!("访问失败: {e}"));
            return stats;
        }
    }

    // 提交记录：一次取最近 1 万条，用不同的 AC 题目数近似「已解决」
    let status_url = format!(
        "https://codeforces.com/api/user.status?handle={handle}&from=1&count=10000"
    );
    if let Ok(text) = get_text(client, &status_url) {
        {
            if let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) {
                if let Some(items) = json["result"].as_array() {
                    let mut solved = std::collections::HashSet::new();
                    let mut latest: Option<u64> = None;
                    for item in items {
                        let verdict = item["verdict"].as_str().unwrap_or("");
                        if verdict == "OK" {
                            let contest = item["problem"]["contestId"].as_i64().unwrap_or(0);
                            let index = item["problem"]["index"].as_str().unwrap_or("");
                            solved.insert(format!("{contest}{index}"));
                        }
                        if let Some(seconds) = item["creationTimeSeconds"].as_u64() {
                            let ms = seconds.saturating_mul(1000);
                            latest = Some(latest.map_or(ms, |current: u64| current.max(ms)));
                        }
                    }
                    stats.solved = Some(solved.len() as u64);
                    stats.last_practice_ms = latest;
                }
            }
        }
    }

    stats
}

/// AtCoder：rating 从用户页 HTML 取；已解决题数与最近提交走 kenkoooo 的公开 API
fn fetch_atcoder(client: &reqwest::blocking::Client, user: &str) -> SiteStats {
    let mut stats = SiteStats {
        handle: user.to_string(),
        ..Default::default()
    };

    let page_url = format!("https://atcoder.jp/users/{user}");
    match get_text(client, &page_url) {
        Ok(html) => {
            let (rating, highest) = parse_atcoder_rating(&html);
            if rating.is_none() && highest.is_none() {
                stats.error = Some("页面里没有找到 rating（ID 可能不对）".to_string());
                return stats;
            }
            stats.rating = rating;
            stats.max_rating = highest;
        }
        Err(e) => {
            stats.error = Some(format!("访问失败: {e}"));
            return stats;
        }
    }

    // AC 题数
    let ac_url = format!("https://kenkoooo.com/atcoder/atcoder-api/v3/user/ac_rank?user={user}");
    if let Ok(resp) = client.get(&ac_url).send() {
        if resp.status().is_success() {
            if let Ok(json) = resp.json::<serde_json::Value>() {
                stats.solved = json["count"].as_u64();
            }
        }
    }

    // 最近一次提交：只查最近 120 天，够判断「多久没练」
    let since = now_ms().saturating_sub(120 * 24 * 3600 * 1000) / 1000;
    let sub_url = format!(
        "https://kenkoooo.com/atcoder/atcoder-api/v3/user/submissions?user={user}&from_second={since}"
    );
    if let Ok(resp) = client.get(&sub_url).send() {
        if resp.status().is_success() {
            if let Ok(items) = resp.json::<Vec<serde_json::Value>>() {
                let latest = items
                    .iter()
                    .filter_map(|item| item["epoch_second"].as_u64())
                    .max();
                stats.last_practice_ms = latest.map(|seconds| seconds * 1000);
            }
        }
    }

    stats
}

/// 取出元素里**第一个**整数（按文本顺序，不跨节点拼接）
fn first_number_in(element: scraper::ElementRef<'_>) -> Option<i64> {
    for text in element.text() {
        let digits: String = text
            .chars()
            .skip_while(|c| !c.is_ascii_digit())
            .take_while(|c| c.is_ascii_digit())
            .collect();
        if !digits.is_empty() {
            if let Ok(value) = digits.parse::<i64>() {
                return Some(value);
            }
        }
    }
    None
}

/// 从 AtCoder 用户页里取 `Rating` 和 `Highest Rating` 两格
fn parse_atcoder_rating(html: &str) -> (Option<i64>, Option<i64>) {
    use scraper::{Html, Selector};

    let document = Html::parse_document(html);
    let Ok(header_sel) = Selector::parse("th") else {
        return (None, None);
    };

    let mut rating = None;
    let mut highest = None;
    for header in document.select(&header_sel) {
        let label = header.text().collect::<String>();
        let label = label.trim();
        if label != "Rating" && label != "Highest Rating" {
            continue;
        }
        // 值在同一个 <tr> 的下一格
        let Some(row) = header.parent().and_then(scraper::ElementRef::wrap) else {
            continue;
        };
        let Ok(td_sel) = Selector::parse("td") else {
            continue;
        };
        let Some(cell) = row.select(&td_sel).next() else {
            continue;
        };
        // 只取第一个数字：最高分那格后面还跟着历史数字，全拼起来会变成 6787122
        let Some(value) = first_number_in(cell) else {
            continue;
        };
        {
            if label == "Rating" {
                rating = Some(value);
            } else {
                highest = Some(value);
            }
        }
    }
    (rating, highest)
}

/// 拉取两站数据（只读、不需要登录）
#[tauri::command]
pub async fn fetch_user_stats(cf_handle: String, atcoder_id: String) -> Result<ProfileSnapshot, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let client = http_client()?;
        let mut snapshot = ProfileSnapshot {
            fetched_at_ms: now_ms(),
            ..Default::default()
        };

        if !cf_handle.trim().is_empty() {
            snapshot.cf = Some(fetch_codeforces(&client, cf_handle.trim()));
        }
        if !atcoder_id.trim().is_empty() {
            snapshot.atcoder = Some(fetch_atcoder(&client, atcoder_id.trim()));
        }
        if snapshot.cf.is_none() && snapshot.atcoder.is_none() {
            return Err("还没有填 handle".to_string());
        }
        Ok(snapshot)
    })
    .await
    .map_err(|e| format!("拉取线程异常: {e}"))?
}

#[cfg(test)]
mod parse_tests {
    use super::*;

    #[test]
    fn atcoder_rating_is_parsed_from_table() {
        let html = r#"
        <table class="dl-table">
          <tr><th class="no-break">Rank</th><td>73</td></tr>
          <tr><th class="no-break">Rating</th><td><span class='user-red'>3672</span></td></tr>
          <tr><th class="no-break">Highest Rating</th><td><span class='user-red'>4229</span></td></tr>
        </table>"#;
        let (rating, highest) = parse_atcoder_rating(html);
        assert_eq!(rating, Some(3672));
        assert_eq!(highest, Some(4229));
    }

    /// 最高分那格后面还跟着别的数字，不能拼在一起
    #[test]
    fn highest_rating_takes_first_number_only() {
        let html = r#"
        <table>
          <tr><th>Highest Rating</th><td><span class='user-red'>678</span><span class="gray">7122</span></td></tr>
        </table>"#;
        let (_, highest) = parse_atcoder_rating(html);
        assert_eq!(highest, Some(678));
    }

    #[test]
    fn missing_rating_yields_none() {
        let (rating, highest) = parse_atcoder_rating("<html><body>nope</body></html>");
        assert_eq!(rating, None);
        assert_eq!(highest, None);
    }
}
