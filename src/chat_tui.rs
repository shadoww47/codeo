//! Claude Code-style chat for the terminal (Windows, Linux, macOS): a boxed prompt, streamed agent steps,
//! per-action permission prompts, the current folder as the project, and a settings screen (Ctrl+K).
//! Not part of the Android build (there the app talks to Termux instead).

use crate::config::{self, Config};
use crate::tui_core::{self as core, Editor};
use crate::{ai_bridge, chat_ext, chats, cli, ext, mcp, plugins, profiles};
use crossterm::event::{self, DisableBracketedPaste, EnableBracketedPaste, Event, KeyCode, KeyEventKind, KeyModifiers};
use crossterm::terminal;
use std::io::{self, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Mutex};
use std::time::{Duration, Instant};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const ORANGE: &str = "\x1b[38;2;239;92;44m";
const DIM: &str = "\x1b[2m";
const RST: &str = "\x1b[0m";

/// Raw terminal mode for the whole session; restored on drop (also on panic or early return).
struct Raw;
impl Raw {
    fn on() -> Result<Raw, String> {
        terminal::enable_raw_mode().map_err(|e| format!("this terminal cannot be used for chat: {e}"))?;
        let _ = crossterm::execute!(io::stdout(), EnableBracketedPaste);
        Ok(Raw)
    }
}
impl Drop for Raw {
    fn drop(&mut self) {
        let _ = crossterm::execute!(io::stdout(), DisableBracketedPaste);
        let _ = terminal::disable_raw_mode();
        let _ = io::stdout().write_all(b"\x1b[0m\r\n");
        let _ = io::stdout().flush();
    }
}

fn w(s: &str) {
    let mut o = io::stdout().lock();
    let _ = o.write_all(s.as_bytes());
    let _ = o.flush();
}

/// Prints text line by line (raw mode needs explicit carriage returns).
fn say(text: &str) {
    let mut s = String::new();
    for l in text.lines() {
        s.push_str(l);
        s.push_str("\r\n");
    }
    if text.is_empty() {
        s.push_str("\r\n");
    }
    w(&s);
}

fn cols() -> usize {
    terminal::size().map(|(c, _)| c as usize).unwrap_or(80).max(24)
}

fn pad(s: &str, n: usize) -> String {
    let len = s.chars().count();
    format!("{s}{}", " ".repeat(n.saturating_sub(len)))
}

struct App {
    cfg: Config,
    dir: PathBuf,
    id: String,
    title: String,
    lines: Vec<chats::SavedLine>,
    files: Vec<PathBuf>,
    ed: Editor,
    armed: Option<Instant>,
}

fn classify(l: &str) -> u8 {
    if l.starts_with("~ ") {
        8
    } else if l.starts_with("● ") {
        2
    } else if l.starts_with("  └") || l.starts_with("    ") {
        3
    } else if l.starts_with("! ") {
        6
    } else {
        1
    }
}

fn home_short(p: &Path) -> String {
    let s = p.display().to_string();
    match std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
        Some(h) => {
            let h = h.to_string_lossy().into_owned();
            if !h.is_empty() && s.starts_with(&h) { format!("~{}", &s[h.len()..]) } else { s }
        }
        None => s,
    }
}

fn needs_key(cfg: &Config) -> bool {
    cfg.api_key.is_empty() && !["ollama", "lmstudio", "llamacpp"].contains(&cfg.provider.as_str())
}


fn perm_label(p: &str) -> &'static str {
    match p {
        "yolo" => "YOLO: no questions, commands anywhere",
        "auto" => "auto-run inside this folder",
        _ => "ask before every action",
    }
}

fn next_perm(p: &str) -> &'static str {
    match p {
        "ask" => "auto",
        "auto" => "yolo",
        _ => "ask",
    }
}

fn reset_ask() {
    let d = ai_bridge::ask_dir();
    for f in ["request.json", "answer", "always.txt"] {
        let _ = std::fs::remove_file(d.join(f));
    }
}

impl App {
    fn header(&self) {
        let inner = cols().min(66) - 2;
        let rows = [
            format!(" ✻ Kryptx v{VERSION}"),
            format!("   {} · {}", self.cfg.provider, crate::util::short(&self.cfg.model, 40)),
            format!("   {}", crate::util::short(&home_short(&self.dir), inner.saturating_sub(4))),
        ];
        let mut s = format!("{ORANGE}╭{}╮{RST}\r\n", "─".repeat(inner));
        for (i, r) in rows.iter().enumerate() {
            let body = pad(r, inner);
            s += &format!("{ORANGE}│{RST}{}{ORANGE}│{RST}\r\n", if i == 0 { format!("\x1b[1m{body}{RST}") } else { format!("{DIM}{body}{RST}") });
        }
        s += &format!("{ORANGE}╰{}╯{RST}\r\n", "─".repeat(inner));
        s += &format!("{DIM} Just type what you want done · Ctrl+K settings · Shift+Tab permissions · Esc stops the agent{RST}\r\n");
        if ext::project_needs_trust(&self.dir) && !ext::is_trusted(&config::data_dir(), &self.dir) {
            s += &format!("\x1b[33m This project has hooks or MCP servers: they stay off until you trust it (Ctrl+K > Hooks & memory){RST}\r\n");
        }
        if needs_key(&self.cfg) {
            s += &format!("\x1b[33m No API key yet: press Ctrl+K > Model & provider{RST}\r\n");
        }
        w(&s);
    }

    fn status(&self) -> String {
        format!("⏵⏵ {} · {} · Ctrl+K settings · Shift+Tab mode", perm_label(&self.cfg.perm), crate::util::short(&self.cfg.model, 30))
    }

    fn persist(&self) {
        if self.lines.is_empty() {
            return;
        }
        chats::save(&chats::Chat { id: self.id.clone(), title: self.title.clone(), updated: chats::now(), lines: self.lines.clone() });
    }

    fn record(&mut self, k: u8, t: &str) {
        self.lines.push(chats::SavedLine { k, t: t.to_string() });
        if self.lines.len() > 3000 {
            self.lines.drain(..500);
        }
    }

    fn new_chat(&mut self) {
        self.persist();
        self.id = chats::new_id();
        self.title.clear();
        self.lines.clear();
        self.files.clear();
        reset_ask();
    }

