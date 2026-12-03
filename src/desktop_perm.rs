//! Desktop (Windows / Linux / macOS) replacements for the Android-only helpers in `android_perm.rs`.
//! Same function names so the shared UI code compiles unchanged; Android-specific features return "not available".

use std::process::{Command, Stdio};

fn run(cmd: &str, args: &[&str]) -> Option<String> {
    let mut c = Command::new(cmd);
    c.args(args).stdin(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let o = c.output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned())
}

pub fn has_all_files_access() -> bool {
    true
}
pub fn request_all_files_access() -> bool {
    true
}

pub fn open_url(url: &str) -> bool {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return false;
    }
    #[cfg(windows)]
    {
        // rundll32 avoids cmd.exe parsing of '&' in URLs
        return run("rundll32", &["url.dll,FileProtocolHandler", url]).is_some();
    }
    #[cfg(target_os = "macos")]
    {
        return run("open", &[url]).is_some();
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        run("xdg-open", &[url]).is_some()
    }
}

pub fn insets_px() -> Option<(i32, i32, i32)> {
    None
}
pub fn insets_debug() -> String {
    "desktop window (no system bars)".into()
}

pub fn clipboard_text() -> Option<String> {
    #[cfg(windows)]
    {
        return run("powershell", &["-NoProfile", "-Command", "Get-Clipboard -Raw"]).map(|s| s.trim_end_matches(['\r', '\n']).to_string());
    }
    #[cfg(target_os = "macos")]
    {
        return run("pbpaste", &[]);
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        run("xclip", &["-selection", "clipboard", "-o"]).or_else(|| run("wl-paste", &[]))
    }
}

pub fn set_clipboard(text: &str) -> bool {
    use std::io::Write;
    #[cfg(windows)]
    let mut c = Command::new("clip");
    #[cfg(target_os = "macos")]
    let mut c = Command::new("pbcopy");
    #[cfg(all(not(windows), not(target_os = "macos")))]
    let mut c = {
        let mut c = Command::new("xclip");
        c.args(["-selection", "clipboard"]);
        c
    };
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    let Ok(mut child) = c.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() else { return false };
    if let Some(mut si) = child.stdin.take() {
        let _ = si.write_all(text.as_bytes());
    }
    child.wait().map(|s| s.success()).unwrap_or(false)
}

pub fn clipboard_diag() -> String {
    "desktop clipboard via the system tool".into()
}
pub fn tz_offset_secs() -> i64 {
    0
}
pub fn touch_frame() {}
pub fn in_background() -> bool {
    false
}
pub fn request_notification_permission() -> bool {
    true
}
pub fn share_text(_title: &str, text: &str) -> bool {
    set_clipboard(text)
}
pub fn notify(_title: &str, _text: &str) -> bool {
    false
}
pub fn send_to_package(_pkg: &str, _text: &str) -> bool {
    false
}
pub fn open_package(_pkg: &str) -> bool {
    false
}

// ---- integrity / update helpers: the desktop build has no APK signature ----
pub fn signer_sha256() -> Option<String> {
    None
}
pub fn apk_path() -> Option<String> {
    std::env::current_exe().ok().map(|p| p.display().to_string())
}
pub fn is_debuggable() -> bool {
    false
}
pub fn installer() -> Option<String> {
    None
}
pub fn set_secure(_on: bool) -> bool {
    false
}
pub fn file_sha256(path: &str) -> Option<String> {
    use sha2::{Digest, Sha256};
    Some(hex::encode(Sha256::digest(std::fs::read(path).ok()?)))
}
pub fn can_install_packages() -> bool {
    false
}
pub fn open_install_permission() -> bool {
    false
}
pub fn archive_signer_sha256(_path: &str) -> Option<String> {
    None
}
pub fn install_apk(_path: &str) -> bool {
    false
}
pub fn delete_media_apks() {}
