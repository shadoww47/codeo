//! Native shell and git (what the Python tool server did for `sh` and `git`): same limits, same output shape.
use super::session::cancelled;
use crate::engine_core::sandbox;
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const GIT_OK: [&str; 23] = ["clone", "init", "status", "diff", "log", "show", "add", "commit", "branch", "checkout", "switch", "pull", "push", "fetch", "remote", "stash", "merge", "restore", "tag", "rev-parse", "config", "mv", "rm"];
const GIT_BAD_FLAGS: [&str; 8] = ["--force", "-f", "--force-with-lease", "--mirror", "--no-verify", "--delete", "-D", "--hard"];
const NO_TOKEN: &str = "no GitHub token is set. Ask the user to add one in Codeo (Settings > Connectors > GitHub); it stays encrypted on the phone.";

fn chars(s: &str, n: usize) -> String { s.chars().take(n).collect() }

/// Runs a command with a time limit; returns (exit code or None on timeout/cancel, stdout then stderr text).
fn run(mut c: Command, secs: u64) -> Result<(Option<i32>, String, bool), String> {
    let mut child = c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
    let (out, err) = (Arc::new(Mutex::new(Vec::<u8>::new())), Arc::new(Mutex::new(Vec::<u8>::new())));
    for (mut pipe, buf) in [(child.stdout.take().map(|p| Box::new(p) as Box<dyn Read + Send>), out.clone()), (child.stderr.take().map(|p| Box::new(p) as Box<dyn Read + Send>), err.clone())].into_iter().filter_map(|(p, b)| p.map(|p| (p, b))) {
        std::thread::spawn(move || {
            let mut chunk = [0u8; 4096];
            while let Ok(n) = pipe.read(&mut chunk) {
                if n == 0 { break; }
                if let Ok(mut b) = buf.lock() { if b.len() < 2_000_000 { b.extend_from_slice(&chunk[..n]); } }
            }
        });
    }
    let t0 = Instant::now();
    let (code, stopped) = loop {
        match child.try_wait() {
            Ok(Some(st)) => { std::thread::sleep(Duration::from_millis(30)); break (st.code(), false); }
            Ok(None) => {}
            Err(e) => return Err(e.to_string()),
        }
        if t0.elapsed().as_secs() >= secs || cancelled() { let _ = child.kill(); let _ = child.wait(); break (None, true); }
        std::thread::sleep(Duration::from_millis(25));
    };
    let text = |b: &Arc<Mutex<Vec<u8>>>| String::from_utf8_lossy(&b.lock().map(|x| x.clone()).unwrap_or_default()).into_owned();
    Ok((code, text(&out) + &text(&err), stopped))
}

pub fn exec_hint(res: String) -> String {
    if res.starts_with("exit 126") {
        return res + "\n[hint: this program cannot run from here. The project folder is on shared storage, which Android mounts as non-executable, so chmod does not help; or the file is for another CPU. Do not retry the same command. Options: run it through its interpreter (python3 x.py, lua x.lua); for a native ARM64 program use {\"action\":\"run_binary\",\"name\":\"path\",\"args\":[]}; in YOLO mode {\"action\":\"install_tool\",\"name\":\"path\",\"as\":\"tool\"} copies it into the Termux home; otherwise give the final answer and tell the user what to run in Termux.]";
    }
    if res.starts_with("exit 127") {
        return res + "\n[hint: command not found. Check the spelling and the folder, or install the tool first; do not retry the same command.]";
    }
    res
}

/// `sh` in YOLO mode. Returns None when the command should go to the Python side (not allowed here).
pub fn sh(root: &str, cmd: &str, secs: u64) -> String {
    let cmd = cmd.trim();
    if cmd.is_empty() { return "error: empty cmd".into(); }
    if let Some(bad) = sandbox::check_command(cmd) { return format!("denied: blocked command pattern '{bad}'"); }
    let mut c = Command::new("sh");
    c.arg("-c").arg(cmd).current_dir(root).env("PYTHONPATH", Path::new(root).join("pkgs"));
    match run(c, secs.clamp(1, 300)) {
        Ok((_, _, true)) => if cancelled() { "cancelled".into() } else { format!("timeout after {}s", secs.clamp(1, 300)) },
        Ok((code, text, false)) => exec_hint(chars(&format!("exit {}\n{}", code.unwrap_or(-1), text), 4000)),
        Err(e) => format!("error: {e}. Fix the cause (path, argument, missing tool) and try a different approach."),
    }
}

