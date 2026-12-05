// Kryptx desktop: the React UI (../web) in a native window, the Rust engine behind it.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use kryptx::{ai_bridge, chat_ext, chats, config, mcp, plugins, skills};
use serde::Serialize;
use serde_json::json;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;

struct Chat {
    id: String,
    title: String,
    lines: Vec<chats::SavedLine>,
    pending: String,
}

struct Inner {
    cfg: config::Config,
    dir: PathBuf,
    chat: Chat,
    running: bool,
}

struct App(Arc<Mutex<Inner>>);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct StateOut {
    version: String,
    provider: String,
    model: String,
    endpoint: String,
    perm: String,
    thinking: bool,
    dir: String,
    needs_key: bool,
    welcomed: bool,
    runtime: String,
}

fn needs_key(c: &config::Config) -> bool {
    c.api_key.is_empty() && !["ollama", "lmstudio", "llamacpp"].contains(&c.provider.as_str())
}

fn state_of(i: &Inner) -> StateOut {
    StateOut {
        version: env!("CARGO_PKG_VERSION").to_string(),
        provider: i.cfg.provider.clone(),
        model: i.cfg.model.clone(),
        endpoint: i.cfg.endpoint.clone(),
        perm: i.cfg.perm.clone(),
        thinking: i.cfg.thinking,
        dir: i.dir.display().to_string(),
        needs_key: needs_key(&i.cfg),
        welcomed: i.cfg.welcomed,
        runtime: ai_bridge::runtime_name().to_string(),
    }
}

/// Same line codes the terminal chat saves: 0 you, 1 text, 2 step, 3 result, 6 error, 8 thought.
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

fn strip_ansi(s: &str) -> String {
    let mut out = String::new();
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\x1b' {
            if it.peek() == Some(&'[') {
                it.next();
                for d in it.by_ref() {
                    if d.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
        } else {
            out.push(c);
        }
    }
    out.replace('\r', "")
}

fn persist(c: &Chat) {
    if c.lines.is_empty() {
        return;
    }
    chats::save(&chats::Chat { id: c.id.clone(), title: c.title.clone(), updated: chats::now(), lines: c.lines.clone() });
}

fn reset_ask() {
    let d = ai_bridge::ask_dir();
    for f in ["request.json", "answer", "always.txt"] {
        let _ = std::fs::remove_file(d.join(f));
    }
}

#[tauri::command]
fn get_state(app: State<App>) -> StateOut {
    state_of(&app.0.lock().unwrap())
}

#[tauri::command]
fn set_setting(app: State<App>, key: String, value: String) -> Result<StateOut, String> {
    let mut i = app.0.lock().unwrap();
    match key.as_str() {
        "provider" => {
            let (e, m) = config::preset(&value);
            i.cfg.provider = value;
            i.cfg.endpoint = e.into();
            i.cfg.model = m.into();
        }
        "model" => i.cfg.model = value,
        "endpoint" => i.cfg.endpoint = value,
        "api_key" => i.cfg.api_key = value,
        "perm" if ["ask", "auto", "yolo"].contains(&value.as_str()) => i.cfg.perm = value,
        "thinking" => i.cfg.thinking = value == "1",
        "welcomed" => i.cfg.welcomed = value == "1",
        "dir" => {
            let p = PathBuf::from(value.trim());
            if !p.is_dir() {
                return Err(format!("not a folder: {}", p.display()));
            }
            i.dir = p.canonicalize().unwrap_or(p);
        }
        other => return Err(format!("unknown setting {other}")),
    }
    i.cfg.save();
    Ok(state_of(&i))
}