    fn resolve(&self, p: &str) -> PathBuf {
        let p = PathBuf::from(p.trim().trim_matches('"'));
        if p.is_absolute() { p } else { self.dir.join(p) }
    }
}

/// Text from the system clipboard (Ctrl+V / Shift+Insert). Windows consoles do not send pasted text as one
/// event, so the chat reads the clipboard itself with the tools every system has.
fn clipboard() -> Option<String> {
    use std::process::{Command, Stdio};
    let run = |prog: &str, args: &[&str]| -> Option<String> {
        let mut c = Command::new(prog);
        c.args(args).stdin(Stdio::null()).stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            c.creation_flags(0x0800_0000); // no console window
        }
        let o = c.output().ok()?;
        if !o.status.success() {
            return None;
        }
        Some(String::from_utf8_lossy(&o.stdout).into_owned())
    };
    let t = if cfg!(windows) {
        run("powershell", &["-NoProfile", "-NonInteractive", "-Command", "[Console]::OutputEncoding=[Text.Encoding]::UTF8; Get-Clipboard -Raw"])
    } else if cfg!(target_os = "macos") {
        run("pbpaste", &[])
    } else {
        run("wl-paste", &["--no-newline"]).or_else(|| run("xclip", &["-selection", "clipboard", "-o"])).or_else(|| run("xsel", &["--clipboard", "--output"]))
    }?;
    let t = t.trim_start_matches('\u{feff}').replace("\r\n", "\n").replace('\r', "\n");
    let t = t.trim_end_matches('\n').to_string();
    if t.is_empty() { None } else { Some(t) }
}

fn is_paste_key(k: &event::KeyEvent) -> bool {
    (k.code == KeyCode::Char('v') && k.modifiers.contains(KeyModifiers::CONTROL)) || (k.code == KeyCode::Insert && k.modifiers.contains(KeyModifiers::SHIFT))
}

// ---------------------------------------------------------------- prompt (boxed, like Claude Code)

fn draw_prompt(ed: &Editor, status: &str, first: bool) {
    let width = cols().saturating_sub(2).clamp(20, 120);
    let (view, col) = ed.view(width - 6);
    let bar = "─".repeat(width - 2);
    let mut s = String::from(if first { "\r\x1b[J" } else { "\x1b[1A\r\x1b[J" });
    s += &format!("{DIM}╭{bar}╮{RST}\r\n");
    s += &format!("{DIM}│{RST} {ORANGE}❯{RST} {}{}{DIM}│{RST}\r\n", view, " ".repeat((width - 6).saturating_sub(view.chars().count())) + " ");
    s += &format!("{DIM}╰{bar}╯{RST}\r\n");
    s += &format!("{DIM} {}{RST}", crate::util::short(status, width.saturating_sub(2)));
    s += "\x1b[2A";
    s += &format!("\r\x1b[{}C", 4 + col);
    w(&s);
}

enum Got {
    Line(String),
    Exit,
    Settings,
    CyclePerm,
}

fn read_line(ed: &mut Editor, armed: &mut Option<Instant>, status: &str, keep: bool, boxed: bool) -> Got {
    if !keep {
        ed.clear();
    }
    draw_prompt(ed, status, !boxed);
    loop {
        let ev = match event::read() {
            Ok(e) => e,
            Err(_) => return Got::Exit,
        };
        match ev {
            Event::Paste(s) => ed.insert_str(&s),
            Event::Resize(..) => {}
            Event::Key(k) if k.kind != KeyEventKind::Release => {
                let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
                let newline_mod = k.modifiers.intersects(KeyModifiers::ALT | KeyModifiers::SHIFT);
                // pasted text arrives as fast key events on Windows: an Enter followed at once by more input is part of the paste
                let in_burst = k.code == KeyCode::Enter && event::poll(Duration::from_millis(8)).unwrap_or(false);
                if is_paste_key(&k) {
                    if let Some(t) = clipboard() {
                        ed.insert_str(&t);
                    }
                    draw_prompt(ed, status, false);
                    continue;
                }
                match k.code {
                    KeyCode::Char('c') if ctrl => {
                        if !ed.buf.is_empty() {
                            ed.clear();
                            *armed = None;
                        } else if armed.map_or(false, |t| t.elapsed() < Duration::from_secs(2)) {
                            return Got::Exit;
                        } else {
                            *armed = Some(Instant::now());
                            w(&format!("\x1b[1A\r\x1b[J{DIM}(press Ctrl+C again to quit){RST}\r\n"));
                            draw_prompt(ed, status, true);
                            continue;
                        }
                    }
                    KeyCode::Char('d') if ctrl && ed.buf.is_empty() => return Got::Exit,
                    KeyCode::Char('k') if ctrl => return Got::Settings,
                    KeyCode::F(2) => return Got::Settings,
                    KeyCode::BackTab => return Got::CyclePerm,
                    KeyCode::Tab if k.modifiers.contains(KeyModifiers::SHIFT) => return Got::CyclePerm,
                    KeyCode::Char('a') if ctrl => ed.home(),
                    KeyCode::Char('e') if ctrl => ed.end(),
                    KeyCode::Char('u') if ctrl => ed.kill_to_start(),
                    KeyCode::Char('w') if ctrl => ed.kill_word(),
                    KeyCode::Char('l') if ctrl => w("\x1b[2J\x1b[H"),
                    KeyCode::Char('?') if ed.buf.is_empty() => return Got::Settings,
                    KeyCode::Char(c) if !ctrl && !k.modifiers.contains(KeyModifiers::ALT) => ed.insert(c),
                    KeyCode::Enter => {
                        if newline_mod || in_burst {
                            ed.insert('\n');
                        } else if ed.buf.last() == Some(&'\\') {
                            ed.buf.pop();
                            ed.cur = ed.buf.len();
                            ed.insert('\n');
                        } else {
                            return Got::Line(ed.text());
                        }
                    }
                    KeyCode::Backspace => ed.backspace(),
                    KeyCode::Delete => ed.delete(),
                    KeyCode::Left => ed.left(),
                    KeyCode::Right => ed.right(),
                    KeyCode::Home => ed.home(),
                    KeyCode::End => ed.end(),
                    KeyCode::Up => ed.history_up(),
                    KeyCode::Down => ed.history_down(),
                    KeyCode::Esc => ed.clear(),
                    _ => {}
                }
            }
            _ => {}
        }
        draw_prompt(ed, status, false);
    }
}

