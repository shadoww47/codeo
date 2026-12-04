//! Saved chats (one JSON file per chat in <data>/chats) and per-chat agent sessions.

use crate::config;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct SavedLine {
    pub k: u8,
    pub t: String,
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Chat {
    pub id: String,
    pub title: String,
    pub updated: u64,
    pub lines: Vec<SavedLine>,
}

#[derive(Clone)]
pub struct Meta {
    pub id: String,
    pub title: String,
    pub updated: u64,
}

pub fn dir() -> PathBuf {
    let p = config::data_dir().join("chats");
    let _ = std::fs::create_dir_all(&p);
    p
}

pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub fn new_id() -> String {
    format!("{:x}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0))
}

/// Agent conversation memory for one chat.
pub fn session_path(id: &str) -> PathBuf {
    config::sandbox_dir().join(format!("session_{id}.json"))
}

pub fn save(c: &Chat) {
    if let Ok(s) = serde_json::to_string(c) {
        let _ = crate::util::write_atomic(&dir().join(format!("{}.json", c.id)), s);
    }
}

pub fn load(id: &str) -> Option<Chat> {
    serde_json::from_str(&std::fs::read_to_string(dir().join(format!("{id}.json"))).ok()?).ok()
}

pub fn delete(id: &str) {
    let _ = std::fs::remove_file(dir().join(format!("{id}.json")));
    let _ = std::fs::remove_file(session_path(id));
}

pub fn delete_all() {
    if let Ok(rd) = std::fs::read_dir(dir()) {
        for e in rd.flatten() {
            let _ = std::fs::remove_file(e.path());
        }
    }
    if let Ok(rd) = std::fs::read_dir(config::sandbox_dir()) {
        for e in rd.flatten() {
            if e.file_name().to_string_lossy().starts_with("session_") {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
}

pub fn list() -> Vec<Meta> {
    let mut v: Vec<Meta> = std::fs::read_dir(dir())
        .map(|rd| rd.flatten().filter_map(|e| serde_json::from_str::<Chat>(&std::fs::read_to_string(e.path()).ok()?).ok()).map(|c| Meta { id: c.id, title: c.title, updated: c.updated }).collect())
        .unwrap_or_default();
    v.sort_by(|a, b| b.updated.cmp(&a.updated));
    v
}

/// "3 min ago" style label.
pub fn ago(ts: u64) -> String {
    let d = now().saturating_sub(ts);
    match d {
        0..=59 => "just now".into(),
        60..=3599 => format!("{} min ago", d / 60),
        3600..=86399 => format!("{} h ago", d / 3600),
        _ => format!("{} d ago", d / 86400),
    }
}

/// Hour of day (0-23) in the phone's time zone; other builds report 12 (neutral greeting) because no time-zone source is bundled.
#[cfg(all(target_os = "android", feature = "app"))]
pub fn local_hour() -> u32 {
    let secs = now() as i64 + crate::android_perm::tz_offset_secs();
    (secs.rem_euclid(86_400) / 3600) as u32
}

#[cfg(not(all(target_os = "android", feature = "app")))]
pub fn local_hour() -> u32 {
    12
}
