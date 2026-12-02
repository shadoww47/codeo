//! Post-deobfuscation cleanup for Lua: constant folding, dead `if false` branches and renaming of
//! obfuscated local names. Token based (uses `lua_fmt`), so it never changes strings or comments' meaning.

use crate::lua_fmt::{beautify, tokenize, Tok};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Default, PartialEq)]
pub struct Stats {
    pub folded: usize,
    pub dead_blocks: usize,
    pub renamed: usize,
}

fn tx(t: &Tok) -> &str {
    match t {
        Tok::Word(s) | Tok::Num(s) | Tok::Str(s) | Tok::Op(s) | Tok::Comment(s) => s,
    }
}
fn is_w(t: &Tok, w: &str) -> bool {
    matches!(t, Tok::Word(s) if s == w)
}
fn is_op(t: &Tok, o: &str) -> bool {
    matches!(t, Tok::Op(s) if s == o)
}

fn parse_int(s: &str) -> Option<i64> {
    if let Some(h) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        return i64::from_str_radix(h, 16).ok();
    }
    if s.bytes().all(|b| b.is_ascii_digit()) && s.len() < 16 {
        return s.parse().ok();
    }
    None
}

/// Folds `int op int` (+ - *) and `"a" .. "b"` where operator precedence cannot change the result.
fn fold(toks: &mut Vec<Tok>) -> usize {
    let mut n = 0;
    let mut i = 0;
    while i + 2 < toks.len() {
        let prev_ok = i == 0 || matches!(&toks[i - 1], Tok::Op(o) if matches!(o.as_str(), "(" | "," | "=" | "{" | ";" | "[" | "==" | "~=" | "<" | ">" | "<=" | ">=")) || matches!(&toks[i - 1], Tok::Word(w) if matches!(w.as_str(), "return" | "then" | "do" | "in" | "and" | "or" | "not" | "local"));
        let next_op = toks.get(i + 3).and_then(|t| if let Tok::Op(o) = t { Some(o.as_str()) } else { None });
        match (&toks[i], &toks[i + 1], &toks[i + 2]) {
            (Tok::Num(a), Tok::Op(o), Tok::Num(b)) if matches!(o.as_str(), "+" | "-" | "*") && prev_ok && !matches!(next_op, Some("*" | "/" | "%" | "^" | "//" | "..")) && !(o == "-" && false) => {
                if let (Some(x), Some(y)) = (parse_int(a), parse_int(b)) {
                    let r = match o.as_str() {
                        "+" => x.checked_add(y),
                        "-" => x.checked_sub(y),
                        _ => x.checked_mul(y),
                    };
                    if let Some(r) = r.filter(|r| *r >= 0) {
                        toks.splice(i..i + 3, [Tok::Num(r.to_string())]);
                        n += 1;
                        i = i.saturating_sub(1);
                        continue;
                    }
                }
            }
            (Tok::Str(a), Tok::Op(o), Tok::Str(b)) if o == ".." && !matches!(next_op, Some("+" | "-" | "*" | "/" | "%" | "^")) => {
                let (qa, qb) = (a.chars().next(), b.chars().next());
                if matches!(qa, Some('"' | '\'')) && qa == qb && a.len() >= 2 && b.len() >= 2 {
                    let q = qa.unwrap();
                    let merged = format!("{}{}{}", &a[..a.len() - 1], &b[1..b.len() - 1], q);
                    toks.splice(i..i + 3, [Tok::Str(merged)]);
                    n += 1;
                    continue;
                }
            }
            _ => {}
        }
        i += 1;
    }
    n
}

/// Index of the `end` matching the block opened at `start` (which is the `if`/`do`/`function`/`repeat` token), plus a
/// top-level `else` position if present; None when an `elseif` is there or the block never closes.
fn block_end(toks: &[Tok], start: usize) -> Option<(usize, Option<usize>)> {
    let (mut depth, mut els) = (0i32, None);
    for (k, t) in toks.iter().enumerate().skip(start) {
        if let Tok::Word(w) = t {
            match w.as_str() {
                "if" | "function" | "do" | "repeat" => depth += 1,
                "end" | "until" => {
                    depth -= 1;
                    if depth == 0 {
                        return Some((k, els));
                    }
                }
                "else" if depth == 1 => els = Some(k),
                "elseif" if depth == 1 => return None,
                _ => {}
            }
        }
    }
    None
}