// ---------------------------------------------------------------- agent turn

fn spinner(frame: usize, start: Instant, stopping: bool) {
    const F: [&str; 6] = ["✻", "✺", "✹", "✸", "✷", "✶"];
    let label = if stopping { "Stopping…".to_string() } else { format!("Working… ({} · esc to stop)", core::dur(start.elapsed().as_secs())) };
    w(&format!("\r\x1b[2K{ORANGE}{}{RST} {DIM}{label}{RST}", F[frame % F.len()]));
}

fn show_line(app: &mut App, l: &str, in_code: &mut bool) {
    if l.trim().is_empty() && app.lines.last().map_or(true, |p| p.t.trim().is_empty()) {
        return; // collapse blank runs
    }
    w(&format!("\r\x1b[2K{}\r\n", core::style_line(l, in_code)));
    app.record(classify(l), l);
}

/// A pending permission request from the engine: (tool, what, raw file text).
fn read_request() -> Option<(String, String, String)> {
    let raw = std::fs::read_to_string(ai_bridge::ask_dir().join("request.json")).ok()?;
    let v: serde_json::Value = serde_json::from_str(&raw).ok()?;
    Some((v.get("tool")?.as_str()?.to_string(), v.get("what").and_then(|x| x.as_str()).unwrap_or("").to_string(), raw))
}

fn tool_title(tool: &str) -> &'static str {
    match tool {
        "sh" => "run this command",
        "write_file" => "write this file",
        "run_python" => "run this Python script",
        "install" => "install this package",
        "download" => "download this",
        "unzip" => "unpack this archive",
        "export" => "copy this to the output folder",
        "setup" => "change your Kryptx setup",
        "mcp" => "call this MCP tool",
        "plugin_tool" => "run this plugin tool",
        _ => "do this",
    }
}

fn answer_request(v: &str) {
    let _ = std::fs::write(ai_bridge::ask_dir().join("answer"), v);
}

fn run_turn(app: &mut App, text: &str) {
    if needs_key(&app.cfg) {
        say(&format!("\x1b[31m✗ no API key for {}: press Ctrl+K > Model & provider{RST}", app.cfg.provider));
        return;
    }
    if app.title.is_empty() {
        app.title = crate::util::short(text.lines().next().unwrap_or(""), 48);
    }
    app.record(0, text);
    let files: Vec<PathBuf> = std::mem::take(&mut app.files);
    let (tx, rx) = mpsc::channel::<String>();
    let tx = Mutex::new(tx);
    let (cfg, session, dir, prompt) = (app.cfg.clone(), chats::session_path(&app.id), app.dir.clone(), text.to_string());
    let _ = std::fs::remove_file(ai_bridge::ask_dir().join("request.json"));
    let _ = std::fs::remove_file(ai_bridge::ask_dir().join("answer"));
    let handle = std::thread::spawn(move || {
        ai_bridge::run_in_project(&cfg, &prompt, &files, &session, &dir, move |c| {
            if let Ok(t) = tx.lock() {
                let _ = t.send(c);
            }
        })
    });
    let (start, mut frame, mut stopping) = (Instant::now(), 0usize, false);
    let (mut pending, mut in_code) = (String::new(), false);
    let (mut awaiting, mut last_raw): (bool, Option<String>) = (false, None);
    loop {
        while let Ok(c) = rx.try_recv() {
            if core::is_control(&c) {
                continue;
            }
            pending.push_str(&c);
            for l in core::take_lines(&mut pending) {
                show_line(app, &l, &mut in_code);
            }
        }
        if handle.is_finished() {
            while let Ok(c) = rx.try_recv() {
                if !core::is_control(&c) {
                    pending.push_str(&c);
                }
            }
            break;
        }
        match read_request() {
            Some((tool, what, raw)) if !awaiting && last_raw.as_deref() != Some(raw.as_str()) => {
                let always = if tool == "setup" { String::new() } else { format!("   {ORANGE}[a]{RST} yes, don't ask again for {tool}") };
                w(&format!(
                    "\r\x1b[2K{ORANGE}╭─{RST} \x1b[1mAllow Kryptx to {}?{RST}\r\n{ORANGE}│{RST}  {}\r\n{ORANGE}╰─{RST} {ORANGE}[y]{RST} yes{always}   {ORANGE}[n]{RST} no (Esc)\r\n",
                    tool_title(&tool),
                    crate::util::short(&what.replace('\n', " ⏎ "), cols().saturating_sub(6))
                ));
                awaiting = true;
                last_raw = Some(raw);
            }
            None => last_raw = None,
            _ => {}
        }
        if !awaiting {
            spinner(frame, start, stopping);
            frame += 1;
        }
        if event::poll(Duration::from_millis(if awaiting { 60 } else { 90 })).unwrap_or(false) {
            if let Ok(Event::Key(k)) = event::read() {
                if k.kind == KeyEventKind::Release {
                    continue;
                }
                if awaiting {
                    let a = match k.code {
                        KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter => Some(("y", "✔ allowed")),
                        KeyCode::Char('a') | KeyCode::Char('A') => Some(("a", "✔ allowed, and not asked again for this tool")),
                        KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => Some(("n", "✗ denied")),
                        _ => None,
                    };
                    if let Some((v, msg)) = a {
                        answer_request(v);
                        awaiting = false;
                        w(&format!("{DIM}  {msg}{RST}\r\n"));
                    }
                } else if k.code == KeyCode::Esc || (k.code == KeyCode::Char('c') && k.modifiers.contains(KeyModifiers::CONTROL)) {
                    ai_bridge::cancel();
                    stopping = true;
                }
            }
        }
    }
    for l in core::take_lines(&mut pending) {
        show_line(app, &l, &mut in_code);
    }
    if !pending.trim().is_empty() {
        let tail = std::mem::take(&mut pending);
        show_line(app, tail.trim_end(), &mut in_code);
    }
    match handle.join() {
        Ok(Err(e)) => say(&format!("\r\x1b[2K\x1b[31m✗ {e}{RST}")),
        Err(_) => say("\r\x1b[2K\x1b[31m✗ the agent crashed{RST}"),
        Ok(Ok(())) => {}
    }
    w(&format!("\r\x1b[2K{DIM}  {}{RST}\r\n", core::dur(start.elapsed().as_secs())));
    app.persist();
}

