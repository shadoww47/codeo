//! Finds hidden strings in Lua source: escaped literals, base64/hex literals, string.char(...) lists,
//! byte tables and single-byte-XOR encoded data. std-only; reports what each one decodes to.

#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub kind: String,
    pub line: usize,
    pub raw: String,
    pub decoded: String,
}

fn b64(s: &str) -> Option<Vec<u8>> {
    let (mut out, mut acc, mut bits) = (Vec::new(), 0u32, 0u32);
    for c in s.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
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

fn printable_ratio(b: &[u8]) -> f32 {
    if b.is_empty() {
        return 0.0;
    }
    b.iter().filter(|&&c| (0x20..0x7f).contains(&c) || c == b'\n' || c == b'\t' || c == b'\r').count() as f32 / b.len() as f32
}

fn readable(b: &[u8]) -> bool {
    b.len() >= 4 && printable_ratio(b) >= 0.9 && b.iter().filter(|c| c.is_ascii_alphabetic()).count() * 2 >= b.len() / 2
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).chars().take(300).collect()
}

/// Best single-byte XOR key that turns `b` into readable text.
pub fn xor_guess(b: &[u8]) -> Option<(u8, Vec<u8>)> {
    if b.len() < 6 {
        return None;
    }
    let mut best: Option<(f32, u8, Vec<u8>)> = None;
    for k in 1..=255u8 {
        let d: Vec<u8> = b.iter().map(|c| c ^ k).collect();
        if readable(&d) {
            let sc = printable_ratio(&d) + d.iter().filter(|c| **c == b' ').count() as f32 / d.len() as f32;
            if best.as_ref().map_or(true, |(s, _, _)| sc > *s) {
                best = Some((sc, k, d));
            }
        }
    }
    best.map(|(_, k, d)| (k, d))
}

