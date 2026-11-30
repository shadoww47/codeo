//! Zip the outputs, copy them to the public Download folder.

use crate::config;
use std::io::Write;
use std::path::{Path, PathBuf};

/// Files worth bundling: everything in `dir` (depth <= 3) except chat sessions and our own zips.
pub fn collect(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if depth > 3 {
        return;
    }
    if let Ok(rd) = std::fs::read_dir(dir) {
        let mut v: Vec<_> = rd.flatten().collect();
        v.sort_by_key(|e| e.file_name());
        for e in v {
            let p = e.path();
            let name = e.file_name().to_string_lossy().into_owned();
            if p.is_dir() {
                collect(&p, depth + 1, out);
            } else if !name.starts_with("session") && !name.starts_with("kryptx_bundle_") {
                out.push(p);
            }
        }
    }
}

/// Public Download folder (or a local folder off-device).
pub fn download_dir() -> PathBuf {
    let p = if cfg!(target_os = "android") { PathBuf::from("/sdcard/Download/kryptx_out") } else { config::data_dir().join("download") };
    let _ = std::fs::create_dir_all(&p);
    p
}

/// Zip `files` (name inside the zip = path relative to `base`).
pub fn zip_files(files: &[PathBuf], base: &Path, dest: &Path) -> Result<usize, String> {
    let f = std::fs::File::create(dest).map_err(|e| format!("{}: {e}", dest.display()))?;
    let mut zw = zip::ZipWriter::new(f);
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let mut n = 0;
    for p in files {
        let data = match std::fs::read(p) {
            Ok(d) => d,
            Err(_) => continue,
        };
        let name = p.strip_prefix(base).unwrap_or(p).to_string_lossy().replace('\\', "/");
        zw.start_file(name.trim_start_matches('/'), opts).map_err(|e| e.to_string())?;
        zw.write_all(&data).map_err(|e| e.to_string())?;
        n += 1;
    }
    zw.finish().map_err(|e| e.to_string())?;
    Ok(n)
}

/// Copy outputs into the Download folder. Returns (files copied, folder).
pub fn copy_to_download(files: &[PathBuf], base: &Path) -> Result<(usize, PathBuf), String> {
    let dest = download_dir();
    let mut n = 0;
    for p in files {
        let rel = p.strip_prefix(base).unwrap_or(p);
        let target = dest.join(rel);
        if target == *p {
            n += 1;
            continue;
        }
        if let Some(par) = target.parent() {
            std::fs::create_dir_all(par).map_err(|e| format!("{}: {e} (grant All files access)", par.display()))?;
        }
        std::fs::copy(p, &target).map_err(|e| format!("{}: {e} (grant All files access)", target.display()))?;
        n += 1;
    }
    Ok((n, dest))
}

/// `kryptx bundle`: zip the output folder (and optionally the sandbox) into one archive.
pub fn run(include_sandbox: bool, copy_only: bool) -> Result<String, String> {
    let out = config::export_dir();
    let mut files = Vec::new();
    collect(&out, 0, &mut files);
    let mut base = out.clone();
    if include_sandbox {
        let sb = config::sandbox_dir();
        let before = files.len();
        collect(&sb, 0, &mut files);
        if files.len() > before {
            base = sb.parent().map(|p| p.to_path_buf()).unwrap_or(out.clone());
        }
    }
    if files.is_empty() {
        return Err("no output files yet - run /deobf, /run or ask the AI first".into());
    }
    if copy_only {
        let (n, dest) = copy_to_download(&files, &base)?;
        return Ok(format!("copied {n} file(s) to {}", dest.display()));
    }
    let name = format!("kryptx_bundle_{}.zip", crate::usage::today());
    let dest = download_dir().join(&name);
    let n = zip_files(&files, &base, &dest)?;
    let size = std::fs::metadata(&dest).map(|m| m.len()).unwrap_or(0);
    Ok(format!("zipped {n} file(s)\nwrote {} ({size} bytes)", dest.display()))
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn collects_and_filters() {
        let d = std::env::temp_dir().join(format!("kx_bundle_{}", std::process::id()));
        std::fs::create_dir_all(d.join("sub")).unwrap();
        std::fs::write(d.join("a.lua"), "x").unwrap();
        std::fs::write(d.join("session_1.json"), "x").unwrap();
        std::fs::write(d.join("sub/b.txt"), "y").unwrap();
        let mut v = Vec::new();
        collect(&d, 0, &mut v);
        assert_eq!(v.len(), 2);
        std::fs::remove_dir_all(&d).unwrap();
    }
}