// ---------------------------------------------------------------- settings screen (Ctrl+K)

fn screen() {
    w("\x1b[2J\x1b[H");
}

fn rows() -> usize {
    terminal::size().map(|(_, r)| r as usize).unwrap_or(24)
}

/// Arrow-key list. Enter or a digit picks, Esc/q goes back.
fn pick(title: &str, hint: &str, items: &[String], start: usize) -> Option<usize> {
    let header = format!("{ORANGE}\x1b[1m{}{RST}\r\n\r\n", title.replace('\n', "\r\n"));
    pick_h(&header, title.lines().count() + 2, hint, items, start)
}

/// Same, with a ready-made header (ANSI text with \r\n line ends) of `header_rows` rows above the list.
fn pick_h(header: &str, header_rows: usize, hint: &str, items: &[String], start: usize) -> Option<usize> {
    if items.is_empty() {
        return None;
    }
    let mut sel = start.min(items.len() - 1);
    loop {
        let (a, b) = core::window(sel, items.len(), rows().saturating_sub(header_rows + 3).max(3));
        let mut s = format!("\x1b[2J\x1b[H{header}");
        for i in a..b {
            let t = crate::util::short(&items[i], cols().saturating_sub(9));
            let (main, rest) = match t.split_once(" · ") {
                Some((m, r)) => (m.to_string(), format!(" {DIM}· {r}{RST}")),
                None => (t.clone(), String::new()),
            };
            if i == sel {
                s += &format!("{ORANGE} ❯ {}. {main}{RST}{rest}\r\n", i + 1);
            } else {
                s += &format!("   {DIM}{}.{RST} {main}{rest}\r\n", i + 1);
            }
        }
        s += &format!("\r\n{DIM}{hint}{RST}");
        w(&s);
        match event::read() {
            Ok(Event::Key(k)) if k.kind != KeyEventKind::Release => match k.code {
                KeyCode::Up | KeyCode::Char('k') => sel = core::step(sel, items.len(), false),
                KeyCode::Down | KeyCode::Char('j') => sel = core::step(sel, items.len(), true),
                KeyCode::Char(d) if d.is_ascii_digit() && d != '0' && (d as usize - '0' as usize) <= items.len() => return Some(d as usize - '1' as usize),
                KeyCode::Enter => return Some(sel),
                KeyCode::Esc | KeyCode::Char('q') => return None,
                KeyCode::Char('c') if k.modifiers.contains(KeyModifiers::CONTROL) => return None,
                _ => {}
            },
            Ok(_) => {}
            Err(_) => return None,
        }
    }
}

/// One-line text input. Enter accepts, Esc cancels. `secret` hides what is typed.
fn input_text(title: &str, hint: &str, initial: &str, secret: bool) -> Option<String> {
    let mut ed = Editor::default();
    ed.set(initial);
    loop {
        let width = cols().saturating_sub(6).max(10);
        let (view, col) = ed.view(width);
        let shown: String = if secret { view.chars().map(|_| '•').collect() } else { view };
        w(&format!("\x1b[2J\x1b[H{ORANGE}\x1b[1m{title}{RST}\r\n{DIM}{hint}{RST}\r\n\r\n{ORANGE}❯{RST} {shown}\r\n\r\n{DIM}Enter accepts · Esc cancels{RST}\x1b[3A\r\x1b[{}C", 2 + col));
        match event::read() {
            Ok(Event::Paste(s)) => ed.insert_str(s.lines().next().unwrap_or("")),
            Ok(Event::Key(k)) if k.kind != KeyEventKind::Release => {
                let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
                if is_paste_key(&k) {
                    if let Some(t) = clipboard() {
                        ed.insert_str(t.lines().next().unwrap_or("").trim());
                    }
                    continue;
                }
                match k.code {
                    KeyCode::Enter => return Some(ed.text().trim().to_string()),
                    KeyCode::Esc => return None,
                    KeyCode::Char('c') if ctrl => return None,
                    KeyCode::Char('u') if ctrl => ed.kill_to_start(),
                    KeyCode::Char('w') if ctrl => ed.kill_word(),
                    KeyCode::Char(c) if !ctrl => ed.insert(c),
                    KeyCode::Backspace => ed.backspace(),
                    KeyCode::Delete => ed.delete(),
                    KeyCode::Left => ed.left(),
                    KeyCode::Right => ed.right(),
                    KeyCode::Home => ed.home(),
                    KeyCode::End => ed.end(),
                    _ => {}
                }
            }
            Ok(_) => {}
            Err(_) => return None,
        }
    }
}

/// Shows text and waits for a key.
fn show_text(title: &str, text: &str) {
    screen();
    say(&format!("{ORANGE}\x1b[1m{title}{RST}\r\n"));
    say(text.trim_end());
    w(&format!("\r\n{DIM}press any key to go back{RST}"));
    loop {
        match event::read() {
            Ok(Event::Key(k)) if k.kind != KeyEventKind::Release => return,
            Err(_) => return,
            _ => {}
        }
    }
}

fn yes_no(title: &str, detail: &str) -> bool {
    pick(&format!("{title}\n\n{detail}"), "Enter chooses · Esc cancels", &["Yes".to_string(), "No".to_string()], 1) == Some(0)
}

fn flat_models() -> Vec<(profiles::Profile, String)> {
    profiles::load().into_iter().flat_map(|p| p.models.clone().into_iter().map(move |m| (p.clone(), m))).collect()
}

