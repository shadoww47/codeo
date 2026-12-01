//! Backup / restore: chats, usage history and settings go into one zip in the output folder.
//! By default the API key and PIN are left out, so the zip is safe to share or keep in cloud storage.

use crate::config;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

const SKIP_TOP: &[&str] = &["sandbox", "kryptx_out", "kryptx_sandbox"];

fn collect(dir: &Path, base: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        let rel = p.strip_prefix(base).unwrap_or(&p).to_path_buf();
        let top = rel.to_string_lossy();
        if rel.components().count() == 1 && SKIP_TOP.contains(&&*top) {
            continue;
        }
        if p.is_dir() {
            collect(&p, base, out);
        } else if std::fs::metadata(&p).map(|m| m.len() < 20 << 20).unwrap_or(false) {
            out.push(rel);
        }
    }
}

/// Remove secrets from a config JSON text.
pub fn sanitize_config(json: &str, keep_secrets: bool) -> String {
    if keep_secrets {
        return json.to_string();
    }
    match serde_json::from_str::<serde_json::Value>(json) {
        Ok(mut v) => {
            if let Some(o) = v.as_object_mut() {
                o.insert("api_key".into(), "".into());
                o.insert("pin_hash".into(), "".into());
            }
            serde_json::to_string_pretty(&v).unwrap_or_else(|_| json.to_string())
        }
        Err(_) => json.to_string(),
    }
}

/// Writes `kryptx_backup_<date>_<hhmm>.zip` into the output folder.
pub fn create(include_secrets: bool) -> Result<PathBuf, String> {
    let base = config::data_dir();
    let mut files = Vec::new();
    collect(&base, &base, &mut files);
    if files.is_empty() {
        return Err("nothing to back up yet".into());
    }
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let name = format!("kryptx_backup_{}_{:02}{:02}.zip", crate::usage::today(), (secs / 3600) % 24, (secs / 60) % 60);
    let path = config::export_dir().join(name);
    let f = std::fs::File::create(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut zw = zip::ZipWriter::new(f);
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for rel in &files {
        let mut data = Vec::new();
        std::fs::File::open(base.join(rel)).and_then(|mut f| f.read_to_end(&mut data)).map_err(|e| e.to_string())?;
        if rel.file_name().map(|n| n == "kryptx_config.json").unwrap_or(false) && rel.components().count() == 1 {
            data = sanitize_config(&String::from_utf8_lossy(&data), include_secrets).into_bytes();
        }
        zw.start_file(rel.to_string_lossy().replace('\\', "/"), opts).map_err(|e| e.to_string())?;
        zw.write_all(&data).map_err(|e| e.to_string())?;
    }
    zw.finish().map_err(|e| e.to_string())?;
    Ok(path)
}

/// Newest kryptx_backup_*.zip in the output folder.
pub fn latest() -> Option<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(config::export_dir())
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.file_name().map(|n| n.to_string_lossy().starts_with("kryptx_backup_") && n.to_string_lossy().ends_with(".zip")).unwrap_or(false))
        .collect();
    v.sort();
    v.pop()
}

/// Restores a backup. The current API key and PIN are kept when the backup has none.
pub fn restore(zip_path: &Path) -> Result<String, String> {
    let base = config::data_dir();
    let old_cfg = config::Config::load();
    let f = std::fs::File::open(zip_path).map_err(|e| format!("{}: {e}", zip_path.display()))?;
    let mut z = zip::ZipArchive::new(f).map_err(|e| format!("not a backup zip: {e}"))?;
    let mut n = 0;
    for i in 0..z.len() {
        let mut f = z.by_index(i).map_err(|e| e.to_string())?;
        let Some(rel) = f.enclosed_name() else { continue };
        if f.is_dir() {
            continue;
        }
        let first = rel.components().next().map(|c| c.as_os_str().to_string_lossy().into_owned()).unwrap_or_default();
        if SKIP_TOP.contains(&first.as_str()) {
            continue;
        }
        let out = base.join(&rel);
        if let Some(p) = out.parent() {
            let _ = std::fs::create_dir_all(p);
        }
        let mut data = Vec::new();
        f.read_to_end(&mut data).map_err(|e| e.to_string())?;
        std::fs::write(&out, data).map_err(|e| format!("{}: {e}", out.display()))?;
        n += 1;
    }
    // keep secrets that the backup did not carry
    let mut cfg = config::Config::load();
    if cfg.api_key.is_empty() {
        cfg.api_key = old_cfg.api_key;
    }
    if cfg.pin_hash.is_empty() {
        cfg.pin_hash = old_cfg.pin_hash;
    }
    cfg.save();
    Ok(format!("restored {n} file(s) from {}", zip_path.display()))
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn strips_secrets() {
        let j = r#"{"api_key":"sk-123","pin_hash":"a:b","theme":"redline"}"#;
        let s = sanitize_config(j, false);
        assert!(!s.contains("sk-123") && !s.contains("a:b") && s.contains("redline"));
        assert_eq!(sanitize_config(j, true), j);
        assert_eq!(sanitize_config("not json", false), "not json");
    }
}
