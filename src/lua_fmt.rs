//! Lua beautifier and minifier built on a small tokenizer (no external crates).
//! Both only change whitespace and comments, never the code itself.

#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    Word(String),   // identifier or keyword
    Num(String),
    Str(String),    // full literal incl. quotes / long brackets
    Op(String),     // operator or punctuation
    Comment(String),
}

fn long_bracket(c: &[char], i: usize) -> Option<usize> {
    // returns the level when c[i..] starts with [=*[
    if c.get(i) != Some(&'[') {
        return None;
    }
    let mut j = i + 1;
    while c.get(j) == Some(&'=') {
        j += 1;
    }
    if c.get(j) == Some(&'[') {
        Some(j - i - 1)
    } else {
        None
    }
}

fn read_long(c: &[char], i: usize, level: usize) -> usize {
    // i at first '[', returns index after closing bracket (or end)
    let mut j = i + level + 2;
    while j < c.len() {
        if c[j] == ']' {
            let mut k = j + 1;
            let mut n = 0;
            while c.get(k) == Some(&'=') {
                n += 1;
                k += 1;
            }
            if n == level && c.get(k) == Some(&']') {
                return k + 1;
            }
        }
        j += 1;
    }
    c.len()
}

pub fn tokenize(src: &str) -> Vec<Tok> {
    let c: Vec<char> = src.chars().collect();
    let (mut t, mut i) = (Vec::new(), 0);
    let take = |a: usize, b: usize| c[a..b].iter().collect::<String>();
    while i < c.len() {
        let ch = c[i];
        if ch.is_whitespace() {
            i += 1;
        } else if ch == '-' && c.get(i + 1) == Some(&'-') {
            let s = i;
            i += 2;
            if let Some(l) = long_bracket(&c, i) {
                i = read_long(&c, i, l);
            } else {
                while i < c.len() && c[i] != '\n' {
                    i += 1;
                }
            }
            t.push(Tok::Comment(take(s, i)));
        } else if ch == '"' || ch == '\'' {
            let s = i;
            i += 1;
            while i < c.len() && c[i] != ch {
                if c[i] == '\\' {
                    i += 1;
                }
                i += 1;
            }
            i = (i + 1).min(c.len());
            t.push(Tok::Str(take(s, i)));
        } else if let Some(l) = long_bracket(&c, i) {
            let s = i;
            i = read_long(&c, i, l);
            t.push(Tok::Str(take(s, i)));
        } else if ch.is_ascii_digit() || (ch == '.' && c.get(i + 1).map_or(false, |d| d.is_ascii_digit())) {
            let s = i;
            i += 1;
            while i < c.len() {
                let d = c[i];
                let exp = (d == '+' || d == '-') && matches!(c[i - 1], 'e' | 'E' | 'p' | 'P') && !(c[s] == '0' && matches!(c.get(s + 1), Some('x') | Some('X')) && matches!(c[i - 1], 'e' | 'E'));
                if d.is_ascii_alphanumeric() || d == '.' || d == '_' || exp {
                    i += 1;
                } else {
                    break;
                }
            }
            t.push(Tok::Num(take(s, i)));
        } else if ch.is_alphabetic() || ch == '_' {
            let s = i;
            while i < c.len() && (c[i].is_alphanumeric() || c[i] == '_') {
                i += 1;
            }
            t.push(Tok::Word(take(s, i)));
        } else {
            let three: String = c[i..(i + 3).min(c.len())].iter().collect();
            let two: String = c[i..(i + 2).min(c.len())].iter().collect();
            let n = if three == "..." {
                3
            } else if matches!(two.as_str(), "==" | "~=" | "<=" | ">=" | ".." | "::" | "//" | "<<" | ">>") {
                2
            } else {
                1
            };
            t.push(Tok::Op(take(i, i + n)));
            i += n;
        }
    }
    t
}