fn settings_model(app: &mut App) {
    const KNOWN: [&str; 8] = ["nvidia", "groq", "openrouter", "openai", "apinex", "ollama", "lmstudio", "llamacpp"];
    loop {
        let items = vec![
            format!("Provider         {}", app.cfg.provider),
            format!("Model            {}", app.cfg.model),
            format!("API key          {}", if app.cfg.api_key.is_empty() { "(not set)" } else { "saved (hidden)" }),
            "Model profiles   pick from your JSON file".to_string(),
            "Import profiles file…".to_string(),
            "Write an example profiles file".to_string(),
        ];
        let Some(i) = pick("Model & provider", "Up/Down choose · Enter change · Esc back", &items, 0) else { return };
        match i {
            0 => {
                let names: Vec<String> = KNOWN.iter().map(|s| s.to_string()).collect();
                if let Some(j) = pick("Provider", "Enter chooses (sets that provider's default endpoint and model)", &names, KNOWN.iter().position(|k| *k == app.cfg.provider).unwrap_or(0)) {
                    let (e, m) = config::preset(KNOWN[j]);
                    app.cfg.provider = KNOWN[j].to_string();
                    app.cfg.endpoint = e.into();
                    app.cfg.model = m.into();
                    app.cfg.save();
                }
            }
            1 => {
                if let Some(m) = input_text("Model", "model id, e.g. meta/llama-3.3-70b-instruct", &app.cfg.model, false).filter(|m| !m.is_empty()) {
                    app.cfg.model = m;
                    app.cfg.save();
                }
            }
            2 => {
                if let Some(k) = input_text("API key", "paste the key for the current provider (stored in your Kryptx settings)", "", true).filter(|k| !k.is_empty()) {
                    app.cfg.api_key = k;
                    app.cfg.save();
                }
            }
            3 => {
                let all = flat_models();
                if all.is_empty() {
                    show_text("Model profiles", "No profiles yet. Choose \"Write an example profiles file\", edit it, then import it.");
                    continue;
                }
                let items: Vec<String> = all.iter().map(|(p, m)| format!("{} / {m}{}", p.name, if p.models.contains(&app.cfg.model) && *m == app.cfg.model { "   ●" } else { "" })).collect();
                if let Some(j) = pick("Model profiles", "Enter uses this model and key", &items, 0) {
                    let (p, m) = &all[j];
                    match profiles::resolve_key(&p.key, &config::data_dir()) {
                        Ok(key) => {
                            let (prov, ep) = profiles::route(p);
                            app.cfg.provider = prov;
                            app.cfg.endpoint = ep;
                            app.cfg.model = m.clone();
                            app.cfg.api_key = key;
                            app.cfg.save();
                        }
                        Err(e) => show_text("Key problem", &format!("\x1b[31m✗ {}: {e}{RST}", p.name)),
                    }
                }
            }
            4 => {
                if let Some(f) = input_text("Import profiles", "path to your kryptx_models.json", "", false).filter(|f| !f.is_empty()) {
                    let path = app.resolve(&f);
                    let msg = match std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|t| profiles::import_text(&t)) {
                        Ok(p) => format!("imported {} profiles.", p.len()),
                        Err(e) => format!("\x1b[31m✗ {e}{RST}"),
                    };
                    show_text("Import profiles", &msg);
                }
            }
            _ => {
                let p = app.dir.join("kryptx_models.example.json");
                let msg = match std::fs::write(&p, profiles::EXAMPLE) {
                    Ok(_) => format!("wrote {}\nEdit it, then use \"Import profiles file…\".", p.display()),
                    Err(e) => format!("\x1b[31m✗ {e}{RST}"),
                };
                show_text("Example profiles file", &msg);
            }
        }
    }
}

fn settings_perm(app: &mut App) {
    let items = vec![
        "Ask before every action (recommended): you approve each command, file write or install".to_string(),
        "Auto-run inside this folder: no questions, commands that reach outside are refused".to_string(),
        "YOLO: no questions, commands anywhere on this computer".to_string(),
    ];
    let cur = ["ask", "auto", "yolo"].iter().position(|p| *p == app.cfg.perm).unwrap_or(0);
    if let Some(i) = pick("Permissions  (Shift+Tab in the chat cycles these)", "Enter chooses · Esc back", &items, cur) {
        app.cfg.perm = ["ask", "auto", "yolo"][i].to_string();
        app.cfg.save();
    }
}

fn resume_chat(app: &mut App, id: &str) {
    if let Some(c) = chats::load(id) {
        app.persist();
        app.id = c.id.clone();
        app.title = c.title.clone();
        app.lines = c.lines.clone();
        screen();
        app.header();
        let mut in_code = false;
        for l in &c.lines {
            if l.k == 0 {
                say(&format!("\r\n{ORANGE}❯{RST} {}", l.t.replace('\n', "\r\n  ")));
            } else {
                say(&core::style_line(&l.t, &mut in_code));
            }
        }
    }
}

/// Returns true when the chat screen was redrawn by the action (no need to redraw it again).
fn settings_chats(app: &mut App) -> bool {
    let items = vec!["Start a new chat".to_string(), "Continue a saved chat…".to_string(), "Save this chat as Markdown in the project folder".to_string()];
    match pick("Chats", "Enter chooses · Esc back", &items, 0) {
        Some(0) => {
            app.new_chat();
            screen();
            app.header();
            true
        }
        Some(1) => {
            let list = chats::list();
            if list.is_empty() {
                show_text("Saved chats", "no saved chats yet");
                return false;
            }
            let names: Vec<String> = list.iter().take(40).map(|m| format!("{}   {}", if m.title.is_empty() { "(untitled)" } else { &m.title }, chats::ago(m.updated))).collect();
            if let Some(i) = pick("Continue a saved chat", "Enter opens it · Esc back", &names, 0) {
                resume_chat(app, &list[i].id);
                return true;
            }
            false
        }
        Some(2) => {
            let mut md = format!("# {}\n\n", if app.title.is_empty() { "Kryptx chat" } else { &app.title });
            for l in &app.lines {
                if l.k == 0 {
                    md += &format!("\n**You:** {}\n\n", l.t);
                } else {
                    md += &format!("{}\n", l.t);
                }
            }
            let p = app.dir.join(format!("kryptx-chat-{}.md", app.id));
            show_text("Export", &match std::fs::write(&p, md) {
                Ok(_) => format!("saved {}", p.display()),
                Err(e) => format!("\x1b[31m✗ {e}{RST}"),
            });
            false
        }
        _ => false,
    }
}

