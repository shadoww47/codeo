//! Lua-lab helpers for the whole app: file listing, regex search, diff, hashes, APK Lua scan.

use crate::{deobf, lua_crypto, lua_inspector};
use md5::Md5;
use sha2::{Digest, Sha256};
use std::path::Path;

pub fn hashes(d: &[u8]) -> String {
    format!("MD5    {}\nSHA256 {}", hex::encode(Md5::digest(d)), hex::encode(Sha256::digest(d)))
}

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

pub fn list_dir(dir: &Path) -> Vec<Entry> {
    let mut v: Vec<Entry> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .map(|e| {
                    let path = e.path();
                    let is_dir = path.is_dir();
                    Entry { name: e.file_name().to_string_lossy().into_owned(), badge: badge_for(&path, is_dir), path, is_dir }
                })
                .collect()
        })
        .unwrap_or_default();
    v.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    v
}

/// Regex search across text (a file or every Lua in an APK); returns `file:line: text`.
pub fn regex_search(pattern: &str, path: &Path) -> Result<String, String> {
    let re = regex::Regex::new(pattern).map_err(|e| e.to_string())?;
    let mut inputs: Vec<(String, Vec<u8>)> = Vec::new();
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    if matches!(ext.as_str(), "apk" | "zip" | "jar") {
        inputs = lua_inspector::scan_zip_for_lua(path)?;
    } else {
        inputs.push((path.display().to_string(), std::fs::read(path).map_err(|e| e.to_string())?));
    }
    let mut out = String::new();
    let mut n = 0;
    for (name, data) in inputs {
        for (i, line) in String::from_utf8_lossy(&data).lines().enumerate() {
            if re.is_match(line) {
                n += 1;
                if n <= 500 {
                    out += &format!("{name}:{}: {}\n", i + 1, crate::util::short(line.trim(), 160));
                }
            }
        }
    }
    Ok(format!("{n} match(es)\n{out}"))
}

/// Line-level diff (LCS-free: set based, good for comparing two Lua / report files).
pub fn simple_diff(a: &str, b: &str) -> String {
    let sa: std::collections::HashSet<&str> = a.lines().collect();
    let sb: std::collections::HashSet<&str> = b.lines().collect();
    let mut out = String::new();
    for l in a.lines().filter(|l| !sb.contains(l)) {
        out += &format!("- {l}\n");
    }
    for l in b.lines().filter(|l| !sa.contains(l)) {
        out += &format!("+ {l}\n");
    }
    if out.is_empty() { "files have identical lines".into() } else { out }
}

/// Full Lua report for any file: inspection → auto-decrypt → deobf.
pub fn lua_lab_report(data: &[u8]) -> (String, Vec<u8>) {
    let mut rep = String::new();
    rep += &lua_inspector::inspect(data).render();
    rep += &format!("\n{}\n", hashes(data));
    let (trail, plain) = lua_crypto::auto_decrypt(data);
    rep += "\n── Decryption trail ──\n";
    for t in &trail {
        rep += &format!("• {t}\n");
    }
    let text = String::from_utf8_lossy(&plain);
    let d = deobf::run_all(&text);
    rep += "\n── Deobfuscation ──\n";
    for s in &d.steps {
        rep += &format!("• {s}\n");
    }
    (rep, d.output.into_bytes())
}
