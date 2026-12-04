//! Claude Code-style chat for the terminal (Windows, Linux, macOS): one prompt line with a live "/" command
//! menu, streamed agent steps, the current folder as the project, saved chats and model/key profiles.
//! Not part of the Android build (there the app talks to Termux instead).

use crate::config::{self, Config};
use crate::tui_core::{self as core, Editor};
use crate::{ai_bridge, chat_ext, chats, cli, ext, plugins, profiles};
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

impl App {
    fn header(&self) {
        let inner = cols().min(66) - 2;
        let rows = [
            format!(" ✻ Kryptx v{VERSION}"),
            format!("   {} · {}", self.cfg.provider, crate::util::short(&self.cfg.model, 40)),
            format!("   {}", crate::util::short(&home_short(&self.dir), inner.saturating_sub(4))),
            format!("   mode: {}", if self.cfg.yolo { "YOLO (commands anywhere)" } else { "auto-run inside this folder" }),
        ];
        let mut s = format!("{ORANGE}╭{}╮{RST}\r\n", "─".repeat(inner));
        for (i, r) in rows.iter().enumerate() {
            let body = pad(r, inner);
            s += &format!("{ORANGE}│{RST}{}{ORANGE}│{RST}\r\n", if i == 0 { format!("\x1b[1m{body}{RST}") } else { format!("{DIM}{body}{RST}") });
        }
        s += &format!("{ORANGE}╰{}╯{RST}\r\n", "─".repeat(inner));
        s += &format!("{DIM} Type / for commands · Esc stops the agent · end a line with \\ for a new line · Ctrl+C twice quits{RST}\r\n");
        if ext::project_needs_trust(&self.dir) && !ext::is_trusted(&config::data_dir(), &self.dir) {
            s += &format!("\x1b[33m This project has hooks or MCP servers: type /trust to enable them (only for projects you trust){RST}\r\n");
        }
        if needs_key(&self.cfg) {
            s += &format!("\x1b[33m No API key yet: use /key <key>, /provider <name>, or /models import <file.json>{RST}\r\n");
        }
        w(&s);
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
    }

    /// Custom slash commands (user, plugins, project) appear in the "/" menu.
    fn refresh_extra(&mut self) {
        self.ed.extra = ext::load_commands(&config::data_dir(), Some(&self.dir)).into_iter().map(|c| (format!("/{}", c.name.trim_start_matches('/')), format!("{} ({})", c.desc, c.source), true)).collect();
    }

    fn resolve(&self, p: &str) -> PathBuf {
        let p = PathBuf::from(p.trim().trim_matches('"'));
        if p.is_absolute() { p } else { self.dir.join(p) }
    }
}

// ---------------------------------------------------------------- prompt

fn draw_prompt(ed: &Editor) {
    let width = cols().saturating_sub(4);
    let (view, col) = ed.view(width);
    let menu = ed.menu();
    let shown = menu.len().min(8);
    let start = if ed.sel >= shown { ed.sel + 1 - shown } else { 0 };
    let mut s = format!("\r\x1b[J{ORANGE}❯{RST} {view}");
    for (i, (name, desc, _)) in menu.iter().enumerate().skip(start).take(shown) {
        let d = crate::util::short(desc, cols().saturating_sub(16));
        if i == ed.sel {
            s += &format!("\r\n{ORANGE}  {}{RST} {d}", pad(name, 10));
        } else {
            s += &format!("\r\n{DIM}  {} {d}{RST}", pad(name, 10));
        }
    }
    if shown > 0 {
        s += &format!("\x1b[{shown}A");
    }
    s += &format!("\r\x1b[{}C", 2 + col);
    w(&s);
}

enum Got {
    Line(String),
    Exit,
}

