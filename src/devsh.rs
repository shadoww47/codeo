//! Shell fallbacks for Android features (share, open app, notify, Termux, device info).
//! Used when the JNI route fails on a device. Everything here only builds command lines and
//! runs `/system/bin/sh`; the pure helpers (`q`, `parse_status_top`) are unit-tested.

use std::io::Read;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Single-quote a value for `sh -c`.
pub fn q(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// Run a shell line with a time limit. Returns (exit code, stdout+stderr).
pub fn exec(cmd: &str, secs: u64) -> Option<(i32, String)> {
    let sh = if std::path::Path::new("/system/bin/sh").exists() { "/system/bin/sh" } else { "sh" };
    let mut child = Command::new(sh).arg("-c").arg(cmd).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().ok()?;
    let (mut so, mut se) = (child.stdout.take()?, child.stderr.take()?);
    let t1 = std::thread::spawn(move || {
        let mut b = Vec::new();
        let _ = so.by_ref().take(256 * 1024).read_to_end(&mut b);
        b
    });
    let t2 = std::thread::spawn(move || {
        let mut b = Vec::new();
        let _ = se.by_ref().take(64 * 1024).read_to_end(&mut b);
        b
    });
    let start = Instant::now();
    let code = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st.code().unwrap_or(-1),
            Ok(None) if start.elapsed() > Duration::from_secs(secs) => {
                let _ = child.kill();
                let _ = child.wait();
                break -9;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(30)),
            Err(_) => break -1,
        }
    };
    if code == -9 {
        return Some((code, "timed out".into())); // readers are detached; a grandchild may still hold the pipes
    }
    let mut out = String::from_utf8_lossy(&t1.join().unwrap_or_default()).into_owned();
    out.push_str(&String::from_utf8_lossy(&t2.join().unwrap_or_default()));
    Some((code, out))
}

fn ok(cmd: &str) -> bool {
    matches!(exec(cmd, 8), Some((0, o)) if !o.contains("Error") && !o.contains("Exception"))
}

/// `am start` chooser for plain text.
pub fn share_text(text: &str) -> bool {
    let t: String = text.chars().take(20_000).collect();
    ok(&format!("am start -a android.intent.action.SEND -t text/plain --es android.intent.extra.TEXT {} -f 0x10000000", q(&t)))
}

/// Send text directly to one package.
pub fn send_text_to(pkg: &str, text: &str) -> bool {
    let t: String = text.chars().take(20_000).collect();
    ok(&format!("am start -a android.intent.action.SEND -t text/plain -p {} --es android.intent.extra.TEXT {} -f 0x10000000", q(pkg), q(&t)))
}

/// Launch an installed app.
pub fn open_package(pkg: &str) -> bool {
    ok(&format!("monkey -p {} -c android.intent.category.LAUNCHER 1", q(pkg)))
}

/// Old-Android fallback: copy the APK to Download and ask the package installer to open it.
pub fn install_apk_file(path: &str) -> bool {
    let name = std::path::Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "Kryptx.apk".into());
    let dest = format!("/sdcard/Download/{name}");
    if std::fs::copy(path, &dest).is_err() {
        return false;
    }
    ok(&format!("am start -a android.intent.action.VIEW -t application/vnd.android.package-archive -d {} -f 0x10000000", q(&format!("file://{dest}"))))
}

/// Same, but hidden (no Termux window): used for the AI engine and scripts. Output goes to files in shared storage.
pub fn termux_run_bg(cmd: &str) -> bool {
    ok(&format!(
        "am startservice -n com.termux/com.termux.app.RunCommandService -a com.termux.RUN_COMMAND --es com.termux.RUN_COMMAND_PATH /data/data/com.termux/files/usr/bin/bash --esa com.termux.RUN_COMMAND_ARGUMENTS -c,{} --ez com.termux.RUN_COMMAND_BACKGROUND true",
        q(&cmd.replace(',', "\\,"))
    ))
}

pub fn termux_installed() -> bool {
    ok("pm path com.termux")
}

/// Opens Kryptx's own page in Android settings (to grant "Run commands in Termux environment").
pub fn open_app_settings(pkg: &str) -> bool {
    ok(&format!("am start -a android.settings.APPLICATION_DETAILS_SETTINGS -d package:{pkg} -f 0x10000000"))
}

/// Shell-uid notification (works on some devices only).
pub fn notify(title: &str, text: &str) -> bool {
    ok(&format!("cmd notification post -S bigtext -t {} kryptx {}", q(title), q(text)))
}

/// Run a command inside Termux (needs `allow-external-apps = true` in ~/.termux/termux.properties and the
/// RUN_COMMAND permission, both described by /termux).
pub fn termux_run(cmd: &str) -> bool {
    ok(&format!(
        "am startservice -n com.termux/com.termux.app.RunCommandService -a com.termux.RUN_COMMAND --es com.termux.RUN_COMMAND_PATH /data/data/com.termux/files/usr/bin/bash --esa com.termux.RUN_COMMAND_ARGUMENTS -c,{} --ez com.termux.RUN_COMMAND_BACKGROUND false",
        q(&cmd.replace(',', "\\,"))
    ))
}

/// Pulls the status-bar top inset (px) out of `dumpsys window` text; None when not found.
pub fn parse_status_top(dump: &str) -> Option<i32> {
    let i = dump.find("statusBars")?;
    let tail = &dump[i..dump.len().min(i + 300)];
    let j = tail.find("top=")?;
    let n: String = tail[j + 4..].chars().take_while(|c| c.is_ascii_digit()).collect();
    n.parse().ok().filter(|v| *v > 0 && *v < 400)
}

/// Status bar height in px via `dumpsys window` (often denied to apps; then None).
pub fn status_top_px() -> Option<i32> {
    let (_, o) = exec("dumpsys window", 6)?;
    parse_status_top(&o)
}

/// Short device summary for /device.
pub fn device_info() -> String {
    let cmds = [
        ("model", "getprop ro.product.model"),
        ("android", "getprop ro.build.version.release"),
        ("sdk", "getprop ro.build.version.sdk"),
        ("abi", "getprop ro.product.cpu.abi"),
        ("screen", "wm size"),
        ("density", "wm density"),
        ("termux", "pm path com.termux"),
    ];
    let mut s = String::new();
    for (k, c) in cmds {
        let v = exec(c, 5).map(|(_, o)| o.trim().replace('\n', " | ")).unwrap_or_default();
        s.push_str(&format!("{k}: {}\n", if v.is_empty() { "-" } else { &v }));
    }
    s
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn quoting() {
        assert_eq!(q("a b"), "'a b'");
        assert_eq!(q("it's"), "'it'\\''s'");
        assert_eq!(q("$(x);`y`"), "'$(x);`y`'");
    }
    #[test]
    fn status_parse() {
        let d = "foo statusBars frame=[0,0][1080,132] insets=Insets{left=0, top=132, right=0, bottom=0}";
        assert_eq!(parse_status_top(d), Some(132));
        assert_eq!(parse_status_top("nothing"), None);
        assert_eq!(parse_status_top("statusBars top=0"), None);
    }
    #[test]
    fn exec_works() {
        let (c, o) = exec("echo hi", 5).unwrap();
        assert_eq!(c, 0);
        assert!(o.contains("hi"));
        let (c, _) = exec("sleep 5", 1).unwrap();
        assert_eq!(c, -9);
    }
}
