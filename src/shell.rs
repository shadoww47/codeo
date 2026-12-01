//! Run a shell command inside a folder with a time limit and output cap.
//! Used by the AI agent's `sh` action (Android: /system/bin/sh, desktop: sh or cmd).

use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const CAP: usize = 64 * 1024;

fn shell() -> (&'static str, &'static str) {
    if cfg!(windows) {
        ("cmd", "/C")
    } else if Path::new("/system/bin/sh").exists() {
        ("/system/bin/sh", "-c")
    } else {
        ("sh", "-c")
    }
}

fn drain<R: Read + Send + 'static>(mut r: R) -> std::thread::JoinHandle<Vec<u8>> {
    std::thread::spawn(move || {
        let (mut keep, mut buf) = (Vec::new(), [0u8; 4096]);
        while let Ok(n) = r.read(&mut buf) {
            if n == 0 {
                break;
            }
            if keep.len() < CAP {
                keep.extend_from_slice(&buf[..n.min(CAP - keep.len())]);
            }
        }
        keep
    })
}

/// Commands the agent may not run, even in YOLO mode (best effort, not a security boundary).
pub fn denied(cmd: &str) -> Option<&'static str> {
    let c = format!(" {} ", cmd.to_lowercase().replace(['\n', ';', '&', '|'], " "));
    let bad: [(&str, &str); 10] = [
        (" rm -rf /", "deleting the filesystem root"),
        (" rm -fr /", "deleting the filesystem root"),
        (" mkfs", "formatting a disk"),
        (" dd if=", "raw disk writes"),
        (" reboot ", "rebooting"),
        (" su ", "root shell"),
        (" pm uninstall", "uninstalling apps"),
        (" pm clear", "clearing app data"),
        ("/data/data", "other apps' private data"),
        ("/system/", "writing system files"),
    ];
    for (needle, why) in bad {
        if c.contains(needle) && !(needle == "/system/" && !c.contains(" rm ") && !c.contains(" mv ") && !c.contains(" cp ") && !c.contains(">")) {
            return Some(why);
        }
    }
    None
}

/// Runs `cmd` in `cwd`. Returns "exit N\n<output>" (or a timeout / stop message).
pub fn run(cmd: &str, cwd: &Path, secs: u64, cancelled: &dyn Fn() -> bool) -> String {
    if let Some(why) = denied(cmd) {
        return format!("denied: {why}");
    }
    let _ = std::fs::create_dir_all(cwd.join("bin"));
    let _ = std::fs::create_dir_all(cwd.join("tmp"));
    let path = match std::env::var_os("PATH") {
        Some(p) => {
            let mut v = vec![cwd.join("bin")];
            v.extend(std::env::split_paths(&p));
            std::env::join_paths(v).unwrap_or(p)
        }
        None => cwd.join("bin").into_os_string(),
    };
    let (sh, flag) = shell();
    let mut child = match Command::new(sh)
        .arg(flag)
        .arg(cmd)
        .current_dir(cwd)
        .env("PATH", path)
        .env("HOME", cwd)
        .env("TMPDIR", cwd.join("tmp"))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => return format!("error: cannot start shell: {e}"),
    };
    let (o, e) = (drain(child.stdout.take().unwrap()), drain(child.stderr.take().unwrap()));
    let start = Instant::now();
    let limit = Duration::from_secs(secs.clamp(1, 300));
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break Ok(s),
            Ok(None) => {
                if cancelled() {
                    let _ = child.kill();
                    let _ = child.wait();
                    break Err("stopped".to_string());
                }
                if start.elapsed() > limit {
                    let _ = child.kill();
                    let _ = child.wait();
                    break Err(format!("timeout after {}s", limit.as_secs()));
                }
                std::thread::sleep(Duration::from_millis(40));
            }
            Err(e) => break Err(e.to_string()),
        }
    };
    let mut text = String::from_utf8_lossy(&o.join().unwrap_or_default()).into_owned();
    text += &String::from_utf8_lossy(&e.join().unwrap_or_default());
    let head = match status {
        Ok(s) => format!("exit {}", s.code().unwrap_or(-1)),
        Err(m) => m,
    };
    let text: String = text.chars().take(8000).collect();
    format!("{head}\n{text}")
}

#[cfg(all(test, unix))]
mod t {
    use super::*;
    #[test]
    fn echo_and_cwd() {
        let d = std::env::temp_dir().join("kx_sh_test");
        let _ = std::fs::create_dir_all(&d);
        let r = run("echo hi; pwd", &d, 5, &|| false);
        assert!(r.starts_with("exit 0") && r.contains("hi") && r.contains("kx_sh_test"), "{r}");
        let r = run("echo err 1>&2; exit 3", &d, 5, &|| false);
        assert!(r.starts_with("exit 3") && r.contains("err"), "{r}");
    }
    #[test]
    fn timeout_and_stop() {
        let d = std::env::temp_dir().join("kx_sh_test2");
        let _ = std::fs::create_dir_all(&d);
        assert!(run("sleep 5", &d, 1, &|| false).starts_with("timeout after 1s"));
        assert!(run("sleep 5", &d, 30, &|| true).starts_with("stopped"));
    }
    #[test]
    fn denylist() {
        assert!(denied("rm -rf /").is_some());
        assert!(denied("ls; su").is_some());
        assert!(denied("cat /data/data/x").is_some());
        assert!(denied("ls -la && python3 x.py").is_none());
        assert!(denied("cat /system/build.prop").is_none());
    }
    #[test]
    fn bin_in_path() {
        let d = std::env::temp_dir().join("kx_sh_test3");
        let _ = std::fs::create_dir_all(d.join("bin"));
        std::fs::write(d.join("bin/hello_kx"), "#!/bin/sh\necho from-bin\n").unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(d.join("bin/hello_kx"), std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(run("hello_kx", &d, 5, &|| false).contains("from-bin"));
    }
}
