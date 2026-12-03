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

// ---- Kryo voice: Windows built-in speech (System.Speech through PowerShell, nothing to install) ----
static SPEAKER: std::sync::Mutex<Option<std::process::Child>> = std::sync::Mutex::new(None);

fn ps(script: &str, env_text: Option<&str>) -> Command {
    #[cfg(windows)]
    let mut c = Command::new("powershell");
    #[cfg(not(windows))]
    let mut c = Command::new("pwsh");
    c.args(["-NoProfile", "-NonInteractive", "-Command", script]).stdin(Stdio::null()).stderr(Stdio::null());
    if let Some(t) = env_text {
        c.env("KX_TEXT", t); // text travels in an environment variable: no quoting or injection problems
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    c
}

/// Reads `text` aloud with a female system voice, higher and slightly faster for a cute tone. Returns at once.
pub fn speak(text: &str) -> bool {
    stop_speaking();
    let script = "Add-Type -AssemblyName System.Speech; $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; try { $s.SelectVoiceByHints('Female') } catch {}; $s.Rate = 1; $s.Volume = 100; $s.Speak($env:KX_TEXT)";
    match ps(script, Some(text)).stdout(Stdio::null()).spawn() {
        Ok(child) => {
            if let Ok(mut g) = SPEAKER.lock() {
                *g = Some(child);
            }
            true
        }
        Err(_) => false,
    }
}

pub fn stop_speaking() {
    if let Ok(mut g) = SPEAKER.lock() {
        if let Some(mut c) = g.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

pub fn can_listen() -> bool {
    cfg!(windows)
}

/// Listens once on the default microphone (up to `secs` seconds) and returns what was said. Blocks: call from a thread.
pub fn listen(secs: u32) -> Option<String> {
    if !cfg!(windows) {
        return None;
    }
    let script = format!("Add-Type -AssemblyName System.Speech; $r = New-Object System.Speech.Recognition.SpeechRecognitionEngine; $r.SetInputToDefaultAudioDevice(); $r.LoadGrammar((New-Object System.Speech.Recognition.DictationGrammar)); $x = $r.Recognize([TimeSpan]::FromSeconds({})); if ($x) {{ $x.Text }}", secs.clamp(3, 20));
    let o = ps(&script, None).stdout(Stdio::piped()).output().ok()?;
    let t = String::from_utf8_lossy(&o.stdout).trim().to_string();
    (!t.is_empty()).then_some(t)
}