fn read_line(ed: &mut Editor, armed: &mut Option<Instant>) -> Got {
    ed.clear();
    draw_prompt(ed);
    loop {
        let ev = match event::read() {
            Ok(e) => e,
            Err(_) => return Got::Exit,
        };
        match ev {
            Event::Paste(s) => ed.insert_str(&s),
            Event::Key(k) if k.kind != KeyEventKind::Release => {
                let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
                let newline_mod = k.modifiers.intersects(KeyModifiers::ALT | KeyModifiers::SHIFT);
                match k.code {
                    KeyCode::Char('c') if ctrl => {
                        if !ed.buf.is_empty() {
                            ed.clear();
                            *armed = None;
                        } else if armed.map_or(false, |t| t.elapsed() < Duration::from_secs(2)) {
                            return Got::Exit;
                        } else {
                            *armed = Some(Instant::now());
                            w(&format!("\r\x1b[J{DIM}(press Ctrl+C again to quit){RST}\r\n"));
                        }
                    }
                    KeyCode::Char('d') if ctrl && ed.buf.is_empty() => return Got::Exit,
                    KeyCode::Char('a') if ctrl => ed.home(),
                    KeyCode::Char('e') if ctrl => ed.end(),
                    KeyCode::Char('u') if ctrl => ed.kill_to_start(),
                    KeyCode::Char('w') if ctrl => ed.kill_word(),
                    KeyCode::Char('l') if ctrl => w("\x1b[2J\x1b[H"),
                    KeyCode::Char(c) if !ctrl && !k.modifiers.contains(KeyModifiers::ALT) => ed.insert(c),
                    KeyCode::Enter => {
                        let menu = ed.menu();
                        if newline_mod {
                            ed.insert('\n');
                        } else if !menu.is_empty() && !menu.iter().any(|m| m.0 == ed.text()) {
                            if let Some(cmd) = ed.accept_menu() {
                                return Got::Line(cmd.to_string());
                            }
                        } else if ed.buf.last() == Some(&'\\') {
                            ed.buf.pop();
                            ed.cur = ed.buf.len();
                            ed.insert('\n');
                        } else {
                            return Got::Line(ed.text());
                        }
                    }
                    KeyCode::Tab => {
                        if !ed.menu().is_empty() {
                            ed.accept_menu();
                        }
                    }
                    KeyCode::Backspace => ed.backspace(),
                    KeyCode::Delete => ed.delete(),
                    KeyCode::Left => ed.left(),
                    KeyCode::Right => ed.right(),
                    KeyCode::Home => ed.home(),
                    KeyCode::End => ed.end(),
                    KeyCode::Up => {
                        if ed.menu().is_empty() { ed.history_up() } else { ed.menu_move(false) }
                    }
                    KeyCode::Down => {
                        if ed.menu().is_empty() { ed.history_down() } else { ed.menu_move(true) }
                    }
                    KeyCode::Esc => ed.clear(),
                    _ => {}
                }
            }
            _ => {}
        }
        draw_prompt(ed);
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

fn run_turn(app: &mut App, text: &str) {
    if needs_key(&app.cfg) {
        say(&format!("\x1b[31m✗ no API key for {}: use /key <key>, /provider <name> or /models import <file.json>{RST}", app.cfg.provider));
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
    let handle = std::thread::spawn(move || {
        ai_bridge::run_in_project(&cfg, &prompt, &files, &session, &dir, move |c| {
            if let Ok(t) = tx.lock() {
                let _ = t.send(c);
            }
        })
    });
    let (start, mut frame, mut stopping) = (Instant::now(), 0usize, false);
    let (mut pending, mut in_code) = (String::new(), false);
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
        spinner(frame, start, stopping);
        frame += 1;
        if event::poll(Duration::from_millis(90)).unwrap_or(false) {
            if let Ok(Event::Key(k)) = event::read() {
                if k.kind != KeyEventKind::Release && (k.code == KeyCode::Esc || (k.code == KeyCode::Char('c') && k.modifiers.contains(KeyModifiers::CONTROL))) {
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

// ---------------------------------------------------------------- slash commands

fn help_text() -> String {
    let mut s = String::from("Commands (type / to open the menu, Tab completes, Up/Down choose):\n");
    for (n, d, _) in core::COMMANDS {
        s += &format!("  {} {d}\n", pad(n, 10));
    }
    let custom = ext::load_commands(&config::data_dir(), Some(&std::env::current_dir().unwrap_or_default()));
    if !custom.is_empty() {
        s += "\nCustom commands:\n";
        for c in custom {
            s += &format!("  {} {}\n", pad(&format!("/{}", c.name.trim_start_matches('/')), 10), c.desc);
        }
    }
    s += "\nKeys: Enter send · \\ + Enter or Alt+Enter new line · Up/Down history · Esc stop the agent / clear the line · Ctrl+C twice quit\n";
    s += "Anything else you type goes to the AI agent. It works inside the project folder (the folder you started kryptx in).\n";
    s += "Auto-run: the agent may read, write and run commands inside this folder without asking; commands that reach outside are refused. /yolo removes that limit.\n";
    s
}

fn flat_models() -> Vec<(profiles::Profile, String)> {
    profiles::load().into_iter().flat_map(|p| p.models.clone().into_iter().map(move |m| (p.clone(), m))).collect()
}

fn tool_cmd(app: &App, name: &str, arg: &str) -> String {
    let file = if arg.trim().is_empty() { app.files.last().cloned() } else { Some(app.resolve(arg)) };
    let Some(f) = file else { return format!("usage: /{name} <file>   (or attach one with /open)") };
    if !f.is_file() {
        return format!("not a file: {}", f.display());
    }
    cli::exec_args(&["--out".into(), app.dir.display().to_string(), name.to_string(), f.display().to_string()])
}

/// Waits for one key: y = true, anything else = false.
fn confirm(question: &str) -> bool {
    w(&format!("{question} {DIM}[y/N]{RST} "));
    loop {
        if let Ok(Event::Key(k)) = event::read() {
            if k.kind == KeyEventKind::Release {
                continue;
            }
            let yes = matches!(k.code, KeyCode::Char('y') | KeyCode::Char('Y'));
            w(if yes { "y\r\n" } else { "n\r\n" });
            return yes;
        }
    }
}

fn plugin_cmd(app: &mut App, arg: &str) {
    let home = config::data_dir();
    let (sub, rest) = arg.split_once(char::is_whitespace).map(|(a, b)| (a, b.trim())).unwrap_or((arg, ""));
    match sub {
        "install" | "add" => {
            say(&format!("{DIM}fetching {rest} …{RST}"));
            match plugins::stage(&home, rest) {
                Err(e) => say(&format!("\x1b[31m✗ {e}{RST}")),
                Ok(st) => {
                    say(&format!("plugin {} {} — {}", st.plugin.name, st.plugin.version, st.contents.summary()));
                    if st.contents.tools > 0 || st.contents.hooks || st.contents.mcp {
                        say("\x1b[33mThis plugin can run code on your computer (Python tools, hooks or MCP servers). Install only plugins you trust.\x1b[0m");
                    }
                    if st.replaces {
                        say("it replaces the plugin of the same name that is installed now");
                    }
                    if confirm("Install?") {
                        match plugins::commit(&home, &st) {
                            Ok(p) => {
                                say(&format!("installed in {}", p.display()));
                                app.refresh_extra();
                            }
                            Err(e) => say(&format!("\x1b[31m✗ {e}{RST}")),
                        }
                    } else {
                        plugins::discard(&home, &st);
                        say("cancelled");
                    }
                }
            }
        }
        "remove" | "rm" | "uninstall" => match plugins::remove(&home, rest) {
            Ok(_) => {
                say(&format!("removed {rest}"));
                app.refresh_extra();
            }
            Err(e) => say(&format!("\x1b[31m✗ {e}{RST}")),
        },
        "info" => say(&chat_ext::plugin_info(&home, rest)),
        _ => say(&chat_ext::plugin_list(&home)),
    }
}

/// Returns true when the chat should quit.
fn command(app: &mut App, line: &str) -> bool {
    let (cmd, arg) = match line.split_once(char::is_whitespace) {
        Some((c, a)) => (c, a.trim()),
        None => (line, ""),
    };
    match cmd {
        "/exit" | "/quit" => return true,
        "/help" | "/?" => say(&help_text()),
        "/clear" => {
            w("\x1b[2J\x1b[H");
            app.header();
        }
        "/new" => {
            app.new_chat();
            w("\x1b[2J\x1b[H");
            app.header();
            say(&format!("{DIM}new chat{RST}"));
        }
        "/status" => say(&format!(
            "provider: {}\nmodel:    {}\nendpoint: {}\nfolder:   {}\nmode:     {}\nthinking: {}\nruntime:  {}\nchat:     {} ({} lines)\ndata:     {}",
            app.cfg.provider,
            app.cfg.model,
            app.cfg.endpoint,
            app.dir.display(),
            if app.cfg.yolo { "YOLO (commands anywhere)" } else { "auto-run inside the folder" },
            if app.cfg.thinking { "on" } else { "off" },
            ai_bridge::runtime_name(),
            if app.title.is_empty() { "(new)" } else { &app.title },
            app.lines.len(),
            config::data_dir().display()
        )),
        "/model" => {
            if arg.is_empty() {
                say(&format!("model: {} ({})", app.cfg.model, app.cfg.provider));
            } else {
                app.cfg.model = arg.to_string();
                app.cfg.save();
                say(&format!("model set to {arg}"));
            }
        }
        "/provider" => {
            const KNOWN: [&str; 8] = ["nvidia", "groq", "openrouter", "openai", "apinex", "ollama", "lmstudio", "llamacpp"];
            if !KNOWN.contains(&arg) {
                say(&format!("providers: {}", KNOWN.join(", ")));
            } else {
                let (e, m) = config::preset(arg);
                app.cfg.provider = arg.to_string();
                app.cfg.endpoint = e.into();
                app.cfg.model = m.into();
                app.cfg.save();
                say(&format!("provider {arg}, model {m}. Set the key with /key <key> if needed."));
            }
        }
        "/key" => {
            if arg.is_empty() {
                say(if app.cfg.api_key.is_empty() { "no key saved" } else { "a key is saved (hidden)" });
            } else {
                app.cfg.api_key = arg.to_string();
                app.cfg.save();
                say("key saved");
            }
        }
        "/models" => {
            let (sub, rest) = arg.split_once(char::is_whitespace).map(|(a, b)| (a, b.trim())).unwrap_or((arg, ""));
            match sub {
                "import" if !rest.is_empty() => {
                    let path = app.resolve(rest);
                    match std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|t| profiles::import_text(&t)) {
                        Ok(p) => say(&format!("imported {} profiles. /models lists them, /models use <n> picks one.", p.len())),
                        Err(e) => say(&format!("\x1b[31m✗ {e}{RST}")),
                    }
                }
                "example" => {
                    let p = app.dir.join("kryptx_models.example.json");
                    match std::fs::write(&p, profiles::EXAMPLE) {
                        Ok(_) => say(&format!("wrote {}. Edit it, then /models import {}", p.display(), p.file_name().unwrap_or_default().to_string_lossy())),
                        Err(e) => say(&format!("\x1b[31m✗ {e}{RST}")),
                    }
                }
                "use" => {
                    let all = flat_models();
                    match rest.parse::<usize>().ok().and_then(|n| n.checked_sub(1)).and_then(|i| all.get(i)) {
                        None => say("usage: /models use <number from the list>"),
                        Some((p, m)) => match profiles::resolve_key(&p.key, &config::data_dir()) {
                            Ok(key) => {
                                let (prov, ep) = profiles::route(p);
                                app.cfg.provider = prov;
                                app.cfg.endpoint = ep;
                                app.cfg.model = m.clone();
                                app.cfg.api_key = key;
                                app.cfg.save();
                                say(&format!("now using {} / {m}", p.name));
                            }
                            Err(e) => say(&format!("\x1b[31m✗ key problem for {}: {e}{RST}", p.name)),
                        },
                    }
                }
                _ => {
                    let all = flat_models();
                    if all.is_empty() {
                        say("no profiles yet. /models example writes a template; /models import <file.json> loads it.");
                    } else {
                        for (i, (p, m)) in all.iter().enumerate() {
                            let on = p.models.contains(&app.cfg.model) && m == &app.cfg.model;
                            say(&format!("{} {:>2}. {} / {m}", if on { "●" } else { " " }, i + 1, p.name));
                        }
                        say(&format!("{DIM}/models use <n> picks one{RST}"));
                    }
                }
            }
        }
        "/dir" => {
            if arg.is_empty() {
                say(&app.dir.display().to_string());
            } else {
                let p = app.resolve(arg);
                if p.is_dir() {
                    app.dir = p.canonicalize().unwrap_or(p);
                    say(&format!("project folder: {}", app.dir.display()));
                } else {
                    say(&format!("\x1b[31m✗ not a folder: {}{RST}", p.display()));
                }
            }
        }
        "/files" => match std::fs::read_dir(&app.dir) {
            Err(e) => say(&format!("\x1b[31m✗ {e}{RST}")),
            Ok(rd) => {
                let mut v: Vec<(String, bool, u64)> = rd.flatten().filter_map(|e| e.metadata().ok().map(|m| (e.file_name().to_string_lossy().into_owned(), m.is_dir(), m.len()))).filter(|(n, _, _)| !n.starts_with('.')).collect();
                v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.to_lowercase().cmp(&b.0.to_lowercase())));
                for (n, d, len) in v.iter().take(80) {
                    say(&if *d { format!("  {ORANGE}{n}/{RST}") } else { format!("  {n}  {DIM}{}{RST}", crate::util::human_size(*len)) });
                }
                if v.len() > 80 {
                    say(&format!("{DIM}  … {} more{RST}", v.len() - 80));
                }
            }
        },
        "/open" => {
            let p = app.resolve(arg);
            if arg.is_empty() || !p.is_file() {
                say(&format!("\x1b[31m✗ not a file: {}{RST}", if arg.is_empty() { "(give a path)" } else { arg }));
            } else {
                say(&format!("attached {} — it goes with your next message", p.display()));
                app.files.push(p);
            }
        }
        "/yolo" => {
            app.cfg.yolo = !app.cfg.yolo;
            app.cfg.save();
            say(if app.cfg.yolo { "\x1b[33mYOLO on: the agent may run commands anywhere on this computer.\x1b[0m" } else { "YOLO off: commands run only inside the project folder." });
        }
        "/thinking" => {
            app.cfg.thinking = !app.cfg.thinking;
            app.cfg.save();
            say(if app.cfg.thinking { "thinking lines on" } else { "thinking lines off" });
        }
        "/resume" => {
            let list = chats::list();
            match arg.parse::<usize>().ok().and_then(|n| n.checked_sub(1)).and_then(|i| list.get(i)) {
                Some(m) => match chats::load(&m.id) {
                    Some(c) => {
                        app.persist();
                        app.id = c.id.clone();
                        app.title = c.title.clone();
                        app.lines = c.lines.clone();
                        w("\x1b[2J\x1b[H");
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
                    None => say("\x1b[31m✗ that chat cannot be read\x1b[0m"),
                },
                None if list.is_empty() => say("no saved chats yet"),
                None => {
                    for (i, m) in list.iter().take(20).enumerate() {
                        say(&format!("{:>3}. {}  {DIM}{}{RST}", i + 1, if m.title.is_empty() { "(untitled)" } else { &m.title }, chats::ago(m.updated)));
                    }
                    say(&format!("{DIM}/resume <n> continues one{RST}"));
                }
            }
        }
        "/export" => {
            let mut md = format!("# {}\n\n", if app.title.is_empty() { "Kryptx chat" } else { &app.title });
            for l in &app.lines {
                if l.k == 0 {
                    md += &format!("\n**You:** {}\n\n", l.t);
                } else {
                    md += &format!("{}\n", l.t);
                }
            }
            let p = app.dir.join(format!("kryptx-chat-{}.md", app.id));
            match std::fs::write(&p, md) {
                Ok(_) => say(&format!("saved {}", p.display())),
                Err(e) => say(&format!("\x1b[31m✗ {e}{RST}")),
            }
        }
        "/inspect" | "/deobf" | "/strings" | "/apk" | "/elf" | "/secrets" | "/full" => {
            let out = tool_cmd(app, &cmd[1..], arg);
            say(&out);
        }
        "/skills" => say(&chat_ext::skills_cmd(&config::data_dir(), &app.dir, arg)),
        "/plugin" | "/plugins" => plugin_cmd(app, arg),
        "/mcp" => say(&chat_ext::mcp_cmd(&config::data_dir(), &app.dir, arg)),
        "/hooks" => say(&chat_ext::hooks_cmd(&config::data_dir(), &app.dir, arg)),
        "/memory" => say(&chat_ext::memory_cmd(&config::data_dir(), &app.dir)),
        "/init" => run_turn(app, chat_ext::INIT_PROMPT),
        "/trust" => {
            say(&chat_ext::trust_cmd(&config::data_dir(), &app.dir));
            app.refresh_extra();
        }
        _ => {
            let name = cmd.trim_start_matches('/');
            match ext::load_commands(&config::data_dir(), Some(&app.dir)).into_iter().find(|c| c.name.trim_start_matches('/') == name) {
                Some(c) => {
                    let prompt = ext::expand(&c.body, arg);
                    run_turn(app, &prompt);
                }
                None => say(&format!("{DIM}unknown command {cmd} — type / to see the menu{RST}")),
            }
        }
    }
    false
}

// ---------------------------------------------------------------- entry

pub fn run(dir: Option<PathBuf>, resume: bool, first_file: Option<PathBuf>) -> Result<(), String> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Err("kryptx chat needs an interactive terminal. For one question without a terminal use: kryptx ai \"your question\"".into());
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
    let cfg = Config::load();
    let mut app = App { cfg, dir: dir.canonicalize().unwrap_or(dir), id: chats::new_id(), title: String::new(), lines: Vec::new(), files: Vec::new(), ed: Editor::default(), armed: None };
    app.refresh_extra();
    let _raw = Raw::on()?;
    w("\x1b[2J\x1b[H");
    app.header();
    if let Some(f) = first_file {
        command(&mut app, &format!("/open {}", f.display()));
    }
    if resume {
        command(&mut app, "/resume 1");
    }
    loop {
        w("\r\n");
        let mut ed = std::mem::take(&mut app.ed);
        let mut armed = app.armed.take();
        let got = read_line(&mut ed, &mut armed);
        app.armed = armed;
        let text = match got {
            Got::Exit => break,
            Got::Line(t) => t,
        };
        ed.push_history(&text);
        app.ed = ed;
        w("\r\x1b[J");
        let text = text.trim().to_string();
        if text.is_empty() {
            continue;
        }
        say(&format!("{ORANGE}❯{RST} {}", text.replace('\n', "\r\n  ")));
        if text.starts_with('/') {
            if command(&mut app, &text) {
                break;
            }
        } else {
            run_turn(&mut app, &text);
        }
    }
    app.persist();
    Ok(())
}
