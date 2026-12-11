//! Tiny JSON value, parser and writer (std only), so the core has no dependencies.
#[derive(Debug, Clone, PartialEq)]
pub enum J {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<J>),
    Obj(Vec<(String, J)>),
}

impl J {
    pub fn get(&self, k: &str) -> Option<&J> {
        if let J::Obj(v) = self { v.iter().find(|(a, _)| a == k).map(|(_, b)| b) } else { None }
    }
    pub fn str(&self, k: &str) -> String {
        match self.get(k) { Some(J::Str(s)) => s.clone(), Some(J::Num(n)) => n.to_string(), _ => String::new() }
    }
    pub fn int(&self, k: &str, d: i64) -> i64 {
        match self.get(k) { Some(J::Num(n)) => *n as i64, Some(J::Str(s)) => s.parse().unwrap_or(d), _ => d }
    }
    pub fn bool(&self, k: &str) -> bool {
        matches!(self.get(k), Some(J::Bool(true)))
    }
    pub fn arr(&self, k: &str) -> Vec<J> {
        match self.get(k) { Some(J::Arr(v)) => v.clone(), _ => vec![] }
    }
    pub fn obj(pairs: Vec<(&str, J)>) -> J {
        J::Obj(pairs.into_iter().map(|(a, b)| (a.to_string(), b)).collect())
    }
    pub fn s(x: impl Into<String>) -> J { J::Str(x.into()) }
    pub fn write(&self, out: &mut String) {
        match self {
            J::Null => out.push_str("null"),
            J::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            J::Num(n) => {
                if n.fract() == 0.0 && n.abs() < 1e15 { out.push_str(&format!("{}", *n as i64)) } else { out.push_str(&n.to_string()) }
            }
            J::Str(s) => write_str(s, out),
            J::Arr(v) => {
                out.push('[');
                for (i, x) in v.iter().enumerate() { if i > 0 { out.push(','); } x.write(out); }
                out.push(']');
            }
            J::Obj(v) => {
                out.push('{');
                for (i, (k, x)) in v.iter().enumerate() { if i > 0 { out.push(','); } write_str(k, out); out.push(':'); x.write(out); }
                out.push('}');
            }
        }
    }
    pub fn dump(&self) -> String { let mut s = String::new(); self.write(&mut s); s }
}

fn write_str(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

pub fn parse(src: &str) -> Result<J, String> {
    let b: Vec<char> = src.chars().collect();
    let mut p = 0;
    let v = value(&b, &mut p)?;
    ws(&b, &mut p);
    if p != b.len() { return Err(format!("trailing characters at {p}")); }
    Ok(v)
}

/// Parses one JSON value at the start of `src`; returns it and how many chars it used.
pub fn parse_prefix(src: &str) -> Result<(J, usize), String> {
    let b: Vec<char> = src.chars().collect();
    let mut p = 0;
    let v = value(&b, &mut p)?;
    Ok((v, p))
}

fn ws(b: &[char], p: &mut usize) { while *p < b.len() && b[*p].is_whitespace() { *p += 1; } }

fn value(b: &[char], p: &mut usize) -> Result<J, String> {
    ws(b, p);
    if *p >= b.len() { return Err("unexpected end".into()); }
    match b[*p] {
        '{' => {
            *p += 1;
            let mut v = vec![];
            ws(b, p);
            if *p < b.len() && b[*p] == '}' { *p += 1; return Ok(J::Obj(v)); }
            loop {
                ws(b, p);
                let k = match value(b, p)? { J::Str(s) => s, _ => return Err("object key must be a string".into()) };
                ws(b, p);
                if *p >= b.len() || b[*p] != ':' { return Err("expected ':'".into()); }
                *p += 1;
                let x = value(b, p)?;
                v.push((k, x));
                ws(b, p);
                match b.get(*p) { Some(',') => *p += 1, Some('}') => { *p += 1; break; } _ => return Err("expected ',' or '}'".into()) }
            }
            Ok(J::Obj(v))
        }
        '[' => {
            *p += 1;
            let mut v = vec![];
            ws(b, p);
            if *p < b.len() && b[*p] == ']' { *p += 1; return Ok(J::Arr(v)); }
            loop {
                v.push(value(b, p)?);
                ws(b, p);
                match b.get(*p) { Some(',') => *p += 1, Some(']') => { *p += 1; break; } _ => return Err("expected ',' or ']'".into()) }
            }
            Ok(J::Arr(v))
        }
        '"' => {
            *p += 1;
            let mut s = String::new();
            loop {
                let c = *b.get(*p).ok_or("unterminated string")?;
                *p += 1;
                match c {
                    '"' => break,
                    '\\' => {
                        let e = *b.get(*p).ok_or("bad escape")?;
                        *p += 1;
                        match e {
                            'n' => s.push('\n'), 't' => s.push('\t'), 'r' => s.push('\r'), 'b' => s.push('\u{8}'), 'f' => s.push('\u{c}'),
                            '/' => s.push('/'), '\\' => s.push('\\'), '"' => s.push('"'),
                            'u' => {
                                let mut cp = hex4(b, p)?;
                                if (0xD800..0xDC00).contains(&cp) && b.get(*p) == Some(&'\\') && b.get(*p + 1) == Some(&'u') {
                                    *p += 2;
                                    let lo = hex4(b, p)?;
                                    cp = 0x10000 + ((cp - 0xD800) << 10) + (lo.wrapping_sub(0xDC00) & 0x3FF);
                                }
                                s.push(char::from_u32(cp).unwrap_or('\u{fffd}'));
                            }
                            _ => return Err("bad escape".into()),
                        }
                    }
                    c => s.push(c),
                }
            }
            Ok(J::Str(s))
        }
        't' if b[*p..].starts_with(&['t', 'r', 'u', 'e']) => { *p += 4; Ok(J::Bool(true)) }
        'f' if b[*p..].starts_with(&['f', 'a', 'l', 's', 'e']) => { *p += 5; Ok(J::Bool(false)) }
        'n' if b[*p..].starts_with(&['n', 'u', 'l', 'l']) => { *p += 4; Ok(J::Null) }
        _ => {
            let st = *p;
            while *p < b.len() && (b[*p].is_ascii_digit() || "+-.eE".contains(b[*p])) { *p += 1; }
            let t: String = b[st..*p].iter().collect();
            t.parse::<f64>().map(J::Num).map_err(|_| format!("bad value at {st}"))
        }
    }
}

fn hex4(b: &[char], p: &mut usize) -> Result<u32, String> {
    if *p + 4 > b.len() { return Err("bad \\u escape".into()); }
    let t: String = b[*p..*p + 4].iter().collect();
    *p += 4;
    u32::from_str_radix(&t, 16).map_err(|_| "bad \\u escape".to_string())
}
