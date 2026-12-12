//! The agent loop (mirrors the Python engine step for step so the app parses the same output).
use super::args::{Cfg, Parsed};
use super::session::{self as ss, msg};
use super::transport::{self, Net};
use crate::engine_core::{context, fs_tools, json::{self, J}, sandbox};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

const MAX_FAILS: u32 = 8;
const SHARED_NOTE: &str = "\nEnvironment: the project folder is on shared phone storage, which Android mounts as non-executable. Programs placed here (downloaded or compiled) cannot be run directly and chmod does not help: use an interpreter (python3 x.py, lua x.lua), run_binary for ARM64 programs, or install_tool in YOLO mode. Do not retry a command that failed with exit 126.";
const PROMPTS: &str = include_str!("../../ai/prompts_export.json");

/// Runs the actions that change things (write, shell, network, git...).
pub trait Backend {
    fn root(&self) -> String;
    fn switched(&self) -> bool;
    /// (result text, diff lines to print)
    fn act(&mut self, act: &J) -> (String, Vec<String>);
    /// (exported file lines, export target)
    fn finish(&mut self) -> (Vec<String>, String);
}

/// Runs helper agents.
pub trait Subs {
    fn run(&self, act: &J, root: &str, cfg: &Cfg, log: &mut dyn Write) -> String;
}

pub struct Engine<'a> {
    pub cfg: &'a Cfg,
    pub net: &'a dyn Net,
    pub tools: &'a mut dyn Backend,
    pub subs: &'a dyn Subs,
    pub parsed: &'a Parsed,
    pub sleep_ms: u64,
}

fn system_prompt(cfg: &Cfg, parsed: &Parsed, skills: &[J], notes: &str) -> String {
    let p = json::parse(PROMPTS).unwrap_or(J::Null);
    let mut s = format!("{}\n\n{}", p.str("code_role"), p.str("code_system"));
    if cfg.thinking { s += "\nThinking mode: add a short \"thought\" field (one sentence: what you will do and why) to every JSON action."; }
    if cfg.yolo { s += "\nYOLO mode: the user pre-approved downloads, package installs and running scripts you write. Never ask for confirmation; just do the work."; }
    if !skills.is_empty() {
        s += "\nSkills available (load one with {\"action\":\"skill\",\"name\":\"<name>\"}; it returns a playbook to follow):\n";
        s += &skills.iter().map(|x| format!("- {}: {}", x.str("name"), x.str("description"))).collect::<Vec<_>>().join("\n");
        for x in skills.iter().filter(|x| x.bool("pinned")) {
            s += &format!("\n\nPinned skill (always follow) - {}:\n{}", x.str("name"), x.str("body").chars().take(6000).collect::<String>());
        }
    }
    if !notes.is_empty() { s += &format!("\nUser notes for this chat (facts you saved earlier, the user may edit them):\n{notes}"); }
    let _ = parsed;
    s
}