/// Decode a Lua quoted literal body. Returns (bytes, had_numeric_escapes).
fn unescape(body: &[u8]) -> (Vec<u8>, bool) {
    let (mut out, mut esc, mut i) = (Vec::new(), false, 0);
    while i < body.len() {
        if body[i] != b'\\' || i + 1 >= body.len() {
            out.push(body[i]);
            i += 1;
            continue;
        }
        i += 1;
        match body[i] {
            b'n' => out.push(b'\n'),
            b't' => out.push(b'\t'),
            b'r' => out.push(b'\r'),
            b'a' => out.push(7),
            b'b' => out.push(8),
            b'f' => out.push(12),
            b'v' => out.push(11),
            b'x' if i + 2 < body.len() + 0 && body.len() >= i + 3 => {
                let h = std::str::from_utf8(&body[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok());
                if let Some(v) = h {
                    out.push(v);
                    esc = true;
                    i += 2;
                }
            }
            b'0'..=b'9' => {
                let mut n = 0u32;
                let mut k = 0;
                while k < 3 && i < body.len() && body[i].is_ascii_digit() {
                    n = n * 10 + (body[i] - b'0') as u32;
                    i += 1;
                    k += 1;
                }
                out.push(n.min(255) as u8);
                esc = true;
                continue;
            }
            c => out.push(c),
        }
        i += 1;
    }
    (out, esc)
}

fn line_of(src: &[u8], pos: usize) -> usize {
    src[..pos.min(src.len())].iter().filter(|&&c| c == b'\n').count() + 1
}

fn numbers(s: &str) -> Option<Vec<u8>> {
    let mut v = Vec::new();
    for part in s.split(',') {
        let t = part.trim();
        if t.is_empty() {
            continue;
        }
        let n: u32 = if let Some(h) = t.strip_prefix("0x") { u32::from_str_radix(h, 16).ok()? } else { t.parse().ok()? };
        if n > 255 {
            return None;
        }
        v.push(n as u8);
    }
    Some(v)
}

pub fn analyze(src: &str) -> Vec<Found> {
    let s = src.as_bytes();
    let mut out: Vec<Found> = Vec::new();
    let mut i = 0;
    let n = s.len();
    while i < n {
        let c = s[i];
        // comments
        if c == b'-' && s.get(i + 1) == Some(&b'-') {
            if s.get(i + 2) == Some(&b'[') && matches!(s.get(i + 3), Some(b'[') | Some(b'=')) {
                let end = src[i..].find("]]").map_or(n, |e| i + e + 2);
                i = end;
            } else {
                while i < n && s[i] != b'\n' {
                    i += 1;
                }
            }
            continue;
        }
        // quoted literals
        if c == b'"' || c == b'\'' {
            let q = c;
            let start = i + 1;
            let mut j = start;
            while j < n && s[j] != q && s[j] != b'\n' {
                if s[j] == b'\\' {
                    j += 1;
                }
                j += 1;
            }
            let body = &s[start..j.min(n)];
            let (dec, esc) = unescape(body);
            let raw = String::from_utf8_lossy(body).into_owned();
            let ln = line_of(s, i);
            if esc && dec.len() >= 4 {
                if readable(&dec) {
                    out.push(Found { kind: "escaped string".into(), line: ln, raw: raw.chars().take(60).collect(), decoded: text(&dec) });
                } else if let Some((k, d)) = xor_guess(&dec) {
                    out.push(Found { kind: format!("escaped string, XOR 0x{k:02x}"), line: ln, raw: raw.chars().take(60).collect(), decoded: text(&d) });
                }
            } else if body.len() >= 16 && body.iter().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'=')) {
                if body.len() % 2 == 0 && body.iter().all(|b| b.is_ascii_hexdigit()) {
                    let d: Vec<u8> = (0..body.len() / 2).filter_map(|k| u8::from_str_radix(&raw[k * 2..k * 2 + 2], 16).ok()).collect();
                    if readable(&d) {
                        out.push(Found { kind: "hex string".into(), line: ln, raw: raw.chars().take(60).collect(), decoded: text(&d) });
                    }
                } else if let Some(d) = b64(&raw) {
                    if readable(&d) {
                        out.push(Found { kind: "base64 string".into(), line: ln, raw: raw.chars().take(60).collect(), decoded: text(&d) });
                    } else if let Some((k, x)) = xor_guess(&d) {
                        out.push(Found { kind: format!("base64 + XOR 0x{k:02x}"), line: ln, raw: raw.chars().take(60).collect(), decoded: text(&x) });
                    }
                }
            }
            i = j + 1;
            continue;
        }
        // string.char(65, 66, ...)
        if s[i..].starts_with(b"char(") && (i == 0 || !s[i - 1].is_ascii_alphanumeric() || s[i - 1] == b'.' || s[i - 1] == b':') {
            if let Some(end) = src[i + 5..].find(')') {
                if let Some(v) = numbers(&src[i + 5..i + 5 + end]) {
                    if v.len() >= 3 {
                        let ln = line_of(s, i);
                        let raw = format!("char({})", &src[i + 5..i + 5 + end].chars().take(50).collect::<String>());
                        if readable(&v) || printable_ratio(&v) >= 0.9 {
                            out.push(Found { kind: "string.char".into(), line: ln, raw, decoded: text(&v) });
                        } else if let Some((k, d)) = xor_guess(&v) {
                            out.push(Found { kind: format!("string.char, XOR 0x{k:02x}"), line: ln, raw, decoded: text(&d) });
                        }
                    }
                }
                i += 5 + end;
                continue;
            }
        }
        // byte tables {104, 101, ...}
        if c == b'{' {
            if let Some(end) = src[i + 1..].find('}') {
                let inner = &src[i + 1..i + 1 + end];
                if inner.len() >= 11 && inner.bytes().all(|b| b.is_ascii_digit() || matches!(b, b',' | b' ' | b'\n' | b'\t' | b'\r' | b'x' | b'a'..=b'f' | b'A'..=b'F')) {
                    if let Some(v) = numbers(inner) {
                        if v.len() >= 6 {
                            let ln = line_of(s, i);
                            let raw = format!("{{{} bytes}}", v.len());
                            if readable(&v) {
                                out.push(Found { kind: "byte table".into(), line: ln, raw, decoded: text(&v) });
                            } else if let Some((k, d)) = xor_guess(&v) {
                                out.push(Found { kind: format!("byte table, XOR 0x{k:02x}"), line: ln, raw, decoded: text(&d) });
                            }
                        }
                    }
                    i += end + 2;
                    continue;
                }
            }
        }
        i += 1;
    }
    out
}