fn text(t: &Tok) -> &str {
    match t {
        Tok::Word(s) | Tok::Num(s) | Tok::Str(s) | Tok::Op(s) | Tok::Comment(s) => s,
    }
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Remove comments and all optional whitespace.
pub fn minify(src: &str) -> String {
    let mut out = String::new();
    for t in tokenize(src).iter().filter(|t| !matches!(t, Tok::Comment(_))) {
        let s = text(t);
        if let (Some(a), Some(b)) = (out.chars().last(), s.chars().next()) {
            let need = (is_word_char(a) && is_word_char(b))
                || (a == '-' && b == '-')
                || (a == '.' && (b == '.' || b.is_ascii_digit()))
                || (a.is_ascii_digit() && b == '.')
                || (a == '[' && (b == '[' || b == '='))
                || (matches!(a, '<' | '>' | '=' | '~' | '/' | ':') && matches!(b, '=' | '<' | '>' | '/' | ':') && !(a == '=' && b == '='));
            if need || (a == '=' && b == '=') {
                out.push(' ');
            }
        }
        out.push_str(s);
    }
    out
}

const STMT_START: &[&str] = &["local", "function", "if", "for", "while", "repeat", "return", "break", "goto"];

fn is_keyword(w: &str) -> bool {
    matches!(
        w,
        "and" | "break" | "do" | "else" | "elseif" | "end" | "false" | "for" | "function" | "goto" | "if" | "in" | "local" | "nil" | "not" | "or" | "repeat" | "return" | "then" | "true" | "until" | "while"
    )
}

fn value_end(t: &Tok) -> bool {
    match t {
        Tok::Num(_) | Tok::Str(_) => true,
        Tok::Word(w) => matches!(w.as_str(), "end" | "nil" | "true" | "false") || !is_keyword(w),
        Tok::Op(o) => matches!(o.as_str(), ")" | "]" | "}" | "..."),
        Tok::Comment(_) => false,
    }
}

fn is_w(t: &Tok, w: &str) -> bool {
    matches!(t, Tok::Word(x) if x == w)
}

/// Re-indent with one statement per line.
pub fn beautify(src: &str) -> String {
    let toks = tokenize(src);
    let mut out = String::new();
    let mut depth: i32 = 0;
    let mut line_start = true;
    let mut prev: Option<&Tok> = None;
    let mut prev_unary = false;

    for t in toks.iter() {
        let s = text(t);
        let closer = is_w(t, "end") || is_w(t, "until") || is_w(t, "else") || is_w(t, "elseif");
        let mut brk = closer;
        if let Some(p) = prev {
            brk |= matches!(p, Tok::Op(o) if o == ";")
                || matches!(p, Tok::Word(w) if matches!(w.as_str(), "then" | "do" | "else" | "repeat"))
                || matches!(p, Tok::Comment(_));
            if value_end(p) {
                brk |= match t {
                    Tok::Word(w) => !is_keyword(w) || STMT_START.contains(&w.as_str()),
                    _ => false,
                };
            }
        }
        if matches!(t, Tok::Op(o) if o == ";") && prev.is_some() {
            continue; // `;` becomes a line break
        }
        if brk && !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
            line_start = true;
        }
        if closer {
            depth = (depth - 1).max(0);
        }
        if line_start {
            out.push_str(&"  ".repeat(depth as usize));
            line_start = false;
        } else if let Some(p) = prev {
            let ps = text(p);
            let tight_after = matches!(ps, "(" | "[" | "." | ":" | "#" | "{") || (prev_unary && matches!(ps, "-" | "~"));
            let tight_before = matches!(s, ")" | "]" | "," | ";" | "." | ":" | "}");
            let call = (s == "(" || s == "[") && ((value_end(p) && !is_w(p, "end")) || is_w(p, "function"));
            let must_space = (prev_unary && ps == "-" && s.starts_with('-')) || (ps == "[" && (s.starts_with('[') || s.starts_with('=')));
            if must_space || !(tight_after || tight_before || call) {
                out.push(' ');
            }
        }
        out.push_str(s);
        prev_unary = matches!(s, "-" | "~") && !prev.map_or(false, value_end);

        if matches!(t, Tok::Word(w) if matches!(w.as_str(), "function" | "if" | "do" | "repeat" | "else" | "elseif")) {
            depth += 1;
        }
        prev = Some(t);
    }
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod t {
    use super::*;

    #[test]
    fn tokens() {
        let t = tokenize("local x = 0x1F + 1e-3 -- hi\nprint([==[a]]b]==], 'q\\'')");
        assert!(t.contains(&Tok::Num("0x1F".into())));
        assert!(t.contains(&Tok::Num("1e-3".into())));
        assert!(t.contains(&Tok::Comment("-- hi".into())));
        assert!(t.contains(&Tok::Str("[==[a]]b]==]".into())));
        assert!(t.contains(&Tok::Str("'q\\''".into())));
    }

    #[test]
    fn minify_basic() {
        assert_eq!(minify("local a = 1 -- c\nlocal b = a .. 'x'\n"), "local a=1 local b=a..'x'");
        assert_eq!(minify("x = a - -b"), "x=a- -b");
        assert_eq!(minify("x = 1 .. 2"), "x=1 .. 2");
        assert_eq!(minify("if a ~= b then return end"), "if a~=b then return end");
        assert_eq!(minify("--[[ long\ncomment ]] print(1)"), "print(1)");
    }

    #[test]
    fn beautify_shape() {
        let b = beautify("local function f(a,b) if a then return b else return a end end print(f(1,2)) x=1;y=2");
        let want = "local function f(a, b)\n  if a then\n    return b\n  else\n    return a\n  end\nend\nprint(f(1, 2))\nx = 1\ny = 2\n";
        assert_eq!(b, want);
    }

    #[test]
    fn beautify_keeps_meaning() {
        // minifying the pretty text must give the same token stream as minifying the original
        let srcs = [
            "local t = {a=1,b={2,3},[\"k\"]=function(x) return x*2 end} for i,v in ipairs(t) do print(i,v) end",
            "while x do if y then break elseif z then goto done end end ::done:: repeat n=n-1 until n<0",
            "local s = [[multi\nline]] .. 'x' return -x, not y, #t, a.b.c:d(1)",
            "f{1,2} g'str' h[[x]] local a <const> = 5",
        ];
        for s in srcs {
            assert_eq!(minify(&beautify(s)), minify(s), "src: {s}");
        }
    }

    #[test]
    fn loops_indent() {
        let b = beautify("for i=1,3 do while true do x() end end");
        assert_eq!(b, "for i = 1, 3 do\n  while true do\n    x()\n  end\nend\n");
    }
}