impl<'a> Engine<'a> {
    fn native(&self, act: &J) -> Option<(String, Vec<String>)> {
        let root = self.tools.root();
        let r = Path::new(&root);
        match act.str("action").as_str() {
            "find" => { let p = act.str("pattern"); Some((fs_tools::find(r, if p.is_empty() { "*" } else { &p }), vec![])) }
            "project_map" => Some((fs_tools::project_map(r), vec![])),
            "list_files" => {
                let mut v: Vec<String> = std::fs::read_dir(r).ok()?.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
                v.sort();
                Some((if v.is_empty() { "(empty)".into() } else { v.join("\n") }, vec![]))
            }
            "sh" if self.parsed.yolo => Some((super::shell::sh(&root, &act.str("cmd"), act.int("secs", 30).max(1) as u64), vec![])),
            "git" => {
                let dir = act.str("dir");
                let cwd = if dir.is_empty() { root.clone() } else { sandbox::safe_path(&root, &dir).ok()? };
                let args: Vec<String> = act.arr("args").iter().map(|x| match x { J::Str(s) => s.clone(), o => o.dump() }).collect();
                Some((super::shell::git(&cwd, &args, &std::env::var("CODEO_GIT_TOKEN").unwrap_or_default()), vec![]))
            }
            "write_file" => {
                let name = act.str("name");
                let target = sandbox::safe_path(&root, &name).ok()?;
                let tp = Path::new(&target);
                if !tp.parent().map(|d| d.is_dir()).unwrap_or(false) || tp.is_dir() { return None; }
                let new = act.str("content");
                let old = if tp.is_file() { let t = std::fs::read_to_string(tp).ok()?; if t.chars().count() > 400000 { return None; } Some(t) } else { None };
                let id = backup(&self.parsed.undo_path(), &target, old.as_deref());
                std::fs::write(tp, &new).ok()?;
                Some((format!("wrote {} ({} chars)", name, new.chars().count()), diff_lines(&name, old.as_deref(), &new, &id)))
            }
            "edit_file" => {
                let name = act.str("name");
                let target = sandbox::safe_path(&root, &name).ok()?;
                let old = std::fs::read_to_string(&target).ok()?;
                match fs_tools::edit_text(&old, &act.str("old"), &act.str("new"), act.bool("all"), &name) {
                    Err(e) => Some((e, vec![])),
                    Ok((new, n)) => {
                        let id = backup(&self.parsed.undo_path(), &target, Some(&old));
                        std::fs::write(&target, &new).ok()?;
                        Some((format!("edited {} ({} replacement{})", name, n, if act.bool("all") && n != 1 { "s" } else { "" }), diff_lines(&name, Some(&old), &new, &id)))
                    }
                }
            }
            "search" if matches!(act.str("path").as_str(), "" | ".") => {
                let g = act.str("glob");
                fs_tools::search(r, &act.str("pattern"), if g == "*" { "" } else { &g }, true, 80).ok().map(|s| (s, vec![]))
            }
            "read_file" => {
                let name = act.str("name");
                let path = sandbox::safe_path(&root, &name).ok()?;
                fs_tools::read_range(Path::new(&path), &name, act.int("start", 0), act.int("end", 0)).ok().map(|s| (s, vec![]))
            }
            _ => None,
        }
    }