fn settings_skills(app: &mut App) {
    let home = config::data_dir();
    loop {
        let user = crate::skills::load_user(&home.join("skills"));
        let mut items = vec!["Install a skill…  (github file or folder URL, .md URL, file or folder)".to_string(), "Show all skills".to_string()];
        items.extend(user.iter().map(|s| format!("Remove “{}”", s.name)));
        let Some(i) = pick("Skills", "The agent loads a skill by itself when it fits your request. You can also just ask it to install one.", &items, 0) else { return };
        match i {
            0 => {
                if let Some(src) = input_text("Install a skill", "URL or path of a SKILL.md / .md file or a skill folder", "", false).filter(|s| !s.is_empty()) {
                    let r = chat_ext::install_skill(&home.join("skills"), &src);
                    show_text("Install a skill", &r.unwrap_or_else(|e| format!("\x1b[31m✗ {e}{RST}")));
                }
            }
            1 => show_text("Skills", &chat_ext::skills_cmd(&home, &app.dir, "")),
            n => {
                let name = &user[n - 2].name;
                if yes_no(&format!("Remove skill {name}?"), "") {
                    crate::skills::delete_user(&home.join("skills"), name);
                }
            }
        }
    }
}

fn settings_plugins() {
    let home = config::data_dir();
    loop {
        let list = ext::list_plugins(&home);
        let mut items = vec!["Install a plugin…  (user/repo, GitHub or .zip URL, folder, .zip file)".to_string()];
        items.extend(list.iter().map(|p| format!("{}   {}", p.name, ext::contents(&p.dir).summary())));
        let Some(i) = pick("Plugins", "A plugin bundles skills, commands, hooks, Python tools and MCP servers.", &items, 0) else { return };
        if i == 0 {
            let Some(src) = input_text("Install a plugin", "user/repo, a GitHub or .zip URL, a folder or a .zip file", "", false).filter(|s| !s.is_empty()) else { continue };
            w(&format!("{DIM}\r\nfetching…{RST}"));
            match plugins::stage(&home, &src) {
                Err(e) => show_text("Install a plugin", &format!("\x1b[31m✗ {e}{RST}")),
                Ok(st) => {
                    let risky = st.contents.tools > 0 || st.contents.hooks || st.contents.mcp;
                    let detail = format!("{} {}: {}{}{}", st.plugin.name, st.plugin.version, st.contents.summary(), if risky { "\nIt can run code on your computer (Python tools, hooks or MCP servers). Install only plugins you trust." } else { "" }, if st.replaces { "\nIt replaces the installed plugin of the same name." } else { "" });
                    if yes_no("Install this plugin?", &detail) {
                        let r = plugins::commit(&home, &st).map(|p| format!("installed in {}", p.display()));
                        show_text("Install a plugin", &r.unwrap_or_else(|e| format!("\x1b[31m✗ {e}{RST}")));
                    } else {
                        plugins::discard(&home, &st);
                    }
                }
            }
        } else {
            let p = &list[i - 1];
            let sub = vec!["Details".to_string(), "Remove".to_string()];
            match pick(&p.name, "Enter chooses · Esc back", &sub, 0) {
                Some(0) => show_text(&p.name, &chat_ext::plugin_info(&home, &p.name)),
                Some(1) if yes_no(&format!("Remove plugin {}?", p.name), "") => {
                    if let Err(e) = plugins::remove(&home, &p.name) {
                        show_text("Remove plugin", &format!("\x1b[31m✗ {e}{RST}"));
                    }
                }
                _ => {}
            }
        }
    }
}

fn settings_mcp(app: &mut App) {
    let home = config::data_dir();
    loop {
        let servers = mcp::load_servers(&home, Some(&app.dir));
        let mut items = vec!["Add a server…".to_string(), "Test: list the tools of all servers".to_string()];
        items.extend(servers.iter().map(|s| format!("{}   [{}]  {} {}", s.name, s.source, s.command, s.args.join(" "))));
        let Some(i) = pick("MCP servers", "The agent can call the tools of these servers. Choose a server to remove it.", &items, 0) else { return };
        match i {
            0 => {
                if let Some(t) = input_text("Add an MCP server", "name command [args…]   e.g.  files npx -y @modelcontextprotocol/server-filesystem .", "", false).filter(|s| !s.is_empty()) {
                    let parts: Vec<String> = t.split_whitespace().map(String::from).collect();
                    if parts.len() < 2 {
                        show_text("Add an MCP server", "\x1b[31m✗ give a name and a command\x1b[0m");
                    } else if let Err(e) = mcp::add_server(&home.join("mcp.json"), &parts[0], &parts[1], &parts[2..]) {
                        show_text("Add an MCP server", &format!("\x1b[31m✗ {e}{RST}"));
                    }
                }
            }
            1 => {
                w(&format!("\x1b[2J\x1b[H{DIM}starting the servers…{RST}"));
                let t = mcp::tools_text(&home, Some(&app.dir));
                show_text("MCP tools", if t.trim().is_empty() { "no MCP servers configured" } else { &t });
            }
            n => {
                let s = &servers[n - 2];
                if s.source != "user" {
                    show_text("MCP servers", &format!("{} comes from {}; remove it there.", s.name, s.source));
                } else if yes_no(&format!("Remove MCP server {}?", s.name), "") {
                    let _ = mcp::remove_server(&home.join("mcp.json"), &s.name);
                }
            }
        }
    }
}

/// Returns a prompt to run as a chat turn (the /init equivalent).
fn settings_memory(app: &mut App) -> Option<String> {
    let home = config::data_dir();
    loop {
        let trusted = ext::is_trusted(&home, &app.dir);
        let items = vec![
            "Show hooks".to_string(),
            "Write an example hooks file into this folder".to_string(),
            "Show the memory files (KRYPTX.md)".to_string(),
            "Let the agent write KRYPTX.md for this project".to_string(),
            format!("Trust this project's hooks and MCP servers   [{}]", if trusted { "trusted" } else { "not trusted" }),
        ];
        match pick("Hooks & memory", "KRYPTX.md is read by the agent at the start of every message.", &items, 0)? {
            0 => show_text("Hooks", &chat_ext::hooks_cmd(&home, &app.dir, "")),
            1 => show_text("Hooks", &chat_ext::hooks_cmd(&home, &app.dir, "example")),
            2 => show_text("Memory", &chat_ext::memory_cmd(&home, &app.dir)),
            3 => return Some(chat_ext::INIT_PROMPT.to_string()),
            _ => {
                if trusted {
                    show_text("Trust", "this project is already trusted");
                } else if yes_no("Trust this project?", "Its hooks and MCP servers can run commands. Only say yes for projects you trust.") {
                    show_text("Trust", &chat_ext::trust_cmd(&home, &app.dir));
                }
            }
        }
    }
}

