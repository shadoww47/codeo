//! Usage tracking (estimated tokens, requests, time) with per-day / per-month / per-chat totals.
//! Stored in `usage.json` in the app's private folder.

use crate::config;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub struct Day {
    pub tok_in: u64,
    pub tok_out: u64,
    pub reqs: u32,
    pub secs: u64,
}

impl Day {
    pub fn tokens(&self) -> u64 {
        self.tok_in + self.tok_out
    }
}

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub struct Usage {
    pub days: BTreeMap<String, Day>,
    /// estimated tokens per chat id
    pub chats: BTreeMap<String, u64>,
}

/// (year, month, day) for a unix time in seconds (UTC, civil-from-days algorithm).
pub fn civil(unix: i64) -> (i64, i64, i64) {
    let z = unix.div_euclid(86400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// "2026-11-30" for `unix` shifted by the phone's UTC offset.
pub fn day_key(unix: i64, tz_secs: i64) -> String {
    let (y, m, d) = civil(unix + tz_secs);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Current local day key.
pub fn today() -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    day_key(now, tz_offset())
}

#[cfg(all(target_os = "android", feature = "app"))]
fn tz_offset() -> i64 {
    crate::android_perm::tz_offset_secs()
}
#[cfg(not(all(target_os = "android", feature = "app")))]
fn tz_offset() -> i64 {
    0
}

fn path() -> std::path::PathBuf {
    config::data_dir().join("usage.json")
}

impl Usage {
    pub fn load() -> Usage {
        std::fs::read_to_string(path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }

    pub fn save(&self) {
        if let Ok(s) = serde_json::to_string(self) {
            let _ = std::fs::write(path(), s);
        }
    }

    pub fn add(&mut self, day: &str, chat: &str, tok_in: u64, tok_out: u64, reqs: u32, secs: u64) {
        let d = self.days.entry(day.to_string()).or_default();
        d.tok_in += tok_in;
        d.tok_out += tok_out;
        d.reqs += reqs;
        d.secs += secs;
        if !chat.is_empty() {
            *self.chats.entry(chat.to_string()).or_default() += tok_in + tok_out;
        }
        while self.days.len() > 400 {
            let first = self.days.keys().next().cloned().unwrap_or_default();
            self.days.remove(&first);
        }
    }

    pub fn day(&self, key: &str) -> Day {
        self.days.get(key).cloned().unwrap_or_default()
    }

    /// Sum for every day starting with `prefix` ("2026-11" = month, "" = all time).
    pub fn sum(&self, prefix: &str) -> Day {
        let mut t = Day::default();
        for (k, d) in &self.days {
            if k.starts_with(prefix) {
                t.tok_in += d.tok_in;
                t.tok_out += d.tok_out;
                t.reqs += d.reqs;
                t.secs += d.secs;
            }
        }
        t
    }

    pub fn chat_tokens(&self, id: &str) -> u64 {
        self.chats.get(id).copied().unwrap_or(0)
    }
}

/// "12.4k", "1.2M" style.
pub fn human(n: u64) -> String {
    match n {
        0..=999 => n.to_string(),
        1_000..=999_999 => format!("{:.1}k", n as f64 / 1000.0),
        _ => format!("{:.2}M", n as f64 / 1_000_000.0),
    }
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn dates() {
        assert_eq!(day_key(0, 0), "1970-01-01");
        assert_eq!(day_key(1_700_000_000, 0), "2023-11-14");
        assert_eq!(day_key(1_700_000_000, 19_800), "2023-11-15"); // IST rolls past midnight
        assert_eq!(day_key(1_709_164_800, 0), "2024-02-29"); // leap day
    }
    #[test]
    fn totals() {
        let mut u = Usage::default();
        u.add("2026-11-29", "c1", 100, 50, 1, 3);
        u.add("2026-11-30", "c1", 10, 5, 1, 1);
        u.add("2026-12-01", "c2", 1, 1, 1, 1);
        assert_eq!(u.sum("2026-11").tokens(), 165);
        assert_eq!(u.sum("").reqs, 3);
        assert_eq!(u.chat_tokens("c1"), 165);
        assert_eq!(human(12_400), "12.4k");
        assert_eq!(human(2_500_000), "2.50M");
    }
}
