//! Session file, notes, skills, audit, output formatting and the permission prompt (same files and formats as the Python engine).
use crate::engine_core::json::{self, J};
use std::io::Write;
use std::path::Path;

pub const KEEP: usize = 40;

pub fn msg(role: &str, content: &str) -> J { J::obj(vec![("role", J::s(role)), ("content", J::s(content))]) }

pub fn content_text(m: &J) -> String {
    match m.get("content") {
        Some(J::Str(s)) => s.clone(),
        Some(J::Arr(parts)) => parts.iter().map(|p| if p.str("type") == "text" { p.str("text") } else { "[image]".into() }).collect::<Vec<_>>().join(" "),
        _ => String::new(),
    }
}

pub fn load(path: &str) -> Vec<J> {
    let Ok(t) = std::fs::read_to_string(path) else { return vec![] };
    let Ok(J::Arr(v)) = json::parse(&t) else { return vec![] };
    let v: Vec<J> = v.into_iter().filter(|m| matches!(m.str("role").as_str(), "user" | "assistant")).collect();
    let n = v.len().saturating_sub(KEEP);
    v.into_iter().skip(n).map(|m| msg(&m.str("role"), &content_text(&m))).collect()
}

pub fn save(path: &str, msgs: &[J]) {
    let keep: Vec<J> = msgs.iter().filter(|m| m.str("role") != "system").map(|m| msg(&m.str("role"), &content_text(m).chars().take(4000).collect::<String>())).collect();
    let n = keep.len().saturating_sub(KEEP);
    let _ = std::fs::write(path, J::Arr(keep.into_iter().skip(n).collect()).dump());
}

pub fn read_notes(path: &str) -> String {
    let t = std::fs::read_to_string(path).unwrap_or_default();
    let c: Vec<char> = t.chars().collect();
    c[c.len().saturating_sub(4000)..].iter().collect::<String>().trim().to_string()
}

pub fn load_skills(path: &str) -> Vec<J> {
    std::fs::read_to_string(path).ok().and_then(|t| json::parse(&t).ok()).map(|j| j.arr("skills")).unwrap_or_default()
}

pub fn brief(act: &J) -> String {
    if act.str("action") == "codeo" { return act.arr("args").iter().map(|x| match x { J::Str(s) => s.clone(), o => o.dump() }).collect::<Vec<_>>().join(" "); }
    if act.str("action") == "sh" && !act.str("cmd").is_empty() {
        return act.str("cmd").trim().lines().collect::<Vec<_>>().join(" \u{23CE} ").chars().take(400).collect();
    }
    for k in ["name", "query", "url", "package", "pattern"] {
        let v = act.str(k);
        if !v.is_empty() { return v.chars().take(80).collect(); }
    }
    String::new()
}

pub fn print_result(log: &mut dyn Write, text: &str) {
    let t = if text.trim().is_empty() { "(no output)" } else { text.trim_end() };
    let lines: Vec<&str> = t.split('\n').collect();
    for (i, l) in lines.iter().take(14).enumerate() {
        let _ = writeln!(log, "{}{}", if i == 0 { "  └ " } else { "    " }, l.chars().take(200).collect::<String>());
    }
    if lines.len() > 14 { let _ = writeln!(log, "    … +{} more lines", lines.len() - 14); }
}

pub fn is_failure(result: &str) -> bool {
    let r: String = result.trim_start().chars().take(200).collect::<String>().to_lowercase();
    if r.starts_with("exit ") { return !r.starts_with("exit 0"); }
    ["error", "denied", "timeout", "unknown action"].iter().any(|p| r.starts_with(p))
}

pub fn audit(path: &str, act: &J, result: &str) {
    if path.is_empty() { return; }
    let ok = !["error", "denied", "blocked"].iter().any(|p| result.starts_with(p));
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let rec = J::obj(vec![("t", J::Num(t as f64)), ("action", J::s(act.str("action"))), ("what", J::s(brief(act).chars().take(160).collect::<String>())), ("ok", J::Bool(ok)),
        ("result", J::s(result.chars().take(160).collect::<String>().replace('\n', " ")))]);
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) { let _ = writeln!(f, "{}", rec.dump()); }
}