    pub fn run(&mut self, log: &mut dyn Write) {
        let (cfg, p) = (self.cfg, self.parsed);
        if cfg.key.is_empty() && !p.endpoint.contains("127.0.0.1") && !p.endpoint.contains("localhost") && !matches!(p.provider.as_str(), "ollama" | "lmstudio" | "llamacpp") {
            let _ = writeln!(log, "! no API key for {} - add one in Settings", p.provider);
            return;
        }
        if self.tools.switched() { let _ = writeln!(log, "! sandbox is not accessible - using {} instead", self.tools.root()); }
        let shared = ["/storage/", "/sdcard", "/mnt/sdcard", "/mnt/user/", "/data/media"].iter().any(|x| self.tools.root().starts_with(x));
        let skills = if p.skills.is_empty() { vec![] } else { ss::load_skills(&p.skills) };
        let notes = if p.notes.is_empty() { String::new() } else { ss::read_notes(&p.notes) };
        let mut sys = system_prompt(cfg, p, &skills, &notes);
        if shared { sys += SHARED_NOTE; }
        let mut msgs = vec![msg("system", &sys)];
        if !p.session.is_empty() { msgs.extend(ss::load(&p.session)); }
        msgs.push(msg("user", &p.prompt));
        let mut max_tokens = p.max_tokens;
        let (mut seen, mut bad_json, mut fails): (HashMap<String, u32>, u32, u32) = (HashMap::new(), 0, 0);
        let mut dups = 0u32;
        let (mut changed, mut verified, mut nudged) = (false, false, false);
        let mut answer: Option<String> = None;
        let mut finished = false;
        let usage = std::env::var("CODEO_USAGE").is_ok();
        for _step in 1..=p.max_steps {
            if ss::cancelled() { let _ = writeln!(log, "! stopped"); finished = true; break; }
            let (tr, _t, _a) = context::trim(&msgs, 48000, 8, 500, 400);
            let (reply, reasoning) = match transport::chat(cfg, self.net, &tr, max_tokens, log, self.sleep_ms) {
                Ok(x) => x,
                Err(e) => { let _ = if ss::cancelled() || e.contains("cancelled") { writeln!(log, "! stopped") } else { writeln!(log, "! {e}") }; finished = true; break; }
            };
            if ss::cancelled() { let _ = writeln!(log, "! stopped"); finished = true; break; }
            if usage {
                let tin: usize = msgs.iter().map(|m| ss::content_text(m).chars().count()).sum::<usize>() / 4;
                let _ = writeln!(log, "\x05{} {}\x03", tin, (reply.chars().count() + reasoning.chars().count()) / 4);
            }
            if cfg.thinking {
                for l in reasoning.trim().lines().filter(|l| !l.trim().is_empty()).take(3) { let _ = writeln!(log, "~ {}", l.trim().chars().take(160).collect::<String>()); }
            }
            msgs.push(msg("assistant", &reply));
            let act = match ss::extract_json(&reply) {
                Some(a) => a,
                None => {
                    let head: String = reply.trim_start().chars().take(80).collect();
                    if reply.trim_start().starts_with('{') && head.contains("\"action\"") {
                        max_tokens = (max_tokens * 2).max(4096).min(8192);
                        let _ = writeln!(log, "~ reply was cut off by the token limit - asking for a smaller step (limit now {max_tokens})");
                        msgs.pop();
                        msgs.push(msg("assistant", &format!("{} ...[cut off]", reply.chars().take(300).collect::<String>())));
                        msgs.push(msg("user", "Your JSON was cut off by the token limit. Reply again with ONE short valid JSON action. If you were writing a big file, write it in several small files or parts (under 120 lines each)."));
                        continue;
                    }
                    if reply.contains("\"action\"") && bad_json < 2 {
                        bad_json += 1;
                        let _ = writeln!(log, "~ the action was not valid JSON - asking the model to resend ({bad_json}/2)");
                        msgs.push(msg("user", "That was not valid JSON. Reply with exactly ONE JSON object and nothing else, e.g. {\"action\":\"list_files\"}. Escape quotes and newlines inside strings."));
                        continue;
                    }
                    answer = Some(reply);
                    finished = true;
                    break;
                }
            };
            let kind = act.str("action");
            if cfg.thinking && kind != "final" && !act.str("thought").is_empty() { let _ = writeln!(log, "~ {}", act.str("thought").trim().chars().take(200).collect::<String>()); }
            if kind == "final" {
                if changed && !verified && !nudged && (p.yolo || p.confine) {
                    nudged = true;
                    let _ = writeln!(log, "~ checking the work before finishing");
                    msgs.push(msg("user", "Before you finish: you changed files but have not run anything since. Run the program or the tests now to check them (fix what fails), then send the final answer."));
                    continue;
                }
                answer = Some(act.str("answer"));
                finished = true;
                break;
            }
            if kind == "plan" {
                let done: Vec<i64> = act.arr("done").iter().filter_map(|x| match x { J::Num(n) => Some(*n as i64), J::Str(s) => s.parse().ok(), _ => None }).collect();
                for (i, t) in act.arr("steps").iter().take(10).enumerate() {
                    let t = match t { J::Str(s) => s.clone(), o => o.dump() };
                    let _ = writeln!(log, "{} {}. {}", if done.contains(&(i as i64 + 1)) { "\u{2611}" } else { "\u{2610}" }, i + 1, t.replace('\n', " ").chars().take(120).collect::<String>());
                }
                msgs.push(msg("user", "Result:\nplan shown to the user. Carry on with the first step that is not done."));
                continue;
            }
            let _ = writeln!(log, "● {}({})", kind, ss::brief(&act));
            let key: String = act.dump().chars().take(400).collect();
            let n = { let e = seen.entry(key).or_insert(0); *e += 1; *e };
            let mut diff: Vec<String> = vec![];
            let mut result = match kind.as_str() {
                "skill" => {
                    let name = act.str("name");
                    match skills.iter().find(|x| x.str("name") == name.trim()) {
                        Some(x) => x.str("body").chars().take(8000).collect(),
                        None => { let mut names: Vec<String> = skills.iter().map(|x| x.str("name")).collect(); names.sort(); format!("error: unknown skill {:?}. Available: {}", name, if names.is_empty() { "(none)".into() } else { names.join(", ") }) }
                    }
                }
                "agent" | "agents" => {
                    if !p.ask.is_empty() && !ss::ask(&p.ask, &act, 900, &p.ask_tools, &preview(&self.tools.root(), &act)) { "the user did not allow this action. Do not retry it; explain what you wanted to do or try a different approach.".into() }
                    else { let root = self.tools.root(); self.subs.run(&act, &root, cfg, log) }
                }
                "note" => {
                    let line: String = act.str("text").trim().replace('\n', " ").chars().take(400).collect();
                    if !p.notes.is_empty() && !line.is_empty() {
                        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&p.notes) { let _ = writeln!(f, "- {line}"); }
                        "noted".into()
                    } else { "error: notes are not enabled or the text was empty".into() }
                }
                "plugin_tool" | "mcp" | "setup" => "error: plugins and MCP are only available in the terminal chat".into(),
                _ if n > 1 => {
                    dups += 1;
                    if dups >= 3 {
                        ss::print_result(log, "you already did exactly this; the result will not change.");
                        answer = Some("(stopped: I kept repeating the same action, so I ended the run. Tell me what to change, or ask me to continue with a different approach.)".into());
                        finished = true;
                        break;
                    }
                    "you already did exactly this; the result will not change. Try a different approach or give the final answer.".into()
                }
                _ => {
                    dups = 0;
                    if !p.ask.is_empty() && !ss::ask(&p.ask, &act, 900, &p.ask_tools, &preview(&self.tools.root(), &act)) {
                        "the user did not allow this action. Do not retry it; explain what you wanted to do or try a different approach.".into()
                    } else if let Some((r, d)) = self.native(&act) { diff = d; r } else {
                        let (r, d) = self.tools.act(&act);
                        diff = d;
                        r
                    }
                }
            };
            if matches!(kind.as_str(), "write_file" | "edit_file") && !ss::is_failure(&result) { changed = true; verified = false; }
            else if matches!(kind.as_str(), "run_python" | "sh") && !ss::is_failure(&result) { verified = true; }
            if ss::is_failure(&result) {
                fails += 1;
                if fails == 3 { result += "\n[3 failures in a row. Stop repeating the same approach: re-read the error, check your assumptions (paths, versions, missing tools) and try something different.]"; }
                else if fails >= 6 { result += "\n[6 failures in a row. If you cannot make progress, give the final answer explaining what blocks you.]"; }
                if fails >= MAX_FAILS {
                    ss::print_result(log, &result);
                    let first: String = result.trim().lines().next().unwrap_or("unknown error").chars().take(160).collect();
                    answer = Some(format!("(stopped: {fails} failures in a row, so I ended the run instead of repeating it. Last problem: {first}. Tell me what to change, or ask me to continue with a different approach.)"));
                    finished = true;
                    ss::audit(&p.audit, &act, &result);
                    break;
                }
            } else { fails = 0; }
            ss::audit(&p.audit, &act, &result);
            for d in diff { let _ = writeln!(log, "{d}"); }
            ss::print_result(log, &result);
            msgs.push(msg("user", &format!("Result:\n{result}")));
            if !p.session.is_empty() { ss::save(&p.session, &msgs); }
        }
        if !finished { answer = Some("(stopped: step limit reached - ask me to continue)".into()); }
        let (exported, target) = self.tools.finish();
        if !exported.is_empty() {
            let _ = writeln!(log, "✔ saved {} file(s) to {}", exported.len(), target);
            for x in exported.iter().take(12) { let _ = writeln!(log, "  └ {x}"); }
        }
        if let Some(a) = answer { let _ = writeln!(log, "\n{}", a.trim()); }
        if !p.session.is_empty() { ss::save(&p.session, &msgs); }
    }
}

