//! Search across files, folders and inside APK/ZIP archives (text, case-insensitive, or raw hex bytes).

use crate::util;
use std::path::Path;

pub struct Hits {
    pub lines: Vec<String>,
    pub files: usize,
    pub truncated: bool,
}

fn find_bytes(hay: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    if needle.is_empty() || hay.len() < needle.len() || from > hay.len() - needle.len() {
        return None;
    }
    let first = needle[0];
    let mut i = from;
    while i + needle.len() <= hay.len() {
        match hay[i..hay.len() - needle.len() + 1].iter().position(|&b| b == first) {
            None => return None,
            Some(p) => {
                i += p;
                if &hay[i..i + needle.len()] == needle {
                    return Some(i);
                }
                i += 1;
            }
        }
    }
    None
}

fn ascii_ctx(d: &[u8], at: usize, len: usize) -> String {
    let a = at.saturating_sub(16);
    let b = (at + len + 24).min(d.len());
    d[a..b].iter().map(|&c| if (32..127).contains(&c) { c as char } else { '.' }).collect()
}

/// Search one in-memory blob. `label` is shown in front of each hit.
pub fn search_bytes(label: &str, data: &[u8], query: &str, hex: bool, max: usize, out: &mut Vec<String>) {
    if out.len() >= max {
        return;
    }
    let needle: Vec<u8> = if hex {
        match unhex(query) {
            Some(n) if !n.is_empty() => n,
            _ => return,
        }
    } else {
        query.to_lowercase().into_bytes()
    };
    let is_text = util::printable_ratio(&data[..data.len().min(4096)]) > 0.85;
    if is_text && !hex {
        for (n, line) in data.split(|&b| b == b'\n').enumerate() {
            if out.len() >= max {
                return;
            }
            let s = String::from_utf8_lossy(line);
            if s.to_lowercase().contains(&query.to_lowercase()) {
                out.push(format!("{label}:{}: {}", n + 1, util::short(s.trim(), 180)));
            }
        }
    } else {
        let hay: Vec<u8> = if hex { data.to_vec() } else { data.iter().map(|b| b.to_ascii_lowercase()).collect() };
        let mut from = 0;
        while let Some(p) = find_bytes(&hay, &needle, from) {
            out.push(format!("{label}@0x{p:x}: {}", ascii_ctx(data, p, needle.len())));
            if out.len() >= max {
                return;
            }
            from = p + needle.len().max(1);
        }
    }
}

fn walk(dir: &Path, depth: usize, files: &mut Vec<std::path::PathBuf>) {
    if depth > 6 || files.len() > 20_000 {
        return;
    }
    if let Ok(rd) = std::fs::read_dir(dir) {
        let mut v: Vec<_> = rd.flatten().collect();
        v.sort_by_key(|e| e.file_name());
        for e in v {
            let p = e.path();
            if p.is_dir() {
                walk(&p, depth + 1, files);
            } else {
                files.push(p);
            }
        }
    }
}

fn is_archive(p: &Path) -> bool {
    matches!(p.extension().and_then(|e| e.to_str()).map(|e| e.to_lowercase()).as_deref(), Some("apk" | "zip" | "jar" | "aar" | "xapk"))
}

/// Search files/folders. Archives are searched entry by entry.
pub fn run(paths: &[std::path::PathBuf], query: &str, hex: bool, max: usize) -> Hits {
    let mut files = Vec::new();
    for p in paths {
        if p.is_dir() {
            walk(p, 0, &mut files);
        } else {
            files.push(p.clone());
        }
    }
    let mut lines = Vec::new();
    let mut scanned = 0;
    for f in &files {
        if lines.len() >= max {
            break;
        }
        let meta = match std::fs::metadata(f) {
            Ok(m) => m,
            Err(_) => continue,
        };
        if meta.len() > 60 << 20 {
            continue;
        }
        scanned += 1;
        let name = f.display().to_string();
        if is_archive(f) {
            search_zip(f, &name, query, hex, max, &mut lines);
        }
        if let Ok(d) = std::fs::read(f) {
            search_bytes(&name, &d, query, hex, max, &mut lines);
        }
    }
    Hits { truncated: lines.len() >= max, lines, files: scanned }
}

pub fn render(h: &Hits, query: &str) -> String {
    let mut s = format!("{} hit(s) for \"{query}\" in {} file(s){}\n", h.lines.len(), h.files, if h.truncated { " (limit reached)" } else { "" });
    for l in &h.lines {
        s += l;
        s.push('\n');
    }
    s
}

// ==== ZIP (needs the `zip` crate) ====
fn search_zip(path: &Path, label: &str, query: &str, hex: bool, max: usize, out: &mut Vec<String>) {
    use std::io::Read;
    let f = match std::fs::File::open(path) {
        Ok(f) => f,
        Err(_) => return,
    };
    let mut z = match zip::ZipArchive::new(f) {
        Ok(z) => z,
        Err(_) => return,
    };
    for i in 0..z.len().min(5000) {
        if out.len() >= max {
            return;
        }
        if let Ok(e) = z.by_index(i) {
            if e.is_dir() || e.size() > 30 << 20 {
                continue;
            }
            let name = e.name().to_string();
            let mut buf = Vec::new();
            if e.take(30 << 20).read_to_end(&mut buf).is_ok() {
                search_bytes(&format!("{label}!/{name}"), &buf, query, hex, max, out);
            }
        }
    }
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn text_and_binary() {
        let mut o = Vec::new();
        search_bytes("f", b"local x = 1\nLoadString(abc)\nend", "loadstring", false, 10, &mut o);
        assert_eq!(o.len(), 1);
        assert!(o[0].starts_with("f:2:"));
        let mut b = vec![0u8, 1, 2, 3];
        b.extend_from_slice(b"SECRET-key");
        b.extend_from_slice(&[0, 0, 0xff, 0xfe]);
        let mut o = Vec::new();
        search_bytes("bin", &b, "secret", false, 10, &mut o);
        assert_eq!(o.len(), 1);
        assert!(o[0].contains("@0x4"));
        let mut o = Vec::new();
        search_bytes("bin", &b, "fffe", true, 10, &mut o);
        assert_eq!(o.len(), 1);
        let mut o = Vec::new();
        search_bytes("bin", &b, "zzz", true, 10, &mut o);
        assert!(o.is_empty());
    }
    #[test]
    fn limit() {
        let t = "a\n".repeat(50);
        let mut o = Vec::new();
        search_bytes("f", t.as_bytes(), "a", false, 5, &mut o);
        assert_eq!(o.len(), 5);
    }
}

/// Decode a hex string (spaces, commas and 0x prefixes allowed); None if invalid.
fn unhex(s: &str) -> Option<Vec<u8>> {
    let clean: String = s.replace("0x", "").chars().filter(|c| !c.is_whitespace() && *c != ',').collect();
    hex::decode(clean).ok()
}