#[tauri::command]
fn send(app: State<App>, handle: AppHandle, prompt: String, files: Vec<String>) -> Result<(), String> {
    let (cfg, dir, session) = {
        let mut i = app.0.lock().unwrap();
        if i.running {
            return Err("the agent is still working".into());
        }
        if needs_key(&i.cfg) {
            return Err(format!("no API key for {}: add it in Settings", i.cfg.provider));
        }
        i.running = true;
        if i.chat.title.is_empty() {
            i.chat.title = prompt.lines().next().unwrap_or("").chars().take(48).collect();
        }
        i.chat.lines.push(chats::SavedLine { k: 0, t: prompt.clone() });
        (i.cfg.clone(), i.dir.clone(), chats::session_path(&i.chat.id))
    };
    let _ = std::fs::remove_file(ai_bridge::ask_dir().join("request.json"));
    let _ = std::fs::remove_file(ai_bridge::ask_dir().join("answer"));
    let inner = app.0.clone();
    let files: Vec<PathBuf> = files.into_iter().map(PathBuf::from).collect();

    // permission requests from the engine
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    {
        let (stop, h) = (stop.clone(), handle.clone());
        std::thread::spawn(move || {
            let mut last = String::new();
            while !stop.load(std::sync::atomic::Ordering::SeqCst) {
                match std::fs::read_to_string(ai_bridge::ask_dir().join("request.json")) {
                    Ok(raw) if raw != last => {
                        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
                            let _ = h.emit("kx", json!({"t": "ask", "tool": v["tool"], "what": v["what"]}));
                        }
                        last = raw;
                    }
                    Err(_) => last.clear(),
                    _ => {}
                }
                std::thread::sleep(std::time::Duration::from_millis(120));
            }
        });
    }

    std::thread::spawn(move || {
        let (sink_inner, sink_handle) = (inner.clone(), handle.clone());
        let res = ai_bridge::run_in_project(&cfg, &prompt, &files, &session, &dir, move |c| {
            let _ = sink_handle.emit("kx", json!({"t": "out", "text": c}));
            let mut i = sink_inner.lock().unwrap();
            i.chat.pending.push_str(&c);
            while let Some(p) = i.chat.pending.find('\n') {
                let line: String = i.chat.pending.drain(..=p).collect();
                let line = line.trim_end_matches(['\n', '\r']).to_string();
                if !line.trim().is_empty() {
                    let k = classify(&line);
                    i.chat.lines.push(chats::SavedLine { k, t: line });
                }
            }
        });
        stop.store(true, std::sync::atomic::Ordering::SeqCst);
        {
            let mut i = inner.lock().unwrap();
            let tail = std::mem::take(&mut i.chat.pending);
            if !tail.trim().is_empty() {
                i.chat.lines.push(chats::SavedLine { k: 1, t: tail.trim_end().to_string() });
            }
            i.running = false;
            persist(&i.chat);
        }
        let _ = handle.emit("kx", json!({"t": "done", "error": res.err()}));
    });
    Ok(())
}

#[tauri::command]
fn cancel() {
    ai_bridge::cancel();
}

#[tauri::command]
fn answer(value: String) {
    let v = match value.as_str() {
        "y" | "a" => value,
        _ => "n".to_string(),
    };
    let _ = std::fs::write(ai_bridge::ask_dir().join("answer"), v);
}

#[tauri::command]
fn list_chats() -> Vec<serde_json::Value> {
    chats::list().into_iter().map(|m| json!({"id": m.id, "title": m.title, "updated": m.updated})).collect()
}

#[tauri::command]
fn load_chat(app: State<App>, id: String) -> Vec<serde_json::Value> {
    let mut i = app.0.lock().unwrap();
    persist(&i.chat);
    match chats::load(&id) {
        Some(c) => {
            i.chat = Chat { id: c.id, title: c.title, lines: c.lines.clone(), pending: String::new() };
            c.lines.iter().map(|l| json!({"k": l.k, "t": l.t})).collect()
        }
        None => Vec::new(),
    }
}

#[tauri::command]
fn new_chat(app: State<App>) {
    let mut i = app.0.lock().unwrap();
    persist(&i.chat);
    i.chat = Chat { id: chats::new_id(), title: String::new(), lines: Vec::new(), pending: String::new() };
    reset_ask();
}

fn parse_words(s: &str) -> Vec<String> {
    s.split_whitespace().map(String::from).collect()
}