fn settings_tools(app: &mut App) {
    let Some(f) = input_text("File tools", "path of the file to analyse (relative to the project folder)", app.files.last().map(|p| p.display().to_string()).as_deref().unwrap_or(""), false).filter(|s| !s.is_empty()) else { return };
    let path = app.resolve(&f);
    if !path.is_file() {
        show_text("File tools", &format!("\x1b[31m✗ not a file: {}{RST}", path.display()));
        return;
    }
    let names = ["inspect", "deobf", "strings", "apk", "elf", "secrets", "full"];
    let labels: Vec<String> = [
        "Inspect: type, hashes, structure",
        "Deobfuscate a Lua file",
        "Printable strings",
        "APK report: manifest, permissions, DEX, native libs",
        "Native .so report",
        "URLs, keys and tokens",
        "Full pipeline report",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    if let Some(i) = pick(&format!("Analyse {}", path.display()), "Enter runs it · Esc back", &labels, 0) {
        w(&format!("\x1b[2J\x1b[H{DIM}working…{RST}"));
        let out = cli::exec_args(&["--out".into(), app.dir.display().to_string(), names[i].to_string(), path.display().to_string()]);
        show_text(&labels[i], &out);
    }
}

/// The settings screen. Returns Some(prompt) when the user chose something that should run as a chat message.
fn settings(app: &mut App) -> Option<String> {
    let mut last = 0;
    let mut redrawn = false;
    let mut run: Option<String> = None;
    loop {
        let home = config::data_dir();
        let items = vec![
            format!("Model & provider      {} · {}", app.cfg.provider, crate::util::short(&app.cfg.model, 34)),
            format!("Permissions           {}", perm_label(&app.cfg.perm)),
            format!("Thinking lines        {}", if app.cfg.thinking { "on" } else { "off" }),
            format!("Project folder        {}", crate::util::short(&home_short(&app.dir), 40)),
            "Chats                 new, continue, export".to_string(),
            format!("Skills                {}", crate::skills::all(&home.join("skills")).len()),
            format!("Plugins               {}", ext::list_plugins(&home).len()),
            format!("MCP servers           {}", mcp::load_servers(&home, Some(&app.dir)).len()),
            "Hooks & memory        hooks, KRYPTX.md, trust".to_string(),
            "File tools            inspect, deobfuscate, APK, strings…".to_string(),
            "Status                version, runtime, folders".to_string(),
            "Welcome screen        connect a provider again".to_string(),
            "Back to chat".to_string(),
        ];
        let Some(i) = pick(&format!("Kryptx settings  v{VERSION}"), "Up/Down choose · Enter open · Esc back to chat   (you can also just ask the agent to install skills, plugins or MCP servers)", &items, last) else { break };
        last = i;
        match i {
            0 => settings_model(app),
            1 => settings_perm(app),
            2 => {
                app.cfg.thinking = !app.cfg.thinking;
                app.cfg.save();
            }
            3 => {
                if let Some(p) = input_text("Project folder", "the agent works inside this folder", &app.dir.display().to_string(), false).filter(|s| !s.is_empty()) {
                    let p = app.resolve(&p);
                    if p.is_dir() {
                        app.dir = p.canonicalize().unwrap_or(p);
                        redrawn = false;
                    } else {
                        show_text("Project folder", &format!("\x1b[31m✗ not a folder: {}{RST}", p.display()));
                    }
                }
            }
            4 => redrawn = settings_chats(app) || redrawn,
            5 => settings_skills(app),
            6 => settings_plugins(),
            7 => settings_mcp(app),
            8 => {
                if let Some(p) = settings_memory(app) {
                    run = Some(p);
                    break;
                }
            }
            9 => settings_tools(app),
            10 => show_text(
                "Status",
                &format!(
                    "version:   {VERSION}\nprovider:  {}\nmodel:     {}\nendpoint:  {}\nfolder:    {}\npermission: {}\nruntime:   {}\nchat:      {} ({} lines)\ndata:      {}\naudit log: {}",
                    app.cfg.provider,
                    app.cfg.model,
                    app.cfg.endpoint,
                    app.dir.display(),
                    perm_label(&app.cfg.perm),
                    ai_bridge::runtime_name(),
                    if app.title.is_empty() { "(new)" } else { &app.title },
                    app.lines.len(),
                    config::data_dir().display(),
                    config::audit_path().display()
                ),
            ),
            11 => welcome(app),
            _ => break,
        }
    }
    if !redrawn {
        screen();
        app.header();
    }
    run
}


// ---------------------------------------------------------------- welcome / connect screen

fn colour_art(line: &str) -> String {
    let mut out = String::new();
    for c in line.chars() {
        match c {
            '*' => out += &format!("\x1b[97m{c}{RST}"),
            '░' => out += &format!("\x1b[90m{c}{RST}"),
            '█' | '▄' | '▀' | '▌' | '{' | '}' => out += &format!("{ORANGE}{c}{RST}"),
            _ => out.push(c),
        }
    }
    out
}

/// First-run screen: scene plus "Select how to connect". Shown until completed once.
fn welcome(app: &mut App) {
    let width = cols().saturating_sub(2).clamp(20, 64);
    let dots = "┈".repeat(width);
    let mut head = format!("{ORANGE}\x1b[1mWelcome to Kryptx{RST} {DIM}v{VERSION}{RST}\r\n{DIM}{dots}{RST}\r\n");
    for l in core::welcome_art() {
        head += &format!("{}\r\n", colour_art(l));
    }
    head += &format!("{DIM}{dots}{RST}\r\n\r\n");
    head += "Kryptx is an AI agent for your terminal that works in the folder you start it in.\r\nIt runs on your own API key or a model on this computer.\r\n\r\n\x1b[1mSelect how to connect:\x1b[0m\r\n\r\n";
    let header_rows = core::welcome_art().len() + 11;
    let ready = !needs_key(&app.cfg);
    let mut items: Vec<String> = Vec::new();
    if ready {
        items.push(format!("Keep my current setup · {} / {}", app.cfg.provider, crate::util::short(&app.cfg.model, 30)));
    }
    let base = items.len();
    items.extend(
        [
            "NVIDIA NIM · API key, free tier available",
            "Groq · API key, very fast",
            "OpenRouter · API key, many models",
            "OpenAI · API key",
            "Local model · Ollama, LM Studio or llama.cpp, no key",
            "Import my profiles file · kryptx_models.json with several keys",
            "Skip for now · set it up later with Ctrl+K",
        ]
        .map(String::from),
    );
    let Some(i) = pick_h(&head, header_rows, "Up/Down or a number · Enter chooses · Esc skips", &items, 0) else {
        app.cfg.welcomed = true;
        app.cfg.save();
        return;
    };
    if ready && i == 0 {
        app.cfg.welcomed = true;
        app.cfg.save();
        return;
    }
    let provider = match i - base {
        0 => Some("nvidia"),
        1 => Some("groq"),
        2 => Some("openrouter"),
        3 => Some("openai"),
        4 => {
            let locals: Vec<String> = ["Ollama · http://localhost:11434", "LM Studio · http://localhost:1234", "llama.cpp server · http://localhost:8080"].map(String::from).to_vec();
            pick("Which local server?", "Enter chooses · Esc back", &locals, 0).map(|j| ["ollama", "lmstudio", "llamacpp"][j])
        }
        5 => {
            if let Some(f) = input_text("Import profiles", "path to your kryptx_models.json (Ctrl+K > Model & provider > Model profiles picks a model afterwards)", "", false).filter(|f| !f.is_empty()) {
                let path = app.resolve(&f);
                let msg = match std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|t| profiles::import_text(&t)) {
                    Ok(p) => format!("imported {} profiles. Press Ctrl+K > Model & provider > Model profiles to choose a model.", p.len()),
                    Err(e) => format!("\x1b[31m✗ {e}{RST}"),
                };
                show_text("Import profiles", &msg);
            }
            None
        }
        _ => None,
    };
    if let Some(p) = provider {
        let (e, m) = config::preset(p);
        app.cfg.provider = p.to_string();
        app.cfg.endpoint = e.into();
        app.cfg.model = m.into();
        if !["ollama", "lmstudio", "llamacpp"].contains(&p) {
            if let Some(k) = input_text(&format!("{p} API key"), "paste your key (stored in your Kryptx settings, shown as dots)", "", true).filter(|k| !k.is_empty()) {
                app.cfg.api_key = k;
            }
        }
    }
    app.cfg.welcomed = true;
    app.cfg.save();
}

