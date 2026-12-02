//! Tiny per-line syntax classifier for the code viewer (Lua, smali, generic). std-only, stateless.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    Plain,
    Keyword,
    Str,
    Comment,
    Num,
    Ident2, // types / registers / directives
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Lua,
    Smali,
    Plain,
}

impl Lang {
    pub fn from_path(p: &str) -> Lang {
        let l = p.to_lowercase();
        if l.ends_with(".lua") || l.ends_with(".luau") || l.ends_with(".txt") && l.contains("lua") {
            Lang::Lua
        } else if l.ends_with(".smali") {
            Lang::Smali
        } else {
            Lang::Plain
        }
    }
}

const LUA_KW: &[&str] = &[
    "and", "break", "do", "else", "elseif", "end", "false", "for", "function", "goto", "if", "in", "local", "nil", "not", "or", "repeat", "return", "then", "true", "until", "while",
];

fn word_end(c: &[char], mut i: usize) -> usize {
    while i < c.len() && (c[i].is_alphanumeric() || c[i] == '_') {
        i += 1;
    }
    i
}

/// Classify one line. Returns (text, class) segments that concatenate back to `line`.
pub fn spans(line: &str, lang: Lang) -> Vec<(String, Class)> {
    let c: Vec<char> = line.chars().collect();
    let mut out: Vec<(String, Class)> = Vec::new();
    let mut push = |s: String, k: Class| {
        if s.is_empty() {
            return;
        }
        if let Some(last) = out.last_mut() {
            if last.1 == k {
                last.0.push_str(&s);
                return;
            }
        }
        out.push((s, k));
    };
    let mut i = 0;
    while i < c.len() {
        let ch = c[i];
        match lang {
            Lang::Plain => {
                push(c[i..].iter().collect(), Class::Plain);
                break;
            }
            _ => {}
        }
        // comments
        if (lang == Lang::Lua && ch == '-' && c.get(i + 1) == Some(&'-')) || (lang == Lang::Smali && ch == '#') {
            push(c[i..].iter().collect(), Class::Comment);
            break;
        }
        // strings
        if ch == '"' || (ch == '\'' && lang == Lang::Lua) {
            let mut j = i + 1;
            while j < c.len() && c[j] != ch {
                if c[j] == '\\' {
                    j += 1;
                }
                j += 1;
            }
            let end = (j + 1).min(c.len());
            push(c[i..end].iter().collect(), Class::Str);
            i = end;
            continue;
        }
        if ch.is_ascii_digit() {
            let mut j = i;
            while j < c.len() && (c[j].is_ascii_alphanumeric() || c[j] == '.') {
                j += 1;
            }
            push(c[i..j].iter().collect(), Class::Num);
            i = j;
            continue;
        }
        if ch.is_alphabetic() || ch == '_' || (lang == Lang::Smali && (ch == '.' || ch == '-')) {
            let j = word_end(&c, i + 1);
            let w: String = c[i..j].iter().collect();
            let k = match lang {
                Lang::Lua if LUA_KW.contains(&w.as_str()) => Class::Keyword,
                Lang::Smali if w.starts_with('.') => Class::Ident2,
                Lang::Smali if w.starts_with("invoke") || w.starts_with("move") || w.starts_with("const") || w.starts_with("return") || w.starts_with("if-") || w.starts_with("goto") || w.starts_with("new-") || w.starts_with("iget") || w.starts_with("iput") || w.starts_with("sget") || w.starts_with("sput") || w == "nop" => Class::Keyword,
                Lang::Smali if (w.starts_with('v') || w.starts_with('p')) && w.len() <= 3 && w[1..].chars().all(|d| d.is_ascii_digit()) && w.len() > 1 => Class::Ident2,
                Lang::Smali if ch == 'L' => {
                    // class descriptor Lcom/foo/Bar;
                    let mut e = i;
                    while e < c.len() && c[e] != ';' && !c[e].is_whitespace() {
                        e += 1;
                    }
                    let e = if e < c.len() && c[e] == ';' { e + 1 } else { e };
                    push(c[i..e].iter().collect(), Class::Ident2);
                    i = e;
                    continue;
                }
                _ => Class::Plain,
            };
            push(w, k);
            i = j;
            continue;
        }
        push(ch.to_string(), Class::Plain);
        i += 1;
    }
    out
}

#[cfg(test)]
mod t {
    use super::*;
    fn joined(v: &[(String, Class)]) -> String {
        v.iter().map(|(s, _)| s.as_str()).collect()
    }
    #[test]
    fn lua_line() {
        let l = "local x = \"hi\" -- note";
        let s = spans(l, Lang::Lua);
        assert_eq!(joined(&s), l);
        assert!(s.iter().any(|(t, k)| t == "local" && *k == Class::Keyword));
        assert!(s.iter().any(|(t, k)| t == "\"hi\"" && *k == Class::Str));
        assert!(s.iter().any(|(t, k)| t.starts_with("-- note") && *k == Class::Comment));
        assert_eq!(joined(&spans("x = 0x1F + 3.5", Lang::Lua)), "x = 0x1F + 3.5");
    }
    #[test]
    fn smali_line() {
        let l = "    invoke-virtual {v0, p1}, Ljava/lang/String;->length()I";
        let s = spans(l, Lang::Smali);
        assert_eq!(joined(&s), l);
        assert!(s.iter().any(|(t, k)| t.starts_with("invoke") && *k == Class::Keyword));
        assert!(s.iter().any(|(t, k)| t == "v0" && *k == Class::Ident2));
        assert!(s.iter().any(|(t, k)| t == "Ljava/lang/String;" && *k == Class::Ident2));
    }
    #[test]
    fn plain_and_unterminated() {
        assert_eq!(spans("anything", Lang::Plain), vec![("anything".to_string(), Class::Plain)]);
        let s = spans("print(\"abc", Lang::Lua);
        assert_eq!(joined(&s), "print(\"abc");
        assert_eq!(Lang::from_path("a/b/x.LUA") == Lang::Lua, true);
    }
}