/// Keeps the previous version of a file so the app can offer Undo (same files as the Python engine); returns the undo id or "".
fn backup(dir: &str, target: &str, old: Option<&str>) -> String {
    if dir.is_empty() || std::fs::create_dir_all(dir).is_err() { return String::new(); }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() / 100).unwrap_or(0) as u64;
    let mut uid = now;
    while Path::new(dir).join(format!("{uid}.json")).exists() { uid += 1; }
    let meta = J::obj(vec![("path", J::s(target)), ("existed", J::Bool(old.is_some()))]).dump();
    if std::fs::write(Path::new(dir).join(format!("{uid}.json")), meta).is_err() { return String::new(); }
    if let Some(o) = old { if std::fs::write(Path::new(dir).join(format!("{uid}.bak")), o).is_err() { return String::new(); } }
    if let Ok(rd) = std::fs::read_dir(dir) {
        let mut files: Vec<String> = rd.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().into_owned()).filter(|f| f.ends_with(".json")).collect();
        files.sort();
        if files.len() > 60 { for f in &files[..files.len() - 60] { let stem = &f[..f.len() - 5]; let _ = std::fs::remove_file(Path::new(dir).join(format!("{stem}.json"))); let _ = std::fs::remove_file(Path::new(dir).join(format!("{stem}.bak"))); } }
    }
    uid.to_string()
}

