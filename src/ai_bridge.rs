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
    config::data_dir().join("plan")
}

/// Writes the enabled skills for the Python agent and returns the file path.
fn skills_file(cfg: &Config) -> PathBuf {
    let all = crate::skills::all(&config::data_dir().join("skills"));
    let path = config::data_dir().join("skills.json");
    let _ = std::fs::write(&path, crate::skills::engine_json(&all, &cfg.skills_off, &cfg.skills_pin));
    path
}

fn engine_args(cfg: &Config, prompt: &str, files: &[PathBuf], session: &Path) -> Vec<String> {
    let mut a: Vec<String> = vec!["-p".into(), cfg.provider.clone(), "-e".into(), cfg.endpoint.clone(), "-m".into(), cfg.model.clone()];
    if !cfg.api_key.is_empty() {
        a.extend(["-k".into(), cfg.api_key.clone()]);
    }
    for f in files.iter().take(40) {
        a.extend(["-f".into(), f.display().to_string()]);
    }
    let sandbox = match cfg.workspace.as_str() {
        "out" => config::work_dir(),
        _ => config::sandbox_dir(),
    };
    a.extend(["--agent".into(), "--sandbox".into(), sandbox.display().to_string(), "--session".into(), session.display().to_string()]);
    if cfg.workspace != "private" {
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
    if cfg.yolo {
        a.push("--yolo".into());
    }
    a.extend(["--notes".into(), notes_path(session).display().to_string(), "--audit".into(), config::audit_path().display().to_string()]);
    a.extend(["--skills".into(), skills_file(cfg).display().to_string()]);
    if cfg.kryo_persona {
        a.extend(["--persona".into(), "kryo".into()]);
    }
    if cfg.plan_mode {
        a.extend(["--plan".into(), plan_dir().display().to_string()]);
    }
    if cfg.auto_export {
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
    if cfg!(feature = "embedded-python") {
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
    if prompt.trim().is_empty() {
        return Err("empty prompt".into());
    }
    let args = engine_args(cfg, prompt, files, session);
    let sink: Arc<dyn Fn(String) + Send + Sync> = Arc::new(on_out);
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
        cmd.arg("-u").arg(&script).args(&args).env("KRYPTX_SANDBOX", config::sandbox_dir()).env("KRYPTX_USAGE", "1").stdout(Stdio::piped()).stderr(Stdio::piped());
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
        let a = engine_args(&c, "go", &[PathBuf::from("/x/a.lua"), PathBuf::from("/x/b.lua")], Path::new("/s/session.json"));
        assert!(a.contains(&"--agent".to_string()) && a.contains(&"--session".to_string()) && a.contains(&"--allow-install".to_string()));
        assert!(a.windows(2).any(|w| w[0] == "-f" && w[1] == "/x/a.lua") && a.windows(2).any(|w| w[0] == "-f" && w[1] == "/x/b.lua"));
        assert_eq!(a.last().unwrap(), "go");
    }
}