// ---------------------------------------------------------------- typed shortcuts and entry

/// Typed `/name args` still runs one of the user's own command files (they are also offered to the agent as skills).
fn custom_command(app: &mut App, line: &str) -> bool {
    let (cmd, arg) = match line.split_once(char::is_whitespace) {
        Some((c, a)) => (c, a.trim()),
        None => (line, ""),
    };
    let name = cmd.trim_start_matches('/');
    match ext::load_commands(&config::data_dir(), Some(&app.dir)).into_iter().find(|c| c.name.trim_start_matches('/') == name) {
        Some(c) => {
            let prompt = ext::expand(&c.body, arg);
            run_turn(app, &prompt);
            true
        }
        None => false,
    }
}

pub fn run(dir: Option<PathBuf>, resume: bool, first_file: Option<PathBuf>) -> Result<(), String> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Err("kryptx needs an interactive terminal. For one question without a terminal use: kryptx ai \"your question\"".into());
    }
    #[cfg(windows)]
    let _ = colored::control::set_virtual_terminal(true);
    let dir = match dir {
        Some(d) => d,
        None => std::env::current_dir().map_err(|e| e.to_string())?,
    };
    if !dir.is_dir() {
        return Err(format!("not a folder: {}", dir.display()));
    }
    let mut cfg = Config::load();
    if !["ask", "auto", "yolo"].contains(&cfg.perm.as_str()) {
        cfg.perm = "ask".into();
    }
    let mut app = App { cfg, dir: dir.canonicalize().unwrap_or(dir), id: chats::new_id(), title: String::new(), lines: Vec::new(), files: Vec::new(), ed: Editor::default(), armed: None };
    reset_ask();
    let _raw = Raw::on()?;
    w("\x1b[2J\x1b[H");
    let _ = crossterm::execute!(io::stdout(), terminal::SetTitle("Kryptx"));
    if !app.cfg.welcomed || needs_key(&app.cfg) {
        welcome(&mut app);
        w("\x1b[2J\x1b[H");
    }
    app.header();
    if let Some(f) = first_file {
        let p = app.resolve(&f.display().to_string());
        if p.is_file() {
            say(&format!("attached {} — it goes with your next message", p.display()));
            app.files.push(p);
        }
    }
    if resume {
        if let Some(m) = chats::list().first() {
            let id = m.id.clone();
            resume_chat(&mut app, &id);
        }
    }
    let (mut keep, mut boxed) = (false, false);
    loop {
        if !keep {
            w("\r\n");
        }
        let mut ed = std::mem::take(&mut app.ed);
        let mut armed = app.armed.take();
        let status = app.status();
        let got = read_line(&mut ed, &mut armed, &status, keep, boxed);
        app.armed = armed;
        keep = false;
        boxed = false;
        let text = match got {
            Got::Exit => {
                app.ed = ed;
                break;
            }
            Got::CyclePerm => {
                app.cfg.perm = next_perm(&app.cfg.perm).to_string();
                app.cfg.save();
                app.ed = ed;
                keep = true;
                boxed = true;
                continue;
            }
            Got::Settings => {
                app.ed = ed;
                let run = settings(&mut app);
                if let Some(p) = run {
                    w("\r\n");
                    say(&format!("{ORANGE}❯{RST} {DIM}(from settings){RST}"));
                    run_turn(&mut app, &p);
                }
                keep = true;
                continue;
            }
            Got::Line(t) => t,
        };
        ed.push_history(&text);
        app.ed = ed;
        w("\x1b[1A\r\x1b[J");
        let text = text.trim().to_string();
        if text.is_empty() {
            continue;
        }
        say(&format!("{ORANGE}❯{RST} {}", text.replace('\n', "\r\n  ")));
        if text == "/exit" || text == "/quit" || text == "exit" || text == "quit" {
            break;
        }
        if text.starts_with('/') && custom_command(&mut app, &text) {
            continue;
        }
        run_turn(&mut app, &text);
    }
    app.persist();
    Ok(())
}
