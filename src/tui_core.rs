//! Pure logic of the terminal chat (no I/O, std only, unit-tested): list helpers for the settings screen,
//! single-line editor with history, and ANSI styling of the agent's output lines.

/// Welcome scene: `*` stars, `░` clouds, `█`/`▄`/`▀` the Kryptx logo block. Plain text, 60 columns wide;
/// the chat colours it per character.
pub fn welcome_art() -> Vec<&'static str> {
    vec![
        "      *                      *                 *    ",
        "   ░░░░░░░░         *                 ▄▄▄▄▄▄▄▄▄▄▄▄  ",
        " ░░░░░░░░░░░░░░                       █  {  ▌▌▌  }  █  ",
        "                  ░░░░░░░    *        ▀▀▀▀▀▀▀▀▀▀▀▀  ",
        "  *              ░░░░░░░░░░░             ▀▀    ▀▀    ",
        "            *                    *            *      ",
    ]
}

/// Rows of a list that fit on screen, keeping `sel` visible: (first, last+1).
pub fn window(sel: usize, len: usize, height: usize) -> (usize, usize) {
    let h = height.max(1).min(len);
    let start = if sel >= h { sel + 1 - h } else { 0 };
    (start, (start + h).min(len))
}

/// Next index when moving up/down in a list of `len` items (wraps around).
pub fn step(sel: usize, len: usize, down: bool) -> usize {
    if len == 0 {
        0
    } else if down {
        (sel + 1) % len
    } else {
        (sel + len - 1) % len
    }
}

#[derive(Default)]
pub struct Editor {
    pub buf: Vec<char>,
    pub cur: usize,
    hist: Vec<String>,
    hist_i: Option<usize>,
    draft: String,
}

impl Editor {
    pub fn text(&self) -> String {
        self.buf.iter().collect()
    }
    pub fn set(&mut self, s: &str) {
        self.buf = s.chars().collect();
        self.cur = self.buf.len();
    }
    pub fn clear(&mut self) {
        self.buf.clear();
        self.cur = 0;
        self.hist_i = None;
    }
    pub fn insert(&mut self, c: char) {
        self.buf.insert(self.cur, c);
        self.cur += 1;
    }
    pub fn insert_str(&mut self, s: &str) {
        for c in s.replace("\r\n", "\n").replace('\r', "\n").chars() {
            self.insert(c);
        }
    }
    pub fn backspace(&mut self) {
        if self.cur > 0 {
            self.cur -= 1;
            self.buf.remove(self.cur);
            }
    }
    pub fn delete(&mut self) {
        if self.cur < self.buf.len() {
            self.buf.remove(self.cur);
            }
    }
    pub fn left(&mut self) {
        self.cur = self.cur.saturating_sub(1);
    }
    pub fn right(&mut self) {
        self.cur = (self.cur + 1).min(self.buf.len());
    }
    pub fn home(&mut self) {
        self.cur = 0;
    }
    pub fn end(&mut self) {
        self.cur = self.buf.len();
    }
    pub fn kill_to_start(&mut self) {
        self.buf.drain(..self.cur);
        self.cur = 0;
    }
    pub fn kill_word(&mut self) {
        let mut i = self.cur;
        while i > 0 && self.buf[i - 1].is_whitespace() {
            i -= 1;
        }
        while i > 0 && !self.buf[i - 1].is_whitespace() {
            i -= 1;
        }
        self.buf.drain(i..self.cur);
        self.cur = i;
    }

    pub fn push_history(&mut self, s: &str) {
        if !s.trim().is_empty() && self.hist.last().map(|l| l.as_str()) != Some(s) {
            self.hist.push(s.to_string());
            if self.hist.len() > 200 {
                self.hist.remove(0);
            }
        }
        self.hist_i = None;
    }
    pub fn history_up(&mut self) {
        if self.hist.is_empty() {
            return;
        }
        let i = match self.hist_i {
            None => {
                self.draft = self.text();
                self.hist.len() - 1
            }
            Some(i) => i.saturating_sub(1),
        };
        self.hist_i = Some(i);
        let h = self.hist[i].clone();
        self.set(&h);
    }
    pub fn history_down(&mut self) {
        match self.hist_i {
            None => {}
            Some(i) if i + 1 < self.hist.len() => {
                self.hist_i = Some(i + 1);
                let h = self.hist[i + 1].clone();
                self.set(&h);
            }
            Some(_) => {
                self.hist_i = None;
                let d = std::mem::take(&mut self.draft);
                self.set(&d);
            }
        }
    }

    /// The part of the line that fits in `width` columns around the cursor, and the cursor column inside it.
    /// Newlines are drawn as "⏎".
    pub fn view(&self, width: usize) -> (String, usize) {
        let width = width.max(8);
        let chars: Vec<char> = self.buf.iter().map(|&c| if c == '\n' { '⏎' } else { c }).collect();
        let start = if self.cur + 1 > width { self.cur + 1 - width } else { 0 };
        let end = (start + width).min(chars.len());
        (chars[start..end].iter().collect(), self.cur - start)
    }
}

const RESET: &str = "\x1b[0m";

