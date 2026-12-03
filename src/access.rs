//! Storage / execution access checks and workspace selection (private sandbox, falling back to Kryptx_out/work).

use std::path::{Path, PathBuf};

/// True when a file can be created, read back and removed in `dir`.
pub fn probe_dir(dir: &Path) -> bool {
    if std::fs::create_dir_all(dir).is_err() {
        return false;
    }
    let t = dir.join(".kx_probe");
    let ok = std::fs::write(&t, b"ok").is_ok() && std::fs::read(&t).map(|b| b == b"ok").unwrap_or(false);
    let _ = std::fs::remove_file(&t);
    ok
}

/// Which folder the AI works in. `mode`: "auto" (private sandbox, else Kryptx_out/work), "private", "out".
pub fn pick_workspace(mode: &str, private: &Path, fallback: &Path) -> PathBuf {
    match mode {
        "out" => fallback.to_path_buf(),
        "private" => private.to_path_buf(),
        _ => {
            if probe_dir(private) {
                private.to_path_buf()
            } else if probe_dir(fallback) {
                fallback.to_path_buf()
            } else {
                private.to_path_buf()
            }
        }
    }
}

pub struct Check {
    pub name: &'static str,
    pub ok: bool,
    pub detail: String,
}

fn shell_ok() -> Result<(), String> {
    let out = std::process::Command::new("sh").args(["-c", "echo kx"]).output().map_err(|e| e.to_string())?;
    if out.status.success() && String::from_utf8_lossy(&out.stdout).trim() == "kx" {
        Ok(())
    } else {
        Err(format!("exit {:?}", out.status.code()))
    }
}

/// Runs every check. `all_files` is the Android "all files access" state, `listing` an optional shared-storage folder to try reading.
pub fn run_checks(private: &Path, out: &Path, work: &Path, all_files: bool, listing: Option<&Path>) -> Vec<Check> {
    let mut v = Vec::new();
    v.push(Check { name: "Private sandbox (write)", ok: probe_dir(private), detail: private.display().to_string() });
    v.push(Check { name: "Kryptx_out (write)", ok: probe_dir(out), detail: out.display().to_string() });
    v.push(Check { name: "Kryptx_out/work (scripts)", ok: probe_dir(work), detail: work.display().to_string() });
    v.push(Check { name: "All-files access", ok: all_files, detail: if all_files { "granted".into() } else { "missing: Settings > Permissions > Grant".into() } });
    if let Some(d) = listing {
        let r = std::fs::read_dir(d).map(|rd| rd.count());
        v.push(Check { name: "Read shared storage", ok: r.is_ok(), detail: match r { Ok(n) => format!("{} items in {}", n, d.display()), Err(e) => format!("{}: {e}", d.display()) } });
    }
    let sh = shell_ok();
    v.push(Check { name: "Shell commands", ok: sh.is_ok(), detail: sh.err().unwrap_or_else(|| "sh works (the AI also has built-in Python)".into()) });
    v
}

#[cfg(test)]
mod t {
    use super::*;
    fn tmp(n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("kx_acc_{}_{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }
    #[test]
    fn probe_works_and_fails() {
        let d = tmp("a");
        assert!(probe_dir(&d));
        assert!(!d.join(".kx_probe").exists());
        let f = tmp("file");
        std::fs::create_dir_all(&f).unwrap();
        let blocker = f.join("x");
        std::fs::write(&blocker, "a").unwrap();
        assert!(!probe_dir(&blocker.join("sub"))); // a file in the way: cannot create dir
    }
    #[test]
    fn auto_falls_back_when_private_is_blocked() {
        let base = tmp("b");
        std::fs::create_dir_all(&base).unwrap();
        let blocker = base.join("blocked");
        std::fs::write(&blocker, "a").unwrap();
        let private = blocker.join("sandbox");
        let fallback = base.join("work");
        assert_eq!(pick_workspace("auto", &private, &fallback), fallback);
        assert_eq!(pick_workspace("private", &private, &fallback), private);
        assert_eq!(pick_workspace("out", &base.join("p"), &fallback), fallback);
        assert_eq!(pick_workspace("auto", &base.join("ok"), &fallback), base.join("ok"));
    }
    #[test]
    fn checks_report_each_item() {
        let b = tmp("c");
        let c = run_checks(&b.join("p"), &b.join("o"), &b.join("o/work"), true, Some(&b));
        assert!(c.len() >= 6);
        assert!(c[0].ok && c[1].ok && c[2].ok);
    }
}
