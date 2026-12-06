//! Bridge between the Rust app and the bundled Python AI engine (always agent mode).
//! Output is streamed to `on_out` as it is produced (chunks, not necessarily whole lines).

use crate::config::{self, Config};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;

pub const ENGINE: &str = include_str!("../ai/ai_engine.py");

/// Stop button: ask the running agent to stop (kills system python, flags the embedded one).
pub fn cancel() {
    crate::python_rt::cancel();
}

/// Notes file of a chat: next to its session file.
pub fn notes_path(session: &Path) -> PathBuf {
    session.with_extension("notes.md")
}

/// Folder for the plan-mode approve/reject flag files.
pub fn plan_dir() -> PathBuf {
    // in the Android app the engine runs inside Termux, which can only see shared storage
    let d = if config::is_apk() { crate::termux::run_dir().join("plan") } else { config::data_dir().join("plan") };
    let _ = std::fs::create_dir_all(&d);
    d
}

/// Folder where the engine and the terminal chat exchange permission requests (request.json / answer / always.txt).
pub fn ask_dir() -> PathBuf {
    let d = config::data_dir().join("ask");
    let _ = std::fs::create_dir_all(&d);
    d
}

/// Writes the enabled skills for the Python agent and returns the file path.
/// Terminal chat (`proj`) also loads plugin and project skills (folders and `.md` files alike).
fn skills_file(cfg: &Config, proj: Option<&Path>) -> PathBuf {
    let mut all = crate::skills::all(&config::data_dir().join("skills"));
    if let Some(p) = proj {
        for d in crate::ext::skill_dirs(&config::data_dir(), Some(p)).iter().skip(1) {
            for u in crate::skills::load_user(d) {
                all.retain(|b| b.name != u.name);
                all.push(u);
            }
        }
        // the user's command files double as skills, so "just ask" works without typing a command name
        for c in crate::ext::load_commands(&config::data_dir(), Some(p)) {
            if !all.iter().any(|b| b.name == c.name) {
                all.push(crate::skills::Skill { name: c.name.clone(), description: format!("(custom command) {}", c.desc), body: crate::ext::expand(&c.body, "(what the user asked for)"), builtin: false });
            }
        }
        all.sort_by(|a, b| a.name.cmp(&b.name));
    }
    let path = config::data_dir().join("skills.json");
    let _ = std::fs::write(&path, crate::skills::engine_json(&all, &cfg.skills_off, &cfg.skills_pin));
    path
}

/// `proj` = terminal chat: the agent works inside that project folder and shell commands auto-run only there.
fn engine_args(cfg: &Config, prompt: &str, files: &[PathBuf], session: &Path, proj: Option<&Path>) -> Vec<String> {
    let mut a: Vec<String> = vec!["-p".into(), cfg.provider.clone(), "-e".into(), cfg.endpoint.clone(), "-m".into(), cfg.model.clone()];
    if !cfg.api_key.is_empty() {
        a.extend(["-k".into(), cfg.api_key.clone()]);
    }
    for f in files.iter().take(40) {
        a.extend(["-f".into(), f.display().to_string()]);
    }
    let sandbox = match (proj, cfg.workspace.as_str()) {
        (Some(d), _) => d.to_path_buf(),
        (None, "out") => config::work_dir(),
        _ => config::sandbox_dir(),
    };
    a.extend(["--agent".into(), "--role".into(), "code".into(), "--sandbox".into(), sandbox.display().to_string(), "--session".into(), session.display().to_string()]);
    if proj.is_none() && cfg.workspace != "private" {
        a.extend(["--fallback-dir".into(), config::work_dir().display().to_string()]);
    }
    if cfg.allow_install {
        a.push("--allow-install".into());
    }
    a.extend(["--timeout".into(), cfg.timeout_secs.to_string(), "--max-tokens".into(), cfg.max_tokens.to_string(), "--retries".into(), cfg.retries.to_string(), "--max-steps".into(), cfg.max_steps.clamp(4, 60).to_string()]);
    if !cfg.fallback_model.trim().is_empty() {
        a.extend(["--fallback".into(), cfg.fallback_model.trim().to_string()]);
    }
    if cfg.thinking {
        a.push("--thinking".into());
    }
    if proj.is_some() {
        // terminal chat: its own permission mode (the Android "yolo" switch does not apply)
        match cfg.perm.as_str() {
            "yolo" => a.push("--yolo".into()),
            "auto" => a.push("--confine".into()),
            _ => a.extend(["--confine".into(), "--ask".into(), ask_dir().display().to_string()]),
        }
    } else if cfg.yolo {
        a.push("--yolo".into());
    }
    a.extend(["--notes".into(), notes_path(session).display().to_string(), "--audit".into(), config::audit_path().display().to_string()]);
    a.extend(["--skills".into(), skills_file(cfg, proj).display().to_string()]);
    if let (Some(p), false) = (proj, config::is_apk()) {
        // terminal chat: KRYPTX.md memory, hooks, plugin tools, MCP servers
        a.extend(["--home".into(), config::data_dir().display().to_string()]);
        if crate::ext::is_trusted(&config::data_dir(), p) {
            a.push("--trust".into());
        }
    }
    if cfg.plan_mode && proj.is_none() {
        a.extend(["--plan".into(), plan_dir().display().to_string()]);
    }
    if cfg.auto_export && proj.is_none() {
        a.extend(["--export".into(), config::export_dir().display().to_string()]);
    }
    a.push(prompt.to_string());
    a
}

fn system_python() -> Option<&'static str> {
    ["python3", "python"].into_iter().find(|p| Command::new(p).arg("--version").output().map(|o| o.status.success()).unwrap_or(false))
}

