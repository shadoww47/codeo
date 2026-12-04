//! Android app: the AI engine and everything it runs (python scripts, shell commands, tools) live in Termux.
//! The app and Termux share a folder: the app writes `run.sh` + `ai_engine.py` there, Termux writes `log`,
//! the app tails it and shows it in the chat. Pure helpers are unit-tested; `run` needs a phone.

use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

type Sink = Arc<dyn Fn(String) + Send + Sync>;

pub const SETUP_SCRIPT: &str = include_str!("../tools/termux-setup.sh");

const NOT_INSTALLED: &str = "Termux is not installed. Install Termux (F-Droid or its GitHub releases, not the old Play Store version), then open Settings > Termux in Kryptx and follow the 3 steps.";
const NOT_ALLOWED: &str = "Android would not hand the job to Termux. Open Settings > Termux in Kryptx: (1) run the setup command once in Termux, (2) give Kryptx the permission \"Run commands in Termux environment\" (Settings > Apps > Kryptx > Permissions > Additional permissions), then tap Test.";

/// Folder shared with Termux (public storage, so both apps can use it).
pub fn run_dir() -> PathBuf {
    crate::config::export_dir().join(".run")
}

/// The one line the user pastes into Termux (installs python, allows Kryptx, downloads the helper tool).
pub fn setup_command(repo: &str) -> String {
    let ok = !repo.is_empty() && repo.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '/'));
    let repo = if ok { repo } else { "shadoww47/kryptx" };
    format!("KRYPTX_REPO={repo} curl -fsSL https://raw.githubusercontent.com/{repo}/main/tools/termux-setup.sh | bash")
}

pub fn ready() -> bool {
    run_dir().join("ready").is_file()
}

pub struct Mapped {
    pub args: Vec<String>,
    /// (shared copy, private original): copied back after the run
    pub back: Vec<(PathBuf, PathBuf)>,
    /// (shared file, private original): appended to the original after the run
    pub append: Vec<(PathBuf, PathBuf)>,
}

fn base(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "file".into())
}

/// Termux cannot read the app's private folder. Every path argument that points there is replaced by a copy in the
/// shared folder (and copied back afterwards); the workspace becomes the shared `work` folder.
pub fn localize(args: &[String], private: &Path, shared: &Path, work: &Path) -> Mapped {
    let mut m = Mapped { args: Vec::new(), back: Vec::new(), append: Vec::new() };
    let _ = std::fs::create_dir_all(shared);
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        let val = args.get(i + 1).map(|s| s.as_str());
        match (a.as_str(), val) {
            ("--sandbox", Some(v)) => {
                m.args.push(a.clone());
                m.args.push(if Path::new(v).starts_with(private) { work.display().to_string() } else { v.to_string() });
                i += 2;
            }
            ("--session" | "--notes", Some(v)) if Path::new(v).starts_with(private) => {
                let (p, s) = (PathBuf::from(v), shared.join(base(Path::new(v))));
                let _ = std::fs::remove_file(&s);
                if p.is_file() {
                    let _ = std::fs::copy(&p, &s);
                }
                m.back.push((s.clone(), p));
                m.args.extend([a.clone(), s.display().to_string()]);
                i += 2;
            }
            ("--skills", Some(v)) if Path::new(v).starts_with(private) => {
                let s = shared.join(base(Path::new(v)));
                let _ = std::fs::copy(v, &s);
                m.args.extend([a.clone(), s.display().to_string()]);
                i += 2;
            }
            ("--audit", Some(v)) if Path::new(v).starts_with(private) => {
                let s = shared.join("audit.log");
                let _ = std::fs::remove_file(&s);
                m.append.push((s.clone(), PathBuf::from(v)));
                m.args.extend([a.clone(), s.display().to_string()]);
                i += 2;
            }
            ("--plan", Some(v)) if Path::new(v).starts_with(private) => {
                let d = shared.join("plan");
                let _ = std::fs::create_dir_all(&d);
                m.args.extend([a.clone(), d.display().to_string()]);
                i += 2;
            }
            ("-f", Some(v)) if Path::new(v).starts_with(private) => {
                let d = shared.join("in");
                let _ = std::fs::create_dir_all(&d);
                let s = d.join(base(Path::new(v)));
                let _ = std::fs::copy(v, &s);
                m.args.extend([a.clone(), s.display().to_string()]);
                i += 2;
            }
            _ => {
                m.args.push(a.clone());
                i += 1;
            }
        }
    }
    m
}

