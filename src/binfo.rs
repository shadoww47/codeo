//! Generic binary tools (std only): file-type sniffing, hex dump, strings, overview.

use crate::util::{entropy, printable_ratio};

pub fn sniff(d: &[u8]) -> &'static str {
    let t: &[(&[u8], &str)] = &[
        (b"PK\x03\x04", "zip"),
        (b"\x7fELF", "elf"),
        (b"dex\n", "dex"),
        (b"\x1bLua", "lua-bytecode"),
        (b"\x1bLJ", "luajit-bytecode"),
        (b"\x03\x00\x08\x00", "axml"),
        (b"\x02\x00\x0c\x00", "arsc"),
        (b"\x89PNG", "png"),
        (b"%PDF", "pdf"),
        (b"\x1f\x8b", "gzip"),
        (b"SQLite format 3", "sqlite"),
    ];
    for (m, name) in t {
        if d.starts_with(m) {
            return name;
        }
    }
    if printable_ratio(&d[..d.len().min(4096)]) > 0.92 { "text" } else { "binary" }
}

pub fn describe(kind: &str) -> &'static str {
    match kind {
        "zip" => "ZIP / APK / JAR archive",
        "elf" => "native ELF binary (.so / executable)",
        "dex" => "Dalvik DEX bytecode",
        "lua-bytecode" => "compiled Lua bytecode",
        "luajit-bytecode" => "compiled LuaJIT bytecode",
        "axml" => "Android binary XML",
        "arsc" => "Android compiled resources",
        "png" => "PNG image",
        "pdf" => "PDF document",
        "gzip" => "gzip data",
        "sqlite" => "SQLite database",
        "text" => "text (source / script)",
        _ => "unknown binary / possibly encrypted",
    }
}

pub fn hexdump(d: &[u8], off: usize, len: usize) -> String {
    if off >= d.len() {
        return format!("offset 0x{off:x} is beyond the end of file ({} bytes)", d.len());
    }
    let end = (off + len.min(1 << 20)).min(d.len());
    let mut s = String::new();
    for (i, c) in d[off..end].chunks(16).enumerate() {
        let hex: String = (0..16).map(|k| c.get(k).map_or("   ".to_string(), |b| format!("{b:02x} "))).collect();
        let asc: String = c.iter().map(|&b| if (32..127).contains(&b) { b as char } else { '.' }).collect();
        s += &format!("{:08x}  {hex} |{asc}|\n", off + i * 16);
    }
    s + &format!("({} of {} bytes)\n", end - off, d.len())
}

/// ASCII strings of at least `min` chars with their offsets.
pub fn strings(d: &[u8], min: usize) -> Vec<(usize, String)> {
    let (mut out, mut start) = (Vec::new(), None::<usize>);
    for (i, &b) in d.iter().enumerate().chain(std::iter::once((d.len(), &0u8))) {
        let ok = (32..127).contains(&b) || b == b'\t';
        match (ok, start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                if i - s >= min {
                    out.push((s, String::from_utf8_lossy(&d[s..i]).into_owned()));
                }
                start = None;
            }
            _ => {}
        }
    }
    out
}

pub fn strings_report(d: &[u8], min: usize, limit: usize) -> String {
    let all = strings(d, min);
    let mut s = format!("{} strings (min length {min})\n", all.len());
    for (off, t) in all.iter().take(limit) {
        s += &format!("{off:08x}  {}\n", crate::util::short(t, 160));
    }
    if all.len() > limit {
        s += &format!("… {} more (use --min to filter)\n", all.len() - limit);
    }
    s
}

pub fn overview(d: &[u8]) -> String {
    let k = sniff(d);
    let mut s = format!("Type: {} ({k})\nSize: {} bytes\nEntropy: {:.2} bits/byte", describe(k), d.len(), entropy(d));
    if entropy(d) > 7.5 {
        s += "  (very high: encrypted or compressed)";
    }
    s += "\n";
    let st = strings(d, 6);
    s += &format!("Readable strings: {}\n", st.len());
    for (_, t) in st.iter().take(12) {
        s += &format!("  {}\n", crate::util::short(t, 100));
    }
    s
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn sniff_and_hex() {
        assert_eq!(sniff(b"\x7fELF\x02\x01"), "elf");
        assert_eq!(sniff(b"print('hello world')"), "text");
        let h = hexdump(b"ABCDEFGHIJKLMNOPQR", 0, 32);
        assert!(h.starts_with("00000000  41 42 43") && h.contains("|ABCDEFGHIJKLMNOP|"));
        assert!(hexdump(b"x", 5, 4).contains("beyond"));
    }
    #[test]
    fn strings_found() {
        let s = strings(b"\x00\x01hello world\x00ab\x00another one\xff", 6);
        assert_eq!(s.len(), 2);
        assert_eq!(s[0], (2, "hello world".to_string()));
    }
}
