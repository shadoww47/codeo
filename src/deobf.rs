//! Universal Lua deobfuscator (std only): string.char(), \xHH / \DDD escapes,
//! concat folding, embedded Base64 strings, single-byte XOR hints, beautifier.

use crate::util::*;

pub struct DeobfReport {
    pub steps: Vec<String>,
    pub output: String,
}

/// string.char(72,101,...) → "He..."
pub fn fold_string_char(src: &str) -> (String, usize) {
    let (mut out, mut n, mut i) = (String::new(), 0usize, 0usize);
    let pat = "string.char(";
    while let Some(p) = src[i..].find(pat) {
        let start = i + p;
        let args_start = start + pat.len();
        if let Some(rel) = src[args_start..].find(')') {
            let args = &src[args_start..args_start + rel];
            let nums: Option<Vec<u8>> = args.split(',').map(|t| t.trim().parse::<u16>().ok().filter(|v| *v < 256).map(|v| v as u8)).collect();
            if let Some(bytes) = nums.filter(|b| !b.is_empty()) {
                out.push_str(&src[i..start]);
                out.push_str(&quote_lua(&bytes));
                i = args_start + rel + 1;
                n += 1;
                continue;
            }
        }
        out.push_str(&src[i..args_start]);
        i = args_start;
    }
    out.push_str(&src[i..]);
    (out, n)
}

pub fn quote_lua(bytes: &[u8]) -> String {
    let mut s = String::from("\"");
    for &b in bytes {
        match b {
            b'"' => s.push_str("\\\""),
            b'\\' => s.push_str("\\\\"),
            b'\n' => s.push_str("\\n"),
            b'\r' => s.push_str("\\r"),
            b'\t' => s.push_str("\\t"),
            32..=126 => s.push(b as char),
            _ => s.push_str(&format!("\\{b:03}")),
        }
    }
    s.push('"');
    s
}

/// Decode \xHH and \DDD escapes found inside quoted strings (keeps unprintables escaped).
pub fn decode_escapes(src: &str) -> (String, usize) {
    let b = src.as_bytes();
    let (mut out, mut i, mut n) = (Vec::with_capacity(b.len()), 0, 0);
    let mut quote: Option<u8> = None;
    while i < b.len() {
        let c = b[i];
        match quote {
            None => {
                if c == b'"' || c == b'\'' {
                    quote = Some(c);
                }
                out.push(c);
                i += 1;
            }
            Some(q) => {
                if c == b'\\' && i + 1 < b.len() {
                    let d = b[i + 1];
                    let (val, used) = if d == b'x' && i + 3 < b.len() {
                        match std::str::from_utf8(&b[i + 2..i + 4]).ok().and_then(|h| u8::from_str_radix(h, 16).ok()) {
                            Some(v) => (Some(v), 4),
                            None => (None, 0),
                        }
                    } else if d.is_ascii_digit() {
                        let mut j = i + 1;
                        while j < b.len() && j < i + 4 && b[j].is_ascii_digit() {
                            j += 1;
                        }
                        match std::str::from_utf8(&b[i + 1..j]).ok().and_then(|t| t.parse::<u16>().ok()).filter(|v| *v < 256) {
                            Some(v) => (Some(v as u8), j - i),
                            None => (None, 0),
                        }
                    } else {
                        (None, 0)
                    };
                    if let Some(v) = val {
                        if (32..127).contains(&v) && v != b'"' && v != b'\'' && v != b'\\' {
                            out.push(v);
                        } else {
                            out.extend_from_slice(format!("\\{v:03}").as_bytes());
                        }
                        i += used;
                        n += 1;
                    } else {
                        out.push(c);
                        out.push(d);
                        i += 2;
                    }
                } else {
                    if c == q {
                        quote = None;
                    }
                    out.push(c);
                    i += 1;
                }
            }
        }
    }
    (String::from_utf8_lossy(&out).into_owned(), n)
}

/// "ab" .. "cd" → "abcd"
pub fn fold_concat(src: &str) -> (String, usize) {
    let (mut cur, mut total) = (src.to_string(), 0);
    loop {
        let mut found = false;
        for q in ['"', '\''] {
            let pat = format!("{q} .. {q}");
            let pat2 = format!("{q}..{q}");
            for p in [pat, pat2] {
                if cur.contains(&p) {
                    total += cur.matches(&p).count();
                    cur = cur.replace(&p, "");
                    found = true;
                }
            }
        }
        if !found {
            break;
        }
    }
    (cur, total)
}