fn sq(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// The bash script Termux runs. It deletes itself first because the command line may contain the API key.
pub fn build_script(run: &Path, engine: &Path, args: &[String]) -> String {
    let r = run.display().to_string();
    let a: Vec<String> = args.iter().map(|x| sq(x)).collect();
    let mut s = String::new();
    s += "rm -f -- \"$0\"\n";
    s += &format!("cd {} || exit 1\n", sq(&r));
    s += &format!("rm -f {0}/done {0}/cancel {0}/log.err\n: > {0}/log\n", sq(&r));
    s += "export PYTHONUNBUFFERED=1 KRYPTX_USAGE=1\n";
    s += &format!("export KRYPTX_CANCEL_FILE={}/cancel\n", sq(&r));
    s += "export KRYPTX_BIN=\"$HOME/.kryptx/kryptx\"\n";
    s += "export PATH=\"$HOME/.kryptx/bin:$PATH\"\n";
    s += &format!("if ! command -v python3 >/dev/null 2>&1; then echo 'python3 is not installed in Termux: run the Kryptx setup command (Settings > Termux)' > {}/log.err; echo 127 > {}/done; exit 0; fi\n", sq(&r), sq(&r));
    s += &format!("python3 -u {} {} > {}/log 2> {}/log.err\n", sq(&engine.display().to_string()), a.join(" "), sq(&r), sq(&r));
    s += &format!("echo $? > {}/done\n", sq(&r));
    s
}

/// Reads what was appended to a growing file since the last call (keeps half-written UTF-8 for the next round).
#[derive(Default)]
pub struct Tail {
    off: u64,
    carry: Vec<u8>,
}

impl Tail {
    pub fn read(&mut self, path: &Path) -> String {
        let Ok(mut f) = std::fs::File::open(path) else { return String::new() };
        if f.seek(SeekFrom::Start(self.off)).is_err() {
            return String::new();
        }
        let mut buf = std::mem::take(&mut self.carry);
        let mut fresh = Vec::new();
        let n = f.read_to_end(&mut fresh).unwrap_or(0);
        self.off += n as u64;
        buf.extend(fresh);
        match std::str::from_utf8(&buf) {
            Ok(s) => s.to_string(),
            Err(e) if e.error_len().is_none() => {
                let v = e.valid_up_to();
                self.carry = buf[v..].to_vec();
                String::from_utf8_lossy(&buf[..v]).into_owned()
            }
            Err(_) => String::from_utf8_lossy(&buf).into_owned(),
        }
    }
}

fn finish(m: &Mapped) {
    for (s, p) in &m.back {
        if s.is_file() {
            let _ = std::fs::copy(s, p);
        }
    }
    for (s, p) in &m.append {
        if let Ok(t) = std::fs::read(s) {
            use std::io::Write;
            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
                let _ = f.write_all(&t);
            }
        }
    }
}

/// Runs the engine inside Termux and streams its output to `sink`.
pub fn run(args: &[String], sink: Sink) -> Result<(), String> {
    if !crate::devsh::termux_installed() {
        return Err(NOT_INSTALLED.into());
    }
    let run = run_dir();
    std::fs::create_dir_all(&run).map_err(|e| format!("cannot create {}: {e} (Kryptx needs All files access)", run.display()))?;
    let m = localize(args, &crate::config::data_dir(), &run, &crate::config::work_dir());
    let engine = run.join("ai_engine.py");
    std::fs::write(&engine, crate::ai_bridge::ENGINE).map_err(|e| format!("cannot write {}: {e}", engine.display()))?;
    for f in ["log", "log.err", "done", "cancel"] {
        let _ = std::fs::remove_file(run.join(f));
    }
    let script = run.join("run.sh");
    std::fs::write(&script, build_script(&run, &engine, &m.args)).map_err(|e| e.to_string())?;
    crate::python_rt::CANCEL.store(false, Ordering::SeqCst);
    if !crate::devsh::termux_run_bg(&format!("bash {}", sq(&script.display().to_string()))) {
        let _ = std::fs::remove_file(&script);
        return Err(NOT_ALLOWED.into());
    }
    let (start, mut tail, mut cancelled_at) = (Instant::now(), Tail::default(), None::<Instant>);
    let (log, done) = (run.join("log"), run.join("done"));
    loop {
        if crate::python_rt::CANCEL.load(Ordering::SeqCst) && cancelled_at.is_none() {
            let _ = std::fs::write(run.join("cancel"), "1");
            cancelled_at = Some(Instant::now());
        }
        let chunk = tail.read(&log);
        if !chunk.is_empty() {
            sink(chunk);
        }
        if done.is_file() {
            std::thread::sleep(Duration::from_millis(250));
            let rest = tail.read(&log);
            if !rest.is_empty() {
                sink(rest);
            }
            break;
        }
        if !log.exists() && start.elapsed() > Duration::from_secs(30) {
            let _ = std::fs::remove_file(&script);
            return Err(format!("Termux did not start the engine within 30 seconds. {NOT_ALLOWED}"));
        }
        if cancelled_at.map_or(false, |t| t.elapsed() > Duration::from_secs(20)) {
            sink("! stopped\n".into());
            break;
        }
        std::thread::sleep(Duration::from_millis(150));
    }
    let mut err_text = std::fs::read_to_string(run.join("log.err")).unwrap_or_default();
    if err_text.len() > 6000 {
        err_text = err_text.chars().rev().take(6000).collect::<Vec<_>>().into_iter().rev().collect();
    }
    for l in err_text.lines().filter(|l| !l.trim().is_empty()) {
        sink(format!("! {l}\n"));
    }
    finish(&m);
    let _ = std::fs::remove_file(&script);
    Ok(())
}

