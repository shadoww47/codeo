//! Small std-only helpers shared by every module.

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn b64_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len() * 4 / 3 + 4);
    for chunk in data.chunks(3) {
        let n = (chunk[0] as u32) << 16
            | (*chunk.get(1).unwrap_or(&0) as u32) << 8
            | *chunk.get(2).unwrap_or(&0) as u32;
        out.push(B64[(n >> 18) as usize & 63] as char);
        out.push(B64[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 { B64[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if chunk.len() > 2 { B64[n as usize & 63] as char } else { '=' });
    }
    out
}

pub fn b64_decode(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0u32);
    for c in s.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' => break,
            b'\n' | b'\r' | b' ' | b'\t' => continue,
            _ => return None,
        };
        acc = (acc << 6) | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Some(out)
}

/// Fraction of bytes that look like readable text (0.0 - 1.0).
pub fn printable_ratio(d: &[u8]) -> f32 {
    if d.is_empty() {
        return 0.0;
    }
    let ok = d.iter().filter(|&&b| (32..127).contains(&b) || b == b'\n' || b == b'\r' || b == b'\t').count();
    ok as f32 / d.len() as f32
}

/// How many common Lua tokens appear; used to rank decryption candidates.
pub fn lua_score(d: &[u8]) -> u32 {
    let s = String::from_utf8_lossy(d);
    ["local ", "function", "return", "end", "then", "print(", "require", "game", "if ", "for ", " = ", "--"]
        .iter()
        .map(|k| s.matches(k).count().min(50) as u32)
        .sum()
}

pub fn entropy(d: &[u8]) -> f32 {
    if d.is_empty() {
        return 0.0;
    }
    let mut c = [0usize; 256];
    d.iter().for_each(|&b| c[b as usize] += 1);
    c.iter().filter(|&&n| n > 0).map(|&n| {
        let p = n as f32 / d.len() as f32;
        -p * p.log2()
    }).sum()
}

pub fn short(s: &str, n: usize) -> String {
    if s.chars().count() <= n { s.to_string() } else { format!("{}…", s.chars().take(n).collect::<String>()) }
}

pub fn read_file(p: &std::path::Path) -> Result<Vec<u8>, String> {
    std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()))
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn b64_roundtrip() {
        for s in ["", "a", "ab", "abc", "hello world!"] {
            assert_eq!(b64_decode(&b64_encode(s.as_bytes())).unwrap(), s.as_bytes());
        }
    }
}

/// Crash-safe write: data goes to `<name>.tmp` first, then replaces the target in one rename,
/// so a crash or a full disk can never leave a half-written settings or chat file.
pub fn write_atomic(path: &std::path::Path, data: impl AsRef<[u8]>) -> std::io::Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = std::path::PathBuf::from(tmp);
    std::fs::write(&tmp, data)?;
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        e
    })
}

#[cfg(test)]
mod atomic_tests {
    #[test]
    fn replaces_and_leaves_no_tmp() {
        let d = std::env::temp_dir().join(format!("kx_atomic_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&d);
        let f = d.join("a.json");
        super::write_atomic(&f, "one").unwrap();
        super::write_atomic(&f, "two").unwrap();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "two");
        assert!(!d.join("a.json.tmp").exists());
        let _ = std::fs::remove_dir_all(&d);
    }
}

/// File size for humans: "512 B", "3.4 KB", "12.0 MB".
pub fn human_size(n: u64) -> String {
    if n < 1024 {
        format!("{n} B")
    } else if n < 1024 * 1024 {
        format!("{:.1} KB", n as f64 / 1024.0)
    } else {
        format!("{:.1} MB", n as f64 / 1048576.0)
    }
}

#[cfg(test)]
mod size_tests {
    #[test]
    fn sizes() {
        assert_eq!(super::human_size(512), "512 B");
        assert_eq!(super::human_size(3482), "3.4 KB");
        assert_eq!(super::human_size(12 * 1048576), "12.0 MB");
    }
}
