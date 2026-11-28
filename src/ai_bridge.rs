//! Bridge between the Rust app and the bundled Python AI engine (always agent mode).
//! Output is streamed to `on_out` as it is produced (chunks, not necessarily whole lines).

use crate::config::{self, Config};
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Arc;

pub const ENGINE: &str = include_str!("../ai/ai_engine.py");

fn session_file() -> std::path::PathBuf {
    config::sandbox_dir().join("session.json")
}

/// Forget the conversation (the sandbox files stay).
pub fn reset_session() {
    let _ = std::fs::remove_file(session_file());
}

fn engine_args(cfg: &Config, prompt: &str, file: Option<&Path>) -> Vec<String> {
    let mut a: Vec<String> = vec!["-p".into(), cfg.provider.clone(), "-e".into(), cfg.endpoint.clone(), "-m".into(), cfg.model.clone()];
    if !cfg.api_key.is_empty() {
        a.extend(["-k".into(), cfg.api_key.clone()]);
    }
    if let Some(f) = file {
        a.extend(["-f".into(), f.display().to_string()]);
    }
    a.extend(["--agent".into(), "--sandbox".into(), config::sandbox_dir().display().to_string(), "--session".into(), session_file().display().to_string()]);
    if cfg.allow_install {
        a.push("--allow-install".into());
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

pub fn run_agent<F>(cfg: &Config, prompt: &str, file: Option<&Path>, on_out: F) -> Result<(), String>
where
    F: Fn(String) + Send + Sync + 'static,
{
    if prompt.trim().is_empty() {
        return Err("empty prompt".into());
    }
    let args = engine_args(cfg, prompt, file);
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
        cmd.arg("-u").arg(&script).args(&args).env("KRYPTX_SANDBOX", config::sandbox_dir()).stdout(Stdio::piped()).stderr(Stdio::piped());
        if let Ok(exe) = std::env::current_exe() {
            cmd.env("KRYPTX_BIN", exe);
        }
        let mut child = cmd.spawn().map_err(|e| e.to_string())?;
        let err = child.stderr.take().map(|e| {
            let s = sink.clone();
            std::thread::spawn(move || {
                for l in BufReader::new(e).lines().map_while(Result::ok) {
                    s(format!("! {l}\n"));
                }
            })
        });
        if let Some(o) = child.stdout.take() {
            for l in BufReader::new(o).lines().map_while(Result::ok) {
                sink(format!("{l}\n"));
            }
        }
        let _ = child.wait();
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
        let a = engine_args(&c, "go", Some(Path::new("/x/a.lua")));
        assert!(a.contains(&"--agent".to_string()) && a.contains(&"--session".to_string()) && a.contains(&"--allow-install".to_string()));
        assert!(a.windows(2).any(|w| w[0] == "-f" && w[1] == "/x/a.lua"));
        assert_eq!(a.last().unwrap(), "go");
    }
}