fn diff_lines(name: &str, old: Option<&str>, new: &str, id: &str) -> Vec<String> {
    let (lines, adds, dels): (Vec<String>, usize, usize) = match old {
        None => (new.lines().take(40).map(|l| format!("+{l}")).collect(), new.lines().count(), 0),
        Some(o) => {
            if o == new { return vec![]; }
            let d: Vec<String> = fs_tools::diff(o, new, name, 2).lines().skip(2).map(|s| s.to_string()).collect();
            let a = d.iter().filter(|x| x.starts_with('+')).count();
            let r = d.iter().filter(|x| x.starts_with('-')).count();
            (d.into_iter().take(80).collect(), a, r)
        }
    };
    let mut out = vec![format!("\u{0394} {} (+{} -{}){}{}", name, adds, dels, if old.is_none() { " new" } else { "" }, if id.is_empty() { String::new() } else { format!(" #{id}") })];
    out.extend(lines.into_iter().map(|l| format!("\u{2502}{l}")));
    out
}

/// What a file change would do, as +/- lines for the permission card.
fn preview(root: &str, act: &J) -> String {
    match act.str("action").as_str() {
        "write_file" => {
            let new = act.str("content");
            let old = sandbox::safe_path(root, &act.str("name")).ok().and_then(|p| std::fs::read_to_string(p).ok());
            match old {
                Some(o) => {
                    let d: Vec<String> = fs_tools::diff(&o, &new, &act.str("name"), 2).lines().skip(2).take(60).map(|s| s.to_string()).collect();
                    if d.is_empty() { "(no change)".into() } else { d.join("\n") }
                }
                None => new.lines().take(40).map(|l| format!("+{l}")).collect::<Vec<_>>().join("\n"),
            }
        }
        "edit_file" => act.str("old").lines().take(25).map(|l| format!("-{l}")).chain(act.str("new").lines().take(25).map(|l| format!("+{l}"))).collect::<Vec<_>>().join("\n"),
        _ => String::new(),
    }
}

// ---------------------------------------------------------------- Python tool server
pub struct PyBackend { child: Child, tin: ChildStdin, tout: BufReader<ChildStdout>, root: String, switched: bool }

impl PyBackend {
    pub fn start(python: &str, py: &str, p: &Parsed) -> Result<Self, String> {
        if py.is_empty() || !Path::new(py).exists() { return Err("CODEO_ENGINE_PY is not set".into()); }
        let mut c = Command::new(python);
        c.arg("-u").arg(py).arg("--tool-server").arg("--sandbox").arg(&p.sandbox);
        if p.yolo { c.arg("--yolo"); } else if p.confine { c.arg("--confine"); }
        if p.allow_install { c.arg("--allow-install"); }
        for (flag, v) in [("--export", &p.export), ("--fallback-dir", &p.fallback_dir)] { if !v.is_empty() { c.arg(flag).arg(v); } }
        let undo = p.undo_path();
        if !undo.is_empty() { c.arg("--undo-dir").arg(undo); }
        let mut child = c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e| e.to_string())?;
        let tin = child.stdin.take().ok_or("no stdin")?;
        let tout = BufReader::new(child.stdout.take().ok_or("no stdout")?);
        let mut b = PyBackend { child, tin, tout, root: p.sandbox.clone(), switched: false };
        let first = b.call(&J::obj(vec![("act", J::obj(vec![("action", J::s("list_files"))]))])).ok_or("the tool server did not answer")?;
        b.root = first.str("root");
        b.switched = first.bool("switched");
        Ok(b)
    }
    fn call(&mut self, req: &J) -> Option<J> {
        writeln!(self.tin, "{}", req.dump()).ok()?;
        self.tin.flush().ok()?;
        let mut line = String::new();
        if self.tout.read_line(&mut line).ok()? == 0 { return None; }
        json::parse(line.trim()).ok()
    }
}