/// Hex integer literals -> decimal, `while false do ... end` removal, empty `do end` removal.
fn tidy(toks: &mut Vec<Tok>) -> usize {
    let mut n = 0;
    let mut i = 0;
    while i < toks.len() {
        if let Tok::Num(t) = &toks[i] {
            if (t.starts_with("0x") || t.starts_with("0X")) && !t.contains(['.', 'p', 'P']) {
                if let Some(v) = parse_int(t).filter(|v| *v < 1_000_000_000_000_000) {
                    toks[i] = Tok::Num(v.to_string());
                    n += 1;
                }
            }
        } else if i + 2 < toks.len() && is_w(&toks[i], "while") && is_w(&toks[i + 1], "false") && is_w(&toks[i + 2], "do") {
            if let Some((end, _)) = block_end(toks, i + 2) {
                toks.drain(i..=end);
                n += 1;
                continue;
            }
        } else if i + 1 < toks.len() && is_w(&toks[i], "do") && is_w(&toks[i + 1], "end") {
            let prev_ok = i == 0 || matches!(&toks[i - 1], Tok::Word(w) if matches!(w.as_str(), "end" | "then" | "else" | "do")) || is_op(&toks[i - 1], ";");
            if prev_ok {
                toks.drain(i..i + 2);
                n += 1;
                continue;
            }
        }
        i += 1;
    }
    n
}

/// Removes `if false then ... end` and unwraps `if true then ... end` (with optional plain else).
fn dead(toks: &mut Vec<Tok>) -> usize {
    let mut n = 0;
    let mut i = 0;
    while i + 2 < toks.len() {
        if is_w(&toks[i], "if") && is_w(&toks[i + 2], "then") {
            let truth = if is_w(&toks[i + 1], "true") { Some(true) } else if is_w(&toks[i + 1], "false") || is_w(&toks[i + 1], "nil") { Some(false) } else { None };
            if let (Some(t), Some((end, els))) = (truth, block_end(toks, i)) {
                let replacement: Vec<Tok> = match (t, els) {
                    (true, Some(e)) => toks[i + 3..e].to_vec(),
                    (true, None) => toks[i + 3..end].to_vec(),
                    (false, Some(e)) => toks[e + 1..end].to_vec(),
                    (false, None) => vec![],
                };
                toks.splice(i..=end, replacement);
                n += 1;
                continue;
            }
        }
        i += 1;
    }
    n
}

fn obf_name(s: &str) -> bool {
    if s.len() >= 4 && s.chars().all(|c| matches!(c, 'I' | 'l' | '1' | 'O' | '0' | '_')) && s.chars().any(|c| matches!(c, 'I' | 'l' | 'O')) {
        return true;
    }
    if let Some(r) = s.strip_prefix("_0x") {
        return !r.is_empty() && r.chars().all(|c| c.is_ascii_hexdigit());
    }
    if let Some(r) = s.strip_prefix("l_") {
        let parts: Vec<&str> = r.split('_').collect();
        return parts.len() == 2 && parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()));
    }
    false
}

/// Names introduced by `local`, function parameters and `for` variables.
fn declared(toks: &[Tok]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut push = |s: &str| {
        if !out.iter().any(|o| o == s) {
            out.push(s.to_string());
        }
    };
    let mut i = 0;
    while i < toks.len() {
        if is_w(&toks[i], "local") {
            let mut j = i + 1;
            if toks.get(j).map_or(false, |t| is_w(t, "function")) {
                if let Some(Tok::Word(n)) = toks.get(j + 1) {
                    push(n);
                }
            } else {
                while let Some(Tok::Word(n)) = toks.get(j) {
                    push(n);
                    if toks.get(j + 1).map_or(false, |t| is_op(t, ",")) {
                        j += 2;
                    } else {
                        break;
                    }
                }
            }
        } else if is_w(&toks[i], "function") {
            // skip an optional name, then read the parameter list
            let mut j = i + 1;
            while j < toks.len() && !is_op(&toks[j], "(") && !is_w(&toks[j], "end") {
                j += 1;
            }
            j += 1;
            while let Some(t) = toks.get(j) {
                match t {
                    Tok::Word(n) => push(n),
                    Tok::Op(o) if o == "," => {}
                    Tok::Op(o) if o == "..." => {}
                    _ => break,
                }
                j += 1;
            }
        } else if is_w(&toks[i], "for") {
            let mut j = i + 1;
            while let Some(t) = toks.get(j) {
                match t {
                    Tok::Word(n) if n != "in" => push(n),
                    Tok::Op(o) if o == "," => {}
                    _ => break,
                }
                j += 1;
            }
        }
        i += 1;
    }
    out
}