fn askpass() -> String {
    let p = std::env::temp_dir().join("codeo_askpass.sh");
    let body = "#!/bin/sh\ncase \"$1\" in\n  *github.com*) case \"$1\" in Username*) echo x-access-token;; *) echo \"$CODEO_GIT_TOKEN\";; esac;;\n  *) exit 1;;\nesac\n";
    if std::fs::read_to_string(&p).map(|c| c != body).unwrap_or(true) { let _ = std::fs::write(&p, body); }
    #[cfg(unix)]
    { use std::os::unix::fs::PermissionsExt; let _ = std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o700)); }
    p.to_string_lossy().into_owned()
}

/// Hides the token and any `https://user:pass@` part.
pub fn redact(text: &str, token: &str) -> String {
    let t = if token.is_empty() { text.to_string() } else { text.replace(token, "***") };
    let (mut out, mut rest) = (String::new(), t.as_str());
    while let Some(i) = rest.find("https://") {
        out.push_str(&rest[..i + 8]);
        rest = &rest[i + 8..];
        let end = rest.find(|c: char| c == '/' || c.is_whitespace()).unwrap_or(rest.len());
        if let Some(at) = rest[..end].find('@') { out.push_str("***@"); rest = &rest[at + 1..]; }
    }
    out.push_str(rest);
    out
}

pub fn git(cwd: &str, args: &[String], token: &str) -> String {
    if args.is_empty() || !GIT_OK.contains(&args[0].as_str()) {
        return format!("error: git {} is not allowed here. Allowed: {}", args.first().cloned().unwrap_or_default(), GIT_OK.join(", "));
    }
    for x in &args[1..] {
        if GIT_BAD_FLAGS.contains(&x.as_str()) || (x.starts_with('+') && x.contains(':')) {
            return format!("denied: {x} is blocked (no force pushes, hard resets or deleting branches). Ask the user to do it themselves.");
        }
    }
    if args[0] == "config" && !(args.len() > 1 && ["--get", "user.name", "user.email", "--list", "-l"].contains(&args[1].as_str())) {
        return "denied: git config is limited to reading and user.name / user.email".into();
    }
    let mut c = Command::new("git");
    c.args(["-c", "credential.helper="]);
    if args[0] == "commit" {
        let name = std::env::var("CODEO_GIT_NAME").ok().filter(|x| !x.is_empty()).unwrap_or_else(|| "Codeo".into());
        let mail = std::env::var("CODEO_GIT_EMAIL").ok().filter(|x| !x.is_empty()).unwrap_or_else(|| "codeo@users.noreply.github.com".into());
        c.args(["-c", &format!("user.name={name}"), "-c", &format!("user.email={mail}")]);
    }
    c.args(args).current_dir(cwd).env("GIT_TERMINAL_PROMPT", "0").env("GIT_EDITOR", "true");
    if !token.is_empty() { c.env("CODEO_GIT_TOKEN", token).env("GIT_ASKPASS", askpass()); }
    match run(c, 120) {
        Err(e) if e.contains("No such file") || e.contains("not found") => "error: git is not installed (in Termux: pkg install git)".into(),
        Err(e) => format!("error: {e}"),
        Ok((_, _, true)) => format!("error: git {} timed out after 120s", args[0]),
        Ok((code, text, false)) => {
            let out = redact(text.trim(), token);
            if code != Some(0) {
                let hint = if out.contains("Authentication failed") || out.contains("could not read Username") || out.contains("403") {
                    if token.is_empty() { format!("\n(hint: {NO_TOKEN})") } else { "\n(hint: the GitHub token is missing, expired, or lacks access to this repository. Contents read/write is needed to push.)".into() }
                } else { String::new() };
                return format!("error (exit {}): {}{}", code.unwrap_or(-1), chars(&out, 3000), hint);
            }
            if out.is_empty() { "(done)".into() } else { chars(&out, 6000) }
        }
    }
}