/// Find quoted tokens that decode as Base64 into mostly-readable text.
pub fn find_base64_strings(src: &str) -> Vec<(String, String)> {
    let mut res = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for q in ['"', '\''] {
        for tok in src.split(q).skip(1).step_by(2) {
            if tok.len() >= 16 && tok.len() % 4 == 0 && tok.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'/' || b == b'=') && seen.insert(tok.to_string()) {
                if let Some(d) = b64_decode(tok) {
                    if printable_ratio(&d) > 0.85 && d.len() >= 6 {
                        res.push((short(tok, 40), String::from_utf8_lossy(&d).into_owned()));
                    }
                }
            }
        }
    }
    res
}

/// Indent Lua by block keywords (good enough for minified scripts).
pub fn beautify(src: &str) -> String {
    // Break minified code at ';' and keyword boundaries first.
    let mut flat = String::new();
    let mut quote: Option<char> = None;
    for ch in src.chars() {
        match quote {
            Some(q) => {
                flat.push(ch);
                if ch == q {
                    quote = None;
                }
            }
            None => {
                if ch == '"' || ch == '\'' {
                    quote = Some(ch);
                }
                if ch == ';' {
                    flat.push('\n');
                } else {
                    flat.push(ch);
                }
            }
        }
    }
    let (mut out, mut depth) = (String::new(), 0i32);
    for raw in flat.lines() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        let words: Vec<&str> = line.split(|c: char| !c.is_alphanumeric() && c != '_').collect();
        let opens = words.iter().filter(|w| matches!(**w, "function" | "do" | "then" | "repeat")).count() as i32;
        let closes = words.iter().filter(|w| matches!(**w, "end" | "until")).count() as i32;
        let first = words.first().copied().unwrap_or("");
        let dedent_first = matches!(first, "end" | "else" | "elseif" | "until");
        // `while x do` / `for .. do` count `do` once; `if .. then` once. `elseif .. then` nets zero.
        let d = if dedent_first { (depth - 1).max(0) } else { depth };
        out.push_str(&"  ".repeat(d as usize));
        out.push_str(line);
        out.push('\n');
        let elseif_adj = if first == "elseif" { 1 } else { 0 };
        depth = (depth + opens - elseif_adj - closes).max(0);
    }
    out
}

/// Run every safe transform until the text stops changing.
pub fn run_all(input: &str) -> DeobfReport {
    let mut steps = Vec::new();
    let mut cur = input.to_string();
    for round in 1..=5 {
        let before = cur.clone();
        let (a, n1) = fold_string_char(&cur);
        let (b, n2) = decode_escapes(&a);
        let (c, n3) = fold_concat(&b);
        if n1 + n2 + n3 > 0 {
            steps.push(format!("round {round}: string.char×{n1}, escapes×{n2}, concat×{n3}"));
        }
        cur = c;
        if cur == before {
            break;
        }
    }
    for (tok, dec) in find_base64_strings(&cur) {
        steps.push(format!("base64 string {tok} → {}", short(&dec.replace('\n', "⏎"), 80)));
    }
    let out = beautify(&cur);
    if steps.is_empty() {
        steps.push("no encodings found - script may use encryption; try `Decrypt` or the AI tab".into());
    }
    DeobfReport { steps, output: out }
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn schar() {
        assert_eq!(fold_string_char("x=string.char(72,105)").0, "x=\"Hi\"");
    }
    #[test]
    fn esc() {
        assert_eq!(decode_escapes("print(\"\\72\\x69\")").0, "print(\"Hi\")");
    }
    #[test]
    fn concat() {
        assert_eq!(fold_concat("\"ab\" .. \"cd\"").0, "\"abcd\"");
    }
    #[test]
    fn indent() {
        let o = beautify("function f() if x then y() end end");
        assert!(o.contains("function f()"));
    }
    #[test]
    fn b64() {
        let r = find_base64_strings("local s=\"cHJpbnQoJ2hpIHRoZXJlJykgLS0g\"");
        assert!(r[0].1.starts_with("print('hi"));
    }
}
