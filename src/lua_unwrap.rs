//! Static peeling of `loadstring("...")` / `load("...")` wrapper layers (std only).
//!
//! Many "obfuscated loaders" (and the outer shell of several obfuscators) are just
//! `return loadstring("<escaped payload>")()` possibly with string.reverse().
//! We never execute the script: the literal is parsed and decoded statically.

use crate::util::*;

/// Parse a Lua string literal at `i` (quoted or long bracket). Returns (bytes, index after literal).
pub fn parse_lua_string(s: &[u8], i: usize) -> Option<(Vec<u8>, usize)> {
    let q = *s.get(i)?;
    if q == b'"' || q == b'\'' {
        let (mut out, mut j) = (Vec::new(), i + 1);
        while j < s.len() {
            let c = s[j];
            if c == q {
                return Some((out, j + 1));
            }
            if c == b'\n' {
                return None;
            }
            if c != b'\\' {
                out.push(c);
                j += 1;
                continue;
            }
            j += 1;
            let e = *s.get(j)?;
            j += 1;
            match e {
                b'n' => out.push(b'\n'),
                b'r' => out.push(b'\r'),
                b't' => out.push(b'\t'),
                b'a' => out.push(7),
                b'b' => out.push(8),
                b'f' => out.push(12),
                b'v' => out.push(11),
                b'\\' | b'"' | b'\'' | b'\n' => out.push(e),
                b'x' => {
                    let h = std::str::from_utf8(s.get(j..j + 2)?).ok()?;
                    out.push(u8::from_str_radix(h, 16).ok()?);
                    j += 2;
                }
                b'z' => {
                    while j < s.len() && s[j].is_ascii_whitespace() {
                        j += 1;
                    }
                }
                b'0'..=b'9' => {
                    let mut v = (e - b'0') as u32;
                    for _ in 0..2 {
                        match s.get(j) {
                            Some(d) if d.is_ascii_digit() => {
                                v = v * 10 + (d - b'0') as u32;
                                j += 1;
                            }
                            _ => break,
                        }
                    }
                    if v > 255 {
                        return None;
                    }
                    out.push(v as u8);
                }
                _ => return None,
            }
        }
        None
    } else if q == b'[' {
        let mut k = i + 1;
        while s.get(k) == Some(&b'=') {
            k += 1;
        }
        if s.get(k) != Some(&b'[') {
            return None;
        }
        let eq = k - i - 1;
        let close: Vec<u8> = std::iter::once(b']').chain(std::iter::repeat(b'=').take(eq)).chain(std::iter::once(b']')).collect();
        let mut start = k + 1;
        if s.get(start) == Some(&b'\r') {
            start += 1;
        }
        if s.get(start) == Some(&b'\n') {
            start += 1;
        }
        let end = s[start..].windows(close.len()).position(|w| w == close.as_slice())? + start;
        Some((s[start..end].to_vec(), end + close.len()))
    } else {
        None
    }
}

fn is_ident(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'.' || b == b':'
}

fn skip_ws(s: &[u8], mut i: usize) -> usize {
    while i < s.len() && s[i].is_ascii_whitespace() {
        i += 1;
    }
    i
}

fn plausible(d: &[u8]) -> bool {
    d.starts_with(b"\x1bLua") || d.starts_with(b"\x1bLJ") || (printable_ratio(d) > 0.85 && d.len() >= 8)
}

/// Find the first `loadstring(<literal>)` / `load(<literal>)` and decode its payload.
/// Handles `string.reverse(...)` and `("lit"):reverse()`.
pub fn peel_once(src: &[u8]) -> Option<(String, Vec<u8>)> {
    for name in ["loadstring", "load"] {
        let pat = name.as_bytes();
        let mut from = 0;
        while let Some(rel) = src[from..].windows(pat.len()).position(|w| w == pat) {
            let at = from + rel;
            from = at + pat.len();
            if at > 0 && is_ident(src[at - 1]) {
                continue;
            }
            let mut i = skip_ws(src, at + pat.len());
            if src.get(i) != Some(&b'(') {
                continue;
            }
            i = skip_ws(src, i + 1);
            let mut reverse = false;
            loop {
                if src[i..].starts_with(b"string.reverse(") {
                    reverse = !reverse;
                    i = skip_ws(src, i + 15);
                } else if src.get(i) == Some(&b'(') {
                    i = skip_ws(src, i + 1);
                } else {
                    break;
                }
            }
            if let Some((mut lit, end)) = parse_lua_string(src, i) {
                if src[end..].starts_with(b"):reverse()") || src[end..].starts_with(b"):reverse ()") {
                    reverse = !reverse;
                }
                if reverse {
                    lit.reverse();
                }
                // payload may itself be base64 text
                if !plausible(&lit) {
                    if let Some(d) = b64_decode(String::from_utf8_lossy(&lit).trim()) {
                        if plausible(&d) {
                            return Some((format!("{name}() payload (base64)"), d));
                        }
                    }
                    continue;
                }
                return Some((format!("{name}() payload{}", if reverse { " (reversed)" } else { "" }), lit));
            }
        }
    }
    None
}

/// Peel up to 12 nested layers. Returns the trail and the innermost payload.
pub fn peel_all(src: &[u8]) -> (Vec<String>, Vec<u8>) {
    let (mut cur, mut trail) = (src.to_vec(), Vec::new());
    for n in 1..=12 {
        match peel_once(&cur) {
            Some((what, inner)) if inner != cur => {
                trail.push(format!("wrapper layer {n}: {what} → {} bytes", inner.len()));
                cur = inner;
            }
            _ => break,
        }
    }
    (trail, cur)
}

#[cfg(test)]
mod t {
    use super::*;
    fn esc(s: &str) -> String {
        s.bytes().map(|b| format!("\\{b}")).collect()
    }
    #[test]
    fn one_layer() {
        let src = format!("return loadstring(\"{}\")()", esc("print('hello world')"));
        assert_eq!(peel_once(src.as_bytes()).unwrap().1, b"print('hello world')");
    }
    #[test]
    fn nested_and_reverse() {
        let inner = format!("loadstring(\"{}\")()", esc("print('deep payload ok')"));
        let rev: String = inner.chars().rev().collect();
        let outer = format!("load(string.reverse(\"{}\"))()", esc(&rev));
        let (trail, out) = peel_all(outer.as_bytes());
        assert_eq!(out, b"print('deep payload ok')");
        assert_eq!(trail.len(), 2);
    }
    #[test]
    fn long_bracket_and_hex() {
        assert_eq!(peel_once(b"loadstring([==[local a = 1; return a]==])()").unwrap().1, b"local a = 1; return a");
        assert_eq!(peel_once(b"load(\"\\x70rint('abcdefgh')\")()").unwrap().1, b"print('abcdefgh')");
    }
    #[test]
    fn ignores_non_literal() {
        assert!(peel_once(b"loadstring(game:HttpGet('http://x'))()").is_none());
        assert!(peel_once(b"myload(\"print('abcdefghijk')\")").is_none());
    }
}