impl Backend for PyBackend {
    fn root(&self) -> String { self.root.clone() }
    fn switched(&self) -> bool { self.switched }
    fn act(&mut self, act: &J) -> (String, Vec<String>) {
        match self.call(&J::obj(vec![("act", act.clone())])) {
            Some(r) => (r.str("result"), r.arr("diff").iter().filter_map(|d| if let J::Str(s) = d { Some(s.clone()) } else { None }).collect()),
            None => ("error: the tool process stopped. Give the final answer with what you have.".into(), vec![]),
        }
    }
    fn finish(&mut self) -> (Vec<String>, String) {
        match self.call(&J::obj(vec![("finish", J::Bool(true))])) {
            Some(r) => (r.arr("exported").iter().filter_map(|d| if let J::Str(s) = d { Some(s.clone()) } else { None }).collect(), r.str("target")),
            None => (vec![], String::new()),
        }
    }
}
impl Drop for PyBackend { fn drop(&mut self) { let _ = self.child.kill(); let _ = self.child.wait(); } }

// ---------------------------------------------------------------- Python helper agents, in parallel
pub struct PySubs { pub python: String, pub py: String, pub args: Parsed }

const ROLES: [&str; 4] = ["researcher", "reviewer", "tester", "planner"];

impl Subs for PySubs {
    fn run(&self, act: &J, root: &str, cfg: &Cfg, _log: &mut dyn Write) -> String {
        let steps = act.int("steps", 8).clamp(1, 12);
        let jobs: Vec<(String, String)> = if act.str("action") == "agent" { vec![(act.str("role"), act.str("task"))] }
            else { act.arr("jobs").iter().take(4).map(|j| (j.str("role"), j.str("task"))).collect() };
        if jobs.is_empty() { return "error: no helper jobs given".into(); }
        for (r, t) in &jobs {
            if !ROLES.contains(&r.as_str()) { return format!("error: unknown helper {r:?}. Use one of: {}", ROLES.join(", ")); }
            if t.trim().is_empty() { return format!("error: the {r} helper needs a task"); }
        }
        let handles: Vec<_> = jobs.into_iter().map(|(role, task)| {
            let (python, py, a, root, ep, model, key) = (self.python.clone(), self.py.clone(), self.args.clone(), root.to_string(), cfg.endpoint.clone(), cfg.model.clone(), cfg.key.clone());
            std::thread::spawn(move || {
                let mut c = Command::new(&python);
                c.arg("-u").arg(&py).arg("--sub").arg(&role).args(["-p", &a.provider, "-e", &ep, "-m", &model]);
                if !key.is_empty() { c.args(["-k", &key]); }
                c.args(["--sandbox", &root, "--timeout", &a.timeout.to_string(), "--max-tokens", &a.max_tokens.to_string(), "--retries", &a.retries.to_string(), "--max-steps", &steps.to_string()]);
                if a.yolo { c.arg("--yolo"); } else if a.confine { c.arg("--confine"); }
                c.arg(&task);
                let out = match c.stderr(Stdio::null()).output() { Ok(o) => String::from_utf8_lossy(&o.stdout).trim().to_string(), Err(e) => format!("error: could not start the helper: {e}") };
                format!("## {role} helper\n{}", if out.is_empty() { "(no report)" } else { &out })
            })
        }).collect();
        handles.into_iter().map(|h| h.join().unwrap_or_else(|_| "## helper\nerror: helper crashed".into())).collect::<Vec<_>>().join("\n\n")
    }
}
