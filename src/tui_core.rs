//! Pure logic of the terminal chat (no I/O, std only, unit-tested): slash-command menu,
//! single-line editor with history, and ANSI styling of the agent's output lines.

/// (name, description, takes arguments)
pub const COMMANDS: &[(&str, &str, bool)] = &[
    ("/help", "Show all commands and keys", false),
    ("/model", "Show or set the model  (/model <id>)", true),
    ("/models", "Model and key profiles from your JSON file  (/models, /models use <n>, /models import <file>)", true),
    ("/provider", "Switch provider preset  (nvidia, groq, openrouter, openai, ollama, lmstudio)", true),
    ("/key", "Set the API key for the current provider  (/key <key>)", true),
    ("/dir", "Change the project folder  (/dir <path>)", true),
    ("/files", "List files in the project folder", false),
    ("/open", "Attach a file to the next message  (/open <path>)", true),
    ("/new", "Start a new chat", false),
    ("/resume", "Continue a saved chat  (/resume, /resume <n>)", true),
    ("/clear", "Clear the screen", false),
    ("/yolo", "Toggle: agent may run commands anywhere (off = project folder only)", false),
    ("/thinking", "Toggle short thought lines", false),
    ("/status", "Model, folder, mode and runtime", false),
    ("/inspect", "Analyse a file: type, hashes, structure  (/inspect <file>)", true),
    ("/deobf", "Deobfuscate a Lua file with the built-in engine  (/deobf <file>)", true),
    ("/strings", "Printable strings of a file  (/strings <file>)", true),
    ("/apk", "APK report: manifest, permissions, DEX, native libs  (/apk <file>)", true),
    ("/elf", "Native .so report  (/elf <file>)", true),
    ("/secrets", "URLs, keys and tokens in a file  (/secrets <file>)", true),
    ("/full", "Full pipeline report  (/full <file>)", true),
    ("/export", "Save this chat as Markdown in the project folder", false),
    ("/skills", "Skills: list, install <url|path>, remove <name>", true),
    ("/plugin", "Plugins: list, install <github-user/repo|url|zip|folder>, info <name>, remove <name>", true),
    ("/mcp", "MCP servers: list, tools, add <name> <command> [args], remove <name>", true),
    ("/hooks", "Show active hooks, or  /hooks example", true),
    ("/memory", "Show the KRYPTX.md memory files  (/memory edit-hint)", true),
    ("/init", "Let the agent write KRYPTX.md for this project", false),
    ("/trust", "Trust this project's hooks and MCP servers", false),
    ("/exit", "Quit", false),
];

/// Menu entry: (name, description, takes arguments).
pub type Entry = (String, String, bool);

/// Commands (built-in plus the user's custom ones in `extra`) whose name starts with the typed word
/// (`typed` includes the leading slash).
pub fn matching(typed: &str, extra: &[Entry]) -> Vec<Entry> {
    let t = typed.to_lowercase();
    COMMANDS.iter().map(|(n, d, a)| (n.to_string(), d.to_string(), *a)).chain(extra.iter().cloned()).filter(|(n, _, _)| n.starts_with(&t)).collect()
}

#[derive(Default)]
pub struct Editor {
    /// custom slash commands (from ~/.kryptx/commands, plugins, the project) shown in the menu
    pub extra: Vec<Entry>,
    pub buf: Vec<char>,
    pub cur: usize,
    pub sel: usize,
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
        self.sel = 0;
    }
    pub fn clear(&mut self) {
        self.buf.clear();
        self.cur = 0;
        self.sel = 0;
        self.hist_i = None;
    }
    pub fn insert(&mut self, c: char) {
        self.buf.insert(self.cur, c);
        self.cur += 1;
        self.sel = 0;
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
            self.sel = 0;
        }
    }
    pub fn delete(&mut self) {
        if self.cur < self.buf.len() {
            self.buf.remove(self.cur);
            self.sel = 0;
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
        self.sel = 0;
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
        self.sel = 0;
    }

    /// Slash-command menu is open while the line is just "/word" (no space yet).
    pub fn menu(&self) -> Vec<Entry> {
        let t = self.text();
        if t.starts_with('/') && !t.contains(' ') && !t.contains('\n') {
            matching(&t, &self.extra)
        } else {
            Vec::new()
        }
    }
    pub fn menu_move(&mut self, down: bool) {
        let n = self.menu().len();
        if n == 0 {
            return;
        }
        self.sel = if down { (self.sel + 1) % n } else { (self.sel + n - 1) % n };
    }
    /// Fills in the highlighted command (plus a space when it takes arguments). Returns it when it needs no arguments.
    pub fn accept_menu(&mut self) -> Option<String> {
        let m = self.menu();
        let (name, _, args) = m.get(self.sel.min(m.len().saturating_sub(1)))?.clone();
        self.set(&if args { format!("{name} ") } else { name.clone() });
        if args { None } else { Some(name) }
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
    } else if l.starts_with("  └") || l.starts_with("    ") {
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
    fn menu_filters_and_completes() {
        let mut e = Editor::default();
        e.insert_str("/mo");
        let names: Vec<String> = e.menu().into_iter().map(|m| m.0).collect();
        assert_eq!(names, vec!["/model".to_string(), "/models".to_string()]);
        e.menu_move(true);
        assert_eq!(e.accept_menu(), None);
        assert_eq!(e.text(), "/models ");
        assert!(e.menu().is_empty());
        e.set("/cl");
        assert_eq!(e.accept_menu(), Some("/clear".to_string()));
        e.set("hello");
        assert!(e.menu().is_empty());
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