pub fn report(src: &str) -> String {
    let f = analyze(src);
    if f.is_empty() {
        return "No encoded strings found (escapes, base64, hex, string.char, byte tables, single-byte XOR).\n".into();
    }
    let mut s = format!("{} hidden string(s):\n", f.len());
    for x in f.iter().take(300) {
        s += &format!("  line {:<5} {:<24} {}\n      -> {}\n", x.line, x.kind, x.raw, x.decoded.replace('\n', "\\n"));
    }
    s
}

/// Source with every decoded string appended as `-- decoded:` notes next to its line (for the report).
pub fn annotate(src: &str) -> String {
    let f = analyze(src);
    let mut lines: Vec<String> = src.lines().map(|l| l.to_string()).collect();
    for x in f.iter().rev() {
        if x.line >= 1 && x.line <= lines.len() {
            let l = &mut lines[x.line - 1];
            l.push_str(&format!(" -- decoded: {}", x.decoded.replace('\n', "\\n").chars().take(80).collect::<String>()));
        }
    }
    lines.join("\n")
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn escaped_literal() {
        let f = analyze("local a = \"\\72\\101\\108\\108\\111 world\"\n");
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].decoded, "Hello world");
    }
    #[test]
    fn hex_escape_and_string_char() {
        let f = analyze("x = \"\\x68\\x65\\x6c\\x6c\\x6f\\x20there\"\ny = string.char(104,101,108,108,111,32,104,105)");
        assert_eq!(f.len(), 2, "{f:?}");
        assert_eq!(f[0].decoded, "hello there");
        assert_eq!(f[1].decoded, "hello hi");
    }
    #[test]
    fn base64_and_hex() {
        let f = analyze("a='SGVsbG8gdGhlcmUgZnJpZW5kcw=='\nb='68656c6c6f20776f726c6421'");
        assert_eq!(f.len(), 2, "{f:?}");
        assert_eq!(f[0].decoded, "Hello there friends");
        assert_eq!(f[1].decoded, "hello world!");
    }
    #[test]
    fn byte_table_and_xor() {
        let plain = b"loadstring is used here";
        let enc: Vec<String> = plain.iter().map(|c| (c ^ 0x5a).to_string()).collect();
        let src = format!("local t = {{{}}}\nlocal p = {{{}}}", enc.join(", "), plain.iter().map(|c| c.to_string()).collect::<Vec<_>>().join(","));
        let f = analyze(&src);
        assert_eq!(f.len(), 2, "{f:?}");
        assert!(f[0].kind.contains("XOR 0x5a") && f[0].decoded == "loadstring is used here", "{f:?}");
        assert_eq!(f[1].kind, "byte table");
    }
    #[test]
    fn ignores_comments_and_plain() {
        let f = analyze("-- \"\\72\\101\\108\\108\\111\"\nprint('hello')\n--[[ 'SGVsbG8gdGhlcmUgZnJpZW5kcw==' ]]\n");
        assert!(f.is_empty(), "{f:?}");
        assert!(report("print(1)").starts_with("No encoded"));
    }
    #[test]
    fn annotate_adds_note() {
        let a = annotate("s = string.char(104,101,108,108,111,33)\n");
        assert!(a.contains("-- decoded: hello!"), "{a}");
    }
}