#[tauri::command]
fn ext_cmd(app: State<App>, action: String, arg: String) -> Result<String, String> {
    let dir = app.0.lock().unwrap().dir.clone();
    let home = config::data_dir();
    let arg = arg.trim();
    let text = match action.as_str() {
        "skills" => chat_ext::skills_cmd(&home, &dir, ""),
        "skill-install" => chat_ext::install_skill(&home.join("skills"), arg)?,
        "skill-remove" => {
            if skills::delete_user(&home.join("skills"), arg) {
                format!("removed skill {arg}")
            } else {
                format!("no user skill called {arg}")
            }
        }
        "plugins" => chat_ext::plugin_list(&home),
        "plugin-install" => {
            let st = plugins::stage(&home, arg)?;
            let msg = format!("installed plugin {} {}: {}", st.plugin.name, st.plugin.version, st.contents.summary());
            plugins::commit(&home, &st)?;
            msg
        }
        "plugin-remove" => plugins::remove(&home, arg).map(|_| format!("removed plugin {arg}"))?,
        "mcp" => chat_ext::mcp_cmd(&home, &dir, ""),
        "mcp-tools" => {
            let t = mcp::tools_text(&home, Some(&dir));
            if t.trim().is_empty() { "no MCP servers configured".to_string() } else { t }
        }
        "mcp-add" => {
            let w = parse_words(arg);
            if w.len() < 2 {
                return Err("give a name and a command, e.g.  files npx -y @modelcontextprotocol/server-filesystem .".into());
            }
            mcp::add_server(&home.join("mcp.json"), &w[0], &w[1], &w[2..])?;
            format!("added MCP server {}", w[0])
        }
        "mcp-remove" => match mcp::remove_server(&home.join("mcp.json"), arg)? {
            true => format!("removed MCP server {arg}"),
            false => format!("no MCP server {arg} in the user config"),
        },
        "hooks" => chat_ext::hooks_cmd(&home, &dir, ""),
        "memory" => chat_ext::memory_cmd(&home, &dir),
        "trust" => chat_ext::trust_cmd(&home, &dir),
        other => return Err(format!("unknown action {other}")),
    };
    Ok(strip_ansi(&text))
}

/// Newest .html file in the project folder (or one level below), for the live preview.
fn newest_html(dir: &Path) -> Option<PathBuf> {
    let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
    let mut visit = |d: &Path| {
        if let Ok(rd) = std::fs::read_dir(d) {
            for e in rd.flatten() {
                let p = e.path();
                if p.extension().map_or(false, |x| x.eq_ignore_ascii_case("html") || x.eq_ignore_ascii_case("htm")) {
                    if let Ok(t) = e.metadata().and_then(|m| m.modified()) {
                        if best.as_ref().map_or(true, |(bt, _)| t > *bt) {
                            best = Some((t, p));
                        }
                    }
                }
            }
        }
    };
    visit(dir);
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().into_owned();
            if p.is_dir() && !name.starts_with('.') && name != "node_modules" && name != "target" {
                visit(&p);
            }
        }
    }
    best.map(|(_, p)| p)
}

#[tauri::command]
fn preview(app: State<App>) -> String {
    let dir = app.0.lock().unwrap().dir.clone();
    newest_html(&dir)
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|t| t.chars().take(2_000_000).collect())
        .unwrap_or_default()
}

#[tauri::command]
async fn pick_files(handle: AppHandle) -> String {
    handle
        .dialog()
        .file()
        .blocking_pick_files()
        .map(|v| v.into_iter().filter_map(|f| f.into_path().ok()).map(|p| p.display().to_string()).collect::<Vec<_>>().join("\n"))
        .unwrap_or_default()
}

fn main() {
    let mut cfg = config::Config::load();
    if !["ask", "auto", "yolo"].contains(&cfg.perm.as_str()) {
        cfg.perm = "ask".into();
    }
    // project folder: the first argument if it is a folder (kryptx-desktop <folder>), else the user's home folder
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from).filter(|d| d.is_dir());
    let dir = std::env::args().nth(1).map(PathBuf::from).filter(|d| d.is_dir()).or(home).or_else(|| std::env::current_dir().ok()).unwrap_or_else(|| PathBuf::from("."));
    let dir = dir.canonicalize().unwrap_or(dir);
    reset_ask();
    let state = App(Arc::new(Mutex::new(Inner { cfg, dir, chat: Chat { id: chats::new_id(), title: String::new(), lines: Vec::new(), pending: String::new() }, running: false })));
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(state)
        .invoke_handler(tauri::generate_handler![get_state, set_setting, send, cancel, answer, list_chats, load_chat, new_chat, ext_cmd, preview, pick_files])
        .setup(|app| {
            let _ = app.get_webview_window("main");
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running Kryptx");
}