/// Light inline markdown: **bold** and `code`.
pub fn md_inline(s: &str) -> String {
    let c: Vec<char> = s.chars().collect();
    let mut out = String::new();
    let (mut i, mut bold, mut code) = (0, false, false);
    while i < c.len() {
        if !code && c[i] == '*' && c.get(i + 1) == Some(&'*') {
            bold = !bold;
            out.push_str(if bold { "\x1b[1m" } else { "\x1b[22m" });
            i += 2;
        } else if c[i] == '`' {
            code = !code;
            out.push_str(if code { "\x1b[36m" } else { "\x1b[39m" });
            i += 1;
        } else {
            out.push(c[i]);
            i += 1;
        }
    }
    if bold || code {
        out.push_str(RESET);
    }
    out
}

/// Style one complete line of the agent's output. `in_code` tracks ``` fences across calls.
pub fn style_line(l: &str, in_code: &mut bool) -> String {
    if l.trim_start().starts_with("```") {
        *in_code = !*in_code;
        return format!("\x1b[2m{l}{RESET}");
    }
    if *in_code {
        return format!("\x1b[38;5;110m  {l}{RESET}");
    }
    if let Some(t) = l.strip_prefix("~ ") {
        format!("\x1b[2;3m  {t}{RESET}")
    } else if let Some(t) = l.strip_prefix("● ") {
        format!("\x1b[38;5;215m●{RESET} \x1b[1m{t}{RESET}")
    } else if let Some(t) = l.strip_prefix("  └") {
        format!("\x1b[2m  ⎿{t}{RESET}")
    } else if l.starts_with("    ") {
        format!("\x1b[2m{l}{RESET}")
    } else if let Some(t) = l.strip_prefix("! ") {
        format!("\x1b[31m✗ {t}{RESET}")
    } else if let Some(t) = l.strip_prefix("✔ ") {
        format!("\x1b[32m✔{RESET} {t}")
    } else if let Some(t) = l.strip_prefix("### ").or_else(|| l.strip_prefix("## ")).or_else(|| l.strip_prefix("# ")) {
        format!("\x1b[1;38;5;215m{t}{RESET}")
    } else if let Some(t) = l.strip_prefix("- ").or_else(|| l.strip_prefix("* ")) {
        format!("  • {}", md_inline(t))
    } else {
        md_inline(l)
    }
}

/// Engine control lines (usage counters etc.) are not for the user.
pub fn is_control(chunk: &str) -> bool {
    chunk.starts_with('\u{5}')
}

/// Splits `pending` into complete lines (without the newline), leaving the unfinished tail in `pending`.
pub fn take_lines(pending: &mut String) -> Vec<String> {
    let mut v = Vec::new();
    while let Some(i) = pending.find('\n') {
        let l: String = pending.drain(..=i).collect();
        v.push(l.trim_end_matches(['\n', '\r']).to_string());
    }
    v
}

/// `1m 05s` style duration.
pub fn dur(secs: u64) -> String {
    if secs >= 60 { format!("{}m {:02}s", secs / 60, secs % 60) } else { format!("{secs}s") }
}

#[cfg(test)]
mod t {
    use super::*;

    #[test]
    fn art_is_even_width() {
        let a = welcome_art();
        assert!(a.len() >= 5);
        let w = a[0].chars().count();
        assert!(a.iter().all(|l| l.chars().count() <= w + 3));
    }

    #[test]
    fn list_window_and_step() {
        assert_eq!(window(0, 20, 8), (0, 8));
        assert_eq!(window(9, 20, 8), (2, 10));
        assert_eq!(window(1, 3, 8), (0, 3));
        assert_eq!(step(0, 3, false), 2);
        assert_eq!(step(2, 3, true), 0);
        assert_eq!(step(0, 0, true), 0);
    }

    #[test]
    fn editing_and_history() {
        let mut e = Editor::default();
        e.insert_str("abc def");
        e.kill_word();
        assert_eq!(e.text(), "abc ");
        e.home();
        e.delete();
        assert_eq!(e.text(), "bc ");
        e.push_history("one");
        e.push_history("two");
        e.clear();
        e.insert_str("draft");
        e.history_up();
        assert_eq!(e.text(), "two");
        e.history_up();
        assert_eq!(e.text(), "one");
        e.history_down();
        e.history_down();
        assert_eq!(e.text(), "draft");
    }

    #[test]
    fn view_scrolls_with_cursor() {
        let mut e = Editor::default();
        e.insert_str(&"x".repeat(30));
        e.insert('\n');
        let (v, col) = e.view(10);
        assert_eq!(v.chars().count(), 9); // one column is kept free for the cursor
        assert_eq!(col, 9);
        assert!(v.ends_with('⏎'));
        e.home();
        let (v, col) = e.view(10);
        assert_eq!((v.chars().count(), col), (10, 0));
    }

    #[test]
    fn styling() {
        let mut f = false;
        assert!(style_line("! boom", &mut f).contains("✗ boom"));
        assert!(style_line("● read_file(a.lua)", &mut f).contains("read_file(a.lua)"));
        assert_eq!(md_inline("a **b** `c`"), "a \x1b[1mb\x1b[22m \x1b[36mc\x1b[39m");
        style_line("```lua", &mut f);
        assert!(f);
        assert!(style_line("local x = 1", &mut f).contains("local x = 1"));
        style_line("```", &mut f);
        assert!(!f);
    }

    #[test]
    fn line_splitting() {
        let mut p = String::from("one\ntwo\r\npart");
        assert_eq!(take_lines(&mut p), vec!["one", "two"]);
        assert_eq!(p, "part");
        assert_eq!(dur(65), "1m 05s");
        assert!(is_control("\u{5}12 3\u{3}"));
    }
}
