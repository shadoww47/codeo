//! Shared helpers: hashes, directory listing for the file drawer, full Lua pipeline.

use crate::{deobf, lua_crypto, lua_inspector, lua_unwrap};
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

/// Full Lua report for any file: inspection → auto-decrypt → deobf.
pub fn lua_lab_report(data: &[u8]) -> (String, Vec<u8>) {
    let mut rep = String::new();
    rep += &lua_inspector::inspect(data).render();
    rep += &format!("\n{}\n", hashes(data));
    // Alternate wrapper-peeling and decryption until nothing changes (max 6 rounds).
    let (mut trail, mut plain) = (Vec::new(), data.to_vec());
    for _ in 0..6 {
        let before = plain.clone();
        let (t1, p1) = lua_unwrap::peel_all(&plain);
        trail.extend(t1);
        let (t2, p2) = lua_crypto::auto_decrypt(&p1);
        trail.extend(t2.into_iter().filter(|s| !s.contains("plaintext Lua reached")));
        plain = p2;
        if plain == before {
            break;
        }
    }
    rep += "\n── Decryption / unwrap trail ──\n";
    for t in &trail {
        rep += &format!("• {t}\n");
    }
    let text = String::from_utf8_lossy(&plain);
    rep += &format!("\nResult: {}\n", lua_inspector::inspect(&plain).kind);
    let d = deobf::run_all(&text);
    rep += "\n── Deobfuscation ──\n";
    for s in &d.steps {
        rep += &format!("• {s}\n");
    }
    (rep, d.output.into_bytes())
}