pub fn extract_json(text: &str) -> Option<J> {
    for (i, c) in text.char_indices() {
        if c != '{' { continue; }
        if let Ok((v @ J::Obj(_), _)) = json::parse_prefix(&text[i..]) {
            if v.get("action").is_some() { return Some(v); }
        }
    }
    None
}

pub fn cancelled() -> bool {
    std::env::var("CODEO_CANCEL_FILE").map(|f| !f.is_empty() && Path::new(&f).exists()).unwrap_or(false)
}

pub const ASK_TOOLS: [&str; 17] = ["sh", "write_file", "edit_file", "run_python", "install", "download", "unzip", "export", "setup", "mcp", "plugin_tool", "git", "pr", "agent", "agents", "run_binary", "install_tool"];
const GIT_READONLY: [&str; 5] = ["status", "diff", "log", "show", "rev-parse"];

pub fn runs_commands(act: &J) -> bool {
    let jobs = if act.str("action") == "agents" { act.arr("jobs") } else { vec![act.clone()] };
    jobs.iter().any(|j| j.str("role") == "tester")
}

pub fn describe(act: &J) -> String {
    let k = act.str("action");
    let c = |s: String, n: usize| s.chars().take(n).collect::<String>();
    match k.as_str() {
        "sh" => c(act.str("cmd"), 300),
        "write_file" => format!("{} ({} lines)", act.str("name"), act.str("content").matches('\n').count() + 1),
        "edit_file" => format!("{} (replace {} chars with {})", act.str("name"), act.str("old").chars().count(), act.str("new").chars().count()),
        "run_python" | "unzip" | "export" => { let n = act.str("name"); if n.is_empty() { act.get("names").map(|x| x.dump()).unwrap_or_default() } else { n } }
        "run_binary" => format!("run the program {}", act.str("name")),
        "install_tool" => format!("copy {} into the Termux home (~/.codeo/bin/{})", act.str("name"), act.str("as")),
        "agent" | "agents" => "start a helper that runs commands (tests)".into(),
        "git" => c(format!("git {}", act.arr("args").iter().map(|x| match x { J::Str(s) => s.clone(), o => o.dump() }).collect::<Vec<_>>().join(" ")), 250),
        "pr" => format!("open a pull request: {}", c(act.str("title"), 120)),
        "install" => format!("pip package {}", act.str("package")),
        "download" => c(act.str("url"), 200),
        _ => brief(act),
    }
}

/// Ask the app before a risky action: request.json out, `answer` file in (y / a / n), always.txt remembers "always".
pub fn ask(dir: &str, act: &J, wait_secs: u64, only: &[String], preview: &str) -> bool {
    let k = act.str("action");
    let readonly_git = k == "git" && act.arr("args").first().map(|a| GIT_READONLY.contains(&a.dump().trim_matches('"'))).unwrap_or(false);
    if !ASK_TOOLS.contains(&k.as_str()) || (!only.is_empty() && !only.contains(&k)) || readonly_git || ((k == "agent" || k == "agents") && !runs_commands(act)) { return true; }
    let always = std::fs::read_to_string(Path::new(dir).join("always.txt")).unwrap_or_default();
    if k != "setup" && always.lines().any(|l| l.trim() == k) { return true; }
    let _ = std::fs::create_dir_all(dir);
    let (req, ans) = (Path::new(dir).join("request.json"), Path::new(dir).join("answer"));
    let _ = std::fs::remove_file(&ans);
    let _ = std::fs::write(&req, J::obj(vec![("tool", J::s(k.clone())), ("what", J::s(describe(act))), ("preview", J::s(preview.chars().take(4000).collect::<String>()))]).dump());
    let t0 = std::time::Instant::now();
    let mut verdict = "n".to_string();
    while t0.elapsed().as_secs() < wait_secs {
        if cancelled() { break; }
        if ans.exists() {
            if let Ok(t) = std::fs::read_to_string(&ans) { verdict = t.trim().to_lowercase().chars().next().map(|c| c.to_string()).unwrap_or("n".into()); }
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    let _ = std::fs::remove_file(&req);
    let _ = std::fs::remove_file(&ans);
    if verdict == "a" && k != "setup" {
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(Path::new(dir).join("always.txt")) { let _ = writeln!(f, "{k}"); }
    }
    verdict == "y" || verdict == "a"
}