/// Settings > Termux > Test: asks Termux to write a small report and shows it.
pub fn ping() -> Result<String, String> {
    if !crate::devsh::termux_installed() {
        return Err(NOT_INSTALLED.into());
    }
    let run = run_dir();
    std::fs::create_dir_all(&run).map_err(|e| format!("cannot create {}: {e}", run.display()))?;
    let out = run.join("ping");
    let _ = std::fs::remove_file(&out);
    let cmd = format!("{{ echo kryptx-ok; python3 --version; ls -l \"$HOME/.kryptx/kryptx\"; }} > {} 2>&1", sq(&out.display().to_string()));
    if !crate::devsh::termux_run_bg(&cmd) {
        return Err(NOT_ALLOWED.into());
    }
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(20) {
        if let Ok(t) = std::fs::read_to_string(&out) {
            if t.contains("kryptx-ok") {
                std::thread::sleep(Duration::from_millis(600));
                return Ok(std::fs::read_to_string(&out).unwrap_or(t));
            }
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    Err(format!("No answer from Termux after 20 seconds. {NOT_ALLOWED}"))
}

#[cfg(test)]
mod t {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("kx_termux_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn setup_command_uses_repo_or_default() {
        assert!(setup_command("me/kryptx").starts_with("KRYPTX_REPO=me/kryptx curl"));
        assert!(setup_command("a b; rm -rf /").contains("shadoww47/kryptx"));
    }

    #[test]
    fn private_paths_are_mapped_to_the_shared_folder() {
        let (root, private) = (tmp("map"), tmp("map").join("priv"));
        std::fs::create_dir_all(&private).unwrap();
        let (shared, work) = (root.join("shared"), root.join("work"));
        std::fs::write(private.join("session_1.json"), "{}").unwrap();
        std::fs::write(private.join("a.lua"), "x=1").unwrap();
        let args: Vec<String> = [
            "-p", "groq", "-f", private.join("a.lua").to_str().unwrap(), "-f", "/sdcard/Download/b.apk", "--agent", "--sandbox", private.join("sandbox").to_str().unwrap(), "--session", private.join("session_1.json").to_str().unwrap(), "--audit",
            private.join("audit.log").to_str().unwrap(), "do it",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        let m = localize(&args, &private, &shared, &work);
        assert_eq!(m.args.last().unwrap(), "do it");
        assert!(m.args.iter().all(|a| !a.starts_with(private.to_str().unwrap())), "{:?}", m.args);
        assert!(m.args.contains(&"/sdcard/Download/b.apk".to_string()));
        assert!(m.args.windows(2).any(|w| w[0] == "--sandbox" && w[1] == work.to_str().unwrap()));
        assert!(shared.join("in/a.lua").is_file() && shared.join("session_1.json").is_file());
        assert_eq!((m.back.len(), m.append.len()), (1, 1));
        std::fs::write(shared.join("session_1.json"), "{\"done\":1}").unwrap();
        std::fs::write(shared.join("audit.log"), "line\n").unwrap();
        finish(&m);
        assert_eq!(std::fs::read_to_string(private.join("session_1.json")).unwrap(), "{\"done\":1}");
        assert_eq!(std::fs::read_to_string(private.join("audit.log")).unwrap(), "line\n");
    }

    #[test]
    fn script_quotes_everything_and_deletes_itself() {
        let s = build_script(Path::new("/sdcard/kx/.run"), Path::new("/sdcard/kx/.run/ai_engine.py"), &["-k".into(), "sec'ret".into(), "do $(x) it".into()]);
        assert!(s.starts_with("rm -f -- \"$0\""));
        assert!(s.contains("'sec'\\''ret'") && s.contains("'do $(x) it'"));
        assert!(s.contains("> '/sdcard/kx/.run'/log 2> '/sdcard/kx/.run'/log.err"));
        assert!(s.contains("echo $? > '/sdcard/kx/.run'/done"));
    }

    #[test]
    fn tail_follows_growth_and_keeps_split_utf8() {
        let d = tmp("tail");
        let f = d.join("log");
        std::fs::write(&f, b"hello ").unwrap();
        let mut t = Tail::default();
        assert_eq!(t.read(&f), "hello ");
        let bytes = "wörld ✔".as_bytes();
        let mut cur = std::fs::OpenOptions::new().append(true).open(&f).unwrap();
        use std::io::Write;
        cur.write_all(&bytes[..2]).unwrap(); // 'w' + first byte of 'ö'
        assert_eq!(t.read(&f), "w");
        cur.write_all(&bytes[2..]).unwrap();
        assert_eq!(t.read(&f), "örld ✔");
        assert_eq!(t.read(&f), "");
    }
}