/// Which interpreter serves the AI - shown by /status.
pub fn runtime_name() -> &'static str {
    if config::is_apk() {
        "Termux (python3)"
    } else if cfg!(feature = "embedded-python") {
        "embedded RustPython"
    } else if system_python().is_some() {
        "system python3"
    } else {
        "none (build with --features embedded-python)"
    }
}

pub fn run_agent<F>(cfg: &Config, prompt: &str, files: &[PathBuf], session: &Path, on_out: F) -> Result<(), String>
where
    F: Fn(String) + Send + Sync + 'static,
{
    run_with(cfg, prompt, files, session, None, on_out)
}

/// Terminal chat: the agent reads, writes and runs commands inside the project folder `dir`.
pub fn run_in_project<F>(cfg: &Config, prompt: &str, files: &[PathBuf], session: &Path, dir: &Path, on_out: F) -> Result<(), String>
where
    F: Fn(String) + Send + Sync + 'static,
{
    run_with(cfg, prompt, files, session, Some(dir), on_out)
}

fn run_with<F>(cfg: &Config, prompt: &str, files: &[PathBuf], session: &Path, proj: Option<&Path>, on_out: F) -> Result<(), String>
where
    F: Fn(String) + Send + Sync + 'static,
{
    if prompt.trim().is_empty() {
        return Err("empty prompt".into());
    }
    let args = engine_args(cfg, prompt, files, session, proj);
    let sink: Arc<dyn Fn(String) + Send + Sync> = Arc::new(on_out);
    if config::is_apk() {
        // the Android app never runs Python itself: the engine, scripts and shell commands run in Termux
        return crate::termux::run(&args, sink);
    }
    #[cfg(feature = "embedded-python")]
    {
        return crate::python_rt::run_engine(&args, sink);
    }
    #[allow(unreachable_code)]
    {
        let py = system_python().ok_or("python3 not found. Use the APK built with --features embedded-python.")?;
        let script = config::data_dir().join("ai_engine.py");
        std::fs::write(&script, ENGINE).map_err(|e| e.to_string())?;
        let mut cmd = Command::new(py);
        cmd.arg("-u").arg(&script).args(&args).env("KRYPTX_SANDBOX", proj.map(|d| d.to_path_buf()).unwrap_or_else(config::sandbox_dir)).env("KRYPTX_USAGE", "1").stdout(Stdio::piped()).stderr(Stdio::piped());
        if let Ok(exe) = std::env::current_exe() {
            cmd.env("KRYPTX_BIN", exe);
        }
        crate::python_rt::CANCEL.store(false, std::sync::atomic::Ordering::SeqCst);
        let child = Arc::new(std::sync::Mutex::new(cmd.spawn().map_err(|e| e.to_string())?));
        let (stdout, stderr) = {
            let mut c = child.lock().unwrap();
            (c.stdout.take(), c.stderr.take())
        };
        let finished = Arc::new(std::sync::atomic::AtomicBool::new(false));
        {
            // watcher: kill the process when Stop is pressed
            let (child, finished) = (child.clone(), finished.clone());
            std::thread::spawn(move || {
                while !finished.load(std::sync::atomic::Ordering::SeqCst) {
                    if crate::python_rt::CANCEL.load(std::sync::atomic::Ordering::SeqCst) {
                        let _ = child.lock().unwrap().kill();
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(100));
                }
            });
        }
        let err = stderr.map(|e| {
            let s = sink.clone();
            std::thread::spawn(move || {
                for l in BufReader::new(e).lines().map_while(Result::ok) {
                    s(format!("! {l}\n"));
                }
            })
        });
        if let Some(o) = stdout {
            for l in BufReader::new(o).lines().map_while(Result::ok) {
                sink(format!("{l}\n"));
            }
        }
        let _ = child.lock().unwrap().wait();
        finished.store(true, std::sync::atomic::Ordering::SeqCst);
        if let Some(t) = err {
            let _ = t.join();
        }
        Ok(())
    }
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn args_are_agent_with_session() {
        let mut c = Config::default();
        c.allow_install = true;
        let a = engine_args(&c, "go", &[PathBuf::from("/x/a.lua"), PathBuf::from("/x/b.lua")], Path::new("/s/session.json"), None);
        assert!(a.contains(&"--agent".to_string()) && a.contains(&"--session".to_string()) && a.contains(&"--allow-install".to_string()));
        assert!(a.windows(2).any(|w| w[0] == "-f" && w[1] == "/x/a.lua") && a.windows(2).any(|w| w[0] == "-f" && w[1] == "/x/b.lua"));
        assert_eq!(a.last().unwrap(), "go");
    }

    #[test]
    fn project_mode_confines_shell_to_the_folder() {
        let c = Config::default();
        let a = engine_args(&c, "go", &[], Path::new("/s/session.json"), Some(Path::new("/proj")));
        assert!(a.windows(2).any(|w| w[0] == "--sandbox" && w[1] == "/proj"));
        assert!(a.contains(&"--confine".to_string()) && a.contains(&"--ask".to_string()) && !a.contains(&"--fallback-dir".to_string()) && !a.contains(&"--export".to_string()));
        let mut u = Config::default();
        u.perm = "auto".into();
        let a = engine_args(&u, "go", &[], Path::new("/s/session.json"), Some(Path::new("/proj")));
        assert!(a.contains(&"--confine".to_string()) && !a.contains(&"--ask".to_string()));
        let mut y = Config::default();
        y.perm = "yolo".into();
        let a = engine_args(&y, "go", &[], Path::new("/s/session.json"), Some(Path::new("/proj")));
        assert!(a.contains(&"--yolo".to_string()) && !a.contains(&"--confine".to_string()));
    }
}
