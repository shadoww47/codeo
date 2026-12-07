//! Shared helpers: hashes, directory listing for the file drawer.

use md5::Md5;
use sha2::{Digest, Sha256};
use std::path::Path;

pub fn hashes(d: &[u8]) -> String {
    format!("MD5    {}\nSHA256 {}", hex::encode(Md5::digest(d)), hex::encode(Sha256::digest(d)))
}

#[derive(Clone)]
pub struct Entry {
    pub name: String,
    pub path: std::path::PathBuf,
    pub is_dir: bool,
    pub badge: &'static str,
}

pub fn badge_for(p: &Path, is_dir: bool) -> &'static str {
    if is_dir {
        return "DIR";
    }
    match p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase().as_str() {
        "apk" | "xapk" | "apks" => "APK",
        "lua" | "luac" | "lub" => "LUA",
        "dex" => "DEX",
        "so" => "SO",
        "zip" | "jar" => "ZIP",
        "json" => "JSON",
        "py" | "rs" | "sh" | "smali" | "js" | "toml" | "md" | "txt" => "CODE",
        _ => "FILE",
    }
}

pub fn list_dir(dir: &Path) -> Result<Vec<Entry>, String> {
    let rd = std::fs::read_dir(dir).map_err(|e| format!("cannot read {}: {e}", dir.display()))?;
    let mut v: Vec<Entry> = rd
        .flatten()
        .map(|e| {
            let path = e.path();
            let is_dir = path.is_dir();
            Entry { name: e.file_name().to_string_lossy().into_owned(), badge: badge_for(&path, is_dir), path, is_dir }
        })
        .collect();
    v.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    Ok(v)
}