fn rename(toks: &mut Vec<Tok>) -> usize {
    let existing: HashSet<String> = toks.iter().filter_map(|t| if let Tok::Word(w) = t { Some(w.clone()) } else { None }).collect();
    let mut map: HashMap<String, String> = HashMap::new();
    let mut k = 0;
    for d in declared(toks).into_iter().filter(|d| obf_name(d)) {
        loop {
            k += 1;
            let cand = format!("var{k}");
            if !existing.contains(&cand) {
                map.insert(d.clone(), cand);
                break;
            }
        }
    }
    if map.is_empty() {
        return 0;
    }
    let mut stack: Vec<char> = Vec::new();
    for i in 0..toks.len() {
        let skip = {
            let prev_field = i > 0 && (is_op(&toks[i - 1], ".") || is_op(&toks[i - 1], ":"));
            let key = stack.last() == Some(&'{') && i > 0 && matches!(&toks[i - 1], Tok::Op(o) if matches!(o.as_str(), "{" | "," | ";")) && toks.get(i + 1).map_or(false, |t| is_op(t, "="));
            prev_field || key
        };
        match &toks[i] {
            Tok::Op(o) => match o.as_str() {
                "(" => stack.push('('),
                "{" => stack.push('{'),
                "[" => stack.push('['),
                ")" | "}" | "]" => {
                    stack.pop();
                }
                _ => {}
            },
            Tok::Word(w) if !skip => {
                if let Some(n) = map.get(w) {
                    toks[i] = Tok::Word(n.clone());
                }
            }
            _ => {}
        }
    }
    map.len()
}

/// Full cleanup. Returns the formatted source and what was done.
pub fn clean(src: &str) -> (String, Stats) {
    let mut toks: Vec<Tok> = tokenize(src).into_iter().filter(|t| !matches!(t, Tok::Comment(_))).collect();
    let mut st = Stats::default();
    for _ in 0..6 {
        let (f, d) = (fold(&mut toks) + tidy(&mut toks), dead(&mut toks));
        st.folded += f;
        st.dead_blocks += d;
        if f + d == 0 {
            break;
        }
    }
    st.renamed = rename(&mut toks);
    let flat: Vec<&str> = toks.iter().map(tx).collect();
    (beautify(&flat.join(" ")), st)
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn folds_numbers_and_strings() {
        let (o, s) = clean("local a = 2 + 3\nlocal b = \"he\" .. \"llo\"\nlocal c = x + 1 + 2\nlocal d = 2 + 3 * 4");
        assert!(o.contains("local a = 5"), "{o}");
        assert!(o.contains("\"hello\""), "{o}");
        assert!(o.contains("x + 1 + 2"), "{o}"); // left-assoc with a variable: not folded
        assert!(o.contains("2 + 3 * 4"), "{o}"); // precedence respected
        assert!(s.folded >= 2);
    }
    #[test]
    fn removes_dead_if() {
        let (o, s) = clean("if false then print('a') end\nif true then print('b') else print('c') end\nif false then x() else y() end\nprint('z')");
        assert!(!o.contains("'a'") && !o.contains("'c'") && !o.contains("x()"), "{o}");
        assert!(o.contains("'b'") && o.contains("y()") && o.contains("'z'"), "{o}");
        assert_eq!(s.dead_blocks, 3);
    }
    #[test]
    fn keeps_nested_blocks_intact() {
        let (o, _) = clean("if false then if x then y() end end\nif true then if a then b() end end\nprint(1)");
        assert!(!o.contains("y()"), "{o}");
        assert!(o.contains("b()") && o.contains("print(1)"), "{o}");
    }
    #[test]
    fn tidies_hex_while_false_and_empty_do() {
        let (o, _) = clean("local a = 0x10\nwhile false do x() end\ndo end\nwhile y do end\nprint(a, 0xFF, 1.5)");
        assert!(o.contains("local a = 16") && o.contains("255"), "{o}");
        assert!(!o.contains("x()"), "{o}");
        assert!(o.contains("while y do"), "{o}"); // real loop kept
        assert!(o.contains("1.5"), "{o}");
    }
    #[test]
    fn renames_obfuscated_locals_only() {
        let (o, s) = clean("local l_1_0 = 5\nlocal function IIlI(lIlI)\n return lIlI + l_1_0 end\nlocal t = {l_1_0 = 1}\nprint(t.l_1_0, IIlI(2), game.Players)");
        assert!(o.contains("local var1 = 5"), "{o}");
        assert!(o.contains("function var2(var3)"), "{o}");
        assert!(o.contains("t.l_1_0"), "{o}"); // field access untouched
        assert!(o.contains("{ l_1_0 = 1 }") || o.contains("{l_1_0 = 1}"), "{o}"); // table key untouched
        assert!(o.contains("game.Players") && o.contains("print"), "{o}");
        assert_eq!(s.renamed, 3);
    }
    #[test]
    fn no_collision_and_plain_code_unchanged() {
        let (o, s) = clean("local var1 = 1\nlocal l_1_0 = 2\nprint(var1, l_1_0)");
        assert!(o.contains("local var2 = 2"), "{o}");
        assert_eq!(s.renamed, 1);
        let (o2, s2) = clean("local x = 1\nprint(x)");
        assert_eq!(s2, Stats::default());
        assert!(o2.contains("local x = 1"));
    }
}
