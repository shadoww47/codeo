//! Rich text for the chat: light Markdown and Lua/Python syntax colours (egui LayoutJob).

use super::Pal;
use egui::{text::LayoutJob, Color32, FontFamily, FontId, TextFormat};

fn fmt(size: f32, color: Color32, mono: bool) -> TextFormat {
    TextFormat {
        font_id: FontId::new(size, if mono { FontFamily::Monospace } else { FontFamily::Proportional }),
        color,
        ..Default::default()
    }
}

fn flush(job: &mut LayoutJob, buf: &mut String, bold: bool, code: bool, size: f32, p: Pal, base: Color32) {
    if buf.is_empty() {
        return;
    }
    let mut f = if code { fmt(size - 1.0, p.gold, true) } else { fmt(size, if bold { Color32::WHITE } else { base }, false) };
    if code {
        f.background = p.card;
    }
    if bold {
        f.underline = egui::Stroke::NONE;
    }
    job.append(buf, 0.0, f);
    buf.clear();
}

/// **bold** and `code` inside one line.
fn inline(job: &mut LayoutJob, s: &str, size: f32, p: Pal, base: Color32) {
    let (mut bold, mut code, mut buf) = (false, false, String::new());
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '`' {
            flush(job, &mut buf, bold, code, size, p, base);
            code = !code;
            i += 1;
        } else if !code && chars[i] == '*' && chars.get(i + 1) == Some(&'*') {
            flush(job, &mut buf, bold, code, size, p, base);
            bold = !bold;
            i += 2;
        } else {
            buf.push(chars[i]);
            i += 1;
        }
    }
    flush(job, &mut buf, bold, code, size, p, base);
}

/// Light Markdown: headings, bullets, numbered lists, **bold**, `code`.
pub fn markdown(lines: &[&str], fs: f32, p: Pal) -> LayoutJob {
    let mut job = LayoutJob::default();
    for (n, l) in lines.iter().enumerate() {
        let t = l.trim_end();
        if n > 0 {
            job.append("\n", 0.0, fmt(fs, p.cream, false));
        }
        let trimmed = t.trim_start();
        if let Some(h) = trimmed.strip_prefix("### ").or_else(|| trimmed.strip_prefix("## ")).or_else(|| trimmed.strip_prefix("# ")) {
            job.append(&h.replace("**", ""), 0.0, fmt(fs + 3.0, p.accent, false));
        } else if let Some(b) = trimmed.strip_prefix("- ").or_else(|| trimmed.strip_prefix("* ")) {
            job.append("  •  ", 0.0, fmt(fs, p.accent, false));
            inline(&mut job, b, fs, p, p.cream);
        } else {
            inline(&mut job, t, fs, p, p.cream);
        }
    }
    job
}

const KW: &[&str] = &[
    "and", "break", "do", "else", "elseif", "end", "false", "for", "function", "goto", "if", "in", "local", "nil", "not", "or", "repeat", "return", "then", "true", "until", "while", "def", "class",
    "import", "from", "as", "with", "try", "except", "finally", "lambda", "pass", "None", "True", "False", "is", "raise", "yield", "async", "await", "continue", "global",
];

/// Syntax colours for Lua / Python / similar code.
pub fn highlight(code: &str, lang: &str, fs: f32, p: Pal) -> LayoutJob {
    let hash_comment = matches!(lang.to_lowercase().as_str(), "py" | "python" | "sh" | "bash" | "toml" | "yaml");
    let mut job = LayoutJob::default();
    let size = fs - 1.0;
    for (ln, line) in code.split('\n').enumerate() {
        if ln > 0 {
            job.append("\n", 0.0, fmt(size, p.cream, true));
        }
        let c: Vec<char> = line.chars().collect();
        let mut i = 0;
        while i < c.len() {
            let ch = c[i];
            let start = i;
            let (color, end) = if (ch == '-' && c.get(i + 1) == Some(&'-')) || (hash_comment && ch == '#') {
                (p.dim, c.len())
            } else if ch == '"' || ch == '\'' {
                let mut j = i + 1;
                while j < c.len() && c[j] != ch {
                    if c[j] == '\\' {
                        j += 1;
                    }
                    j += 1;
                }
                (p.green, (j + 1).min(c.len()))
            } else if ch.is_ascii_digit() {
                let mut j = i;
                while j < c.len() && (c[j].is_ascii_alphanumeric() || c[j] == '.') {
                    j += 1;
                }
                (p.gold, j)
            } else if ch.is_alphabetic() || ch == '_' {
                let mut j = i;
                while j < c.len() && (c[j].is_alphanumeric() || c[j] == '_') {
                    j += 1;
                }
                let w: String = c[i..j].iter().collect();
                (if KW.contains(&w.as_str()) { p.accent } else { p.cream }, j)
            } else {
                (p.dim, i + 1)
            };
            let s: String = c[start..end].iter().collect();
            job.append(&s, 0.0, fmt(size, color, true));
            i = end.max(start + 1);
        }
    }
    job
}

#[cfg(test)]
mod t {
    use super::*;
    fn pal() -> Pal {
        let c = Color32::WHITE;
        Pal { bg: c, panel: c, card: c, accent: c, gold: c, cream: c, dim: c, red: c, green: c }
    }
    #[test]
    fn highlight_keeps_text() {
        let src = "local x = \"a\\\"b\" -- c\nfor i=1,10 do print(0x1F) end";
        assert_eq!(highlight(src, "lua", 13.0, pal()).text, src);
        assert_eq!(highlight("x = 'it' # c", "python", 13.0, pal()).text, "x = 'it' # c");
        assert_eq!(highlight("\"unterminated", "", 13.0, pal()).text, "\"unterminated");
    }
    #[test]
    fn markdown_strips_markers() {
        let j = markdown(&["# Title", "- a **b** `c`", "plain"], 13.0, pal());
        assert_eq!(j.text, "Title\n  •  a b c\nplain");
    }
}
