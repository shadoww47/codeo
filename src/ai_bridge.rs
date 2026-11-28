//! Bridge between the Rust app and the bundled Python AI engine.

use crate::{config::{self, Config}, termux, util};
use std::path::{Path, PathBuf};
use std::process::Command;

pub const ENGINE: &str = include_str!("../ai/ai_engine.py");

/// Writes the engine to the export folder (for Termux) and the private data dir.
pub fn extract_engine() -> Result<PathBuf, String> {
    let _ = std::fs::write(config::data_dir().join("ai_engine.py"), ENGINE);
    let p = config::export_dir().join("kryptx_ai_engine.py");
    std::fs::write(&p, ENGINE).map_err(|e| format!("{}: {e}", p.display()))?;
    Ok(p)
}

fn engine_args(cfg: &Config, prompt: &str, files: &[PathBuf], agent: bool) -> Vec<String> {
    let mut a: Vec<String> = vec!["-p".into(), cfg.provider.clone(), "-e".into(), cfg.endpoint.clone(), "-m".into(), cfg.model.clone()];
    if !cfg.api_key.is_empty() {
        a.extend(["-k".into(), cfg.api_key.clone()]);
    }
    for f in files {
        a.extend(["-f".into(), f.display().to_string()]);
    }
    if agent {
        a.extend(["--agent".into(), "--sandbox".into(), config::sandbox_dir().display().to_string()]);
        if cfg.allow_install {
            a.push("--allow-install".into());
        }
    }
    a.push(prompt.to_string());
    a
}

fn system_python() -> Option<&'static str> {
    ["python3", "python"].into_iter().find(|p| Command::new(p).arg("--version").output().map(|o| o.status.success()).unwrap_or(false))
}

/// Which interpreter will serve AI calls - shown in the UI.
pub fn runtime_name() -> &'static str {
    if cfg!(feature = "embedded-python") {
        "embedded RustPython"
    } else if system_python().is_some() {
        "system python3"
    } else {
        "none (use Termux runner)"
    }
}

/// Run the engine: embedded interpreter first, then system python3.
pub fn run_ai(cfg: &Config, prompt: &str, files: &[PathBuf], agent: bool) -> Result<String, String> {
    if prompt.trim().is_empty() && files.is_empty() {
        return Err("empty prompt".into());
    }
    let args = engine_args(cfg, prompt, files, agent);
    #[cfg(feature = "embedded-python")]
    {
        return crate::python_rt::run_engine(&args);
    }
    #[allow(unreachable_code)]
    {
        let py = system_python().ok_or("python3 not found. Build with --features embedded-python, or tap “Export Termux AI Runner”.")?;
        let script = extract_engine()?;
        let mut cmd = Command::new(py);
        cmd.arg(&script).args(&args).env("KRYPTX_SANDBOX", config::sandbox_dir());
        if let Ok(exe) = std::env::current_exe() {
            cmd.env("KRYPTX_BIN", exe);
        }
        let o = cmd.output().map_err(|e| e.to_string())?;
        let text = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
        if o.status.success() { Ok(text) } else { Err(text) }
    }
}

pub fn audit_prompt() -> &'static str {
    "Audit this Lua/APK report: list suspicious behaviour, likely obfuscator or encryption scheme, and concrete next steps to decrypt it."
}
pub fn explain_prompt() -> &'static str {
    "Explain what this Lua script does, section by section. Point out the decryption/obfuscation routine and how to reverse it."
}

/// Write `kryptx_ai_run.sh` (file embedded, key asked at runtime) for sandboxed phones.
pub fn export_termux_runner(cfg: &Config, file: &Path, task: &str) -> Result<PathBuf, String> {
    extract_engine()?;
    let data = util::read_file(file)?;
    if data.len() > 6 * 1024 * 1024 {
        return Err("file too large to embed (max 6 MB)".into());
    }
    let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "input.lua".into());
    let sh = termux::ai_runner(&cfg.provider, &cfg.endpoint, &cfg.model, &name, &util::b64_encode(&data), task);
    let p = config::export_dir().join("kryptx_ai_run.sh");
    std::fs::write(&p, sh).map_err(|e| e.to_string())?;
    Ok(p)
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn args_include_agent_flags() {
        let mut c = Config::default();
        c.allow_install = true;
        let a = engine_args(&c, "go", &[], true);
        assert!(a.contains(&"--agent".to_string()) && a.contains(&"--allow-install".to_string()));
        assert_eq!(a.last().unwrap(), "go");
    }
}
