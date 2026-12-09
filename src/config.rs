//! Persistent JSON config (`codeo_config.json`).

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Config {
    pub theme: String,
    pub font_size: f32,
    pub auto_fit: bool,
    pub auto_update: bool,
    /// names of skills the user switched off / pinned (always in the prompt)
    pub skills_off: Vec<String>,
    pub skills_pin: Vec<String>,
    /// user macros: (name, lines). A line starting with / is a command, others form the AI prompt
    pub macros: Vec<(String, String)>,
    /// show the AI plan first and wait for Approve
    pub plan_mode: bool,
    pub offline: bool,
    pub compact: bool,
    pub workspace: String,
    pub battery_saver: bool,
    pub user_name: String,
    pub guide_done: bool,
    /// version the last in-app update was supposed to install (checked at next start)
    pub update_expect: String,
    /// download a found update in the background (then ask before installing)
    pub auto_download: bool,
    /// app version that last ran (used to clean up update leftovers once)
    pub last_version: String,
    pub repo: String,
    pub recent: Vec<String>,
    pub current_chat: String,
    pub prompts: Vec<(String, String)>,
    pub zoom: f32,
    pub safe_top: f32,
    pub safe_bottom: f32,
    /// Extra bottom padding (points) while typing, so the soft keyboard does not hide the prompt.
    pub kb_lift: f32,
    pub consent: bool,
    pub provider: String,
    pub endpoint: String,
    pub model: String,
    pub api_key: String,
    pub allow_install: bool,
    pub sandbox_copy: bool,
    pub timeout_secs: u32,
    pub max_tokens: u32,
    pub retries: u32,
    pub fallback_model: String,
    pub thinking: bool,
    /// terminal chat: the welcome / connect screen has been completed once
    pub welcomed: bool,
    pub yolo: bool,
    /// terminal chat permissions: "ask" (approve each action), "auto" (run inside the project folder), "yolo"
    pub perm: String,
    pub auto_try: bool,
    pub auto_tries: u32,
    pub auto_pause: u32,
    pub auto_steps_times: u32,
    pub auto_resume: bool,
    pub max_steps: u32,
    pub run_pending: bool,
    pub lim_day_tokens: u64,
    pub lim_day_reqs: u32,
    pub lim_month_tokens: u64,
    pub lim_chat_tokens: u64,
    pub price_per_m: f32,
    /// manual nudge (points) added to the detected status/navigation bar space
    pub inset_v: u32,
    /// last release tag we already notified about
    pub notified_tag: String,
    /// signing-certificate SHA-256 seen on first run (a change = modified or re-signed copy)
    pub signer_pin: String,
    pub secure_window: bool,
    pub adj_top: f32,
    pub adj_bottom: f32,
    /// config migrations already applied
    pub theme_v: u32,
    pub accent: String,
    /// app lock: FNV hash of the PIN (empty = off)
    pub pin_hash: String,
    pub notify: bool,
    /// copy files the AI creates into the output folder when a run finishes
    pub auto_export: bool,
}

impl Default for Config {
    fn default() -> Self {
        let (endpoint, model) = preset("nvidia");
        Self {
            theme: "redline".into(),
            font_size: 13.0,
            auto_fit: true,
            auto_update: true,
            skills_off: Vec::new(),
            skills_pin: Vec::new(),
            macros: Vec::new(),
            plan_mode: false,
            offline: false,
            compact: false,
            workspace: "auto".into(),
            battery_saver: false,
            user_name: String::new(),
            guide_done: false,
            update_expect: String::new(),
            auto_download: false,
            last_version: String::new(),
            repo: "shadoww47/codeo".into(),
            recent: vec![],
            current_chat: String::new(),
            prompts: vec![],
            zoom: 1.0,
            safe_top: 44.0,
            safe_bottom: 16.0,
            kb_lift: 0.0,
            consent: false,
            provider: "nvidia".into(),
            endpoint: endpoint.into(),
            model: model.into(),
            api_key: String::new(),
            allow_install: false,
            sandbox_copy: true,
            timeout_secs: 120,
            max_tokens: 4096,
            retries: 3,
            fallback_model: String::new(),
            thinking: true,
            welcomed: false,
            yolo: true,
            perm: "ask".into(),
            auto_try: true,
            auto_tries: 3,
            auto_pause: 5,
            auto_steps_times: 3,
            auto_resume: true,
            max_steps: 12,
            run_pending: false,
            lim_day_tokens: 0,
            lim_day_reqs: 0,
            lim_month_tokens: 0,
            lim_chat_tokens: 0,
            price_per_m: 0.0,
            inset_v: 0,
            notified_tag: String::new(),
            signer_pin: String::new(),
            secure_window: false,
            adj_top: 0.0,
            adj_bottom: 0.0,
            theme_v: 2,
            accent: "auto".into(),
            pin_hash: String::new(),
            notify: true,
            auto_export: true,
        }
    }
}

/// Always false now: the Android app is a separate Kotlin project (android/) and the engine runs as a command-line tool.
pub fn is_apk() -> bool {
    false
}

/// App-private writable directory.
pub fn data_dir() -> PathBuf {
    let p = if is_apk() {
        PathBuf::from("/data/data/com.codeo.app/files")
    } else {
        // PC: per-user settings and chats (Windows: %APPDATA%\Codeo, elsewhere ~/.codeo); CODEO_HOME overrides
        std::env::var_os("CODEO_HOME").map(PathBuf::from).unwrap_or_else(|| {
            std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("Codeo")).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".codeo"))).unwrap_or_else(|| PathBuf::from("."))
        })
    };
    // One-time move from the old (Kryptx) folder so settings and chats survive the rename.
    if !p.exists() && !is_apk() && std::env::var_os("CODEO_HOME").is_none() {
        let old = std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("Kryptx")).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".kryptx")));
        if let Some(o) = old {
            if o.is_dir() {
                let _ = std::fs::rename(&o, &p);
            }
        }
    }
    let _ = std::fs::create_dir_all(&p);
    p
}

static OUT_OVERRIDE: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);

/// `codeo --out DIR ...` redirects every output file (the AI agent points this at its sandbox).
pub fn set_out_override(p: Option<PathBuf>) {
    *OUT_OVERRIDE.lock().unwrap() = p;
}

/// Where results are written (visible to file managers on Android).
/// JSON-lines log of every tool call the AI agent made.
pub fn audit_path() -> PathBuf {
    data_dir().join("audit.log")
}

pub fn export_dir() -> PathBuf {
    if let Some(p) = OUT_OVERRIDE.lock().unwrap().clone() {
        let _ = std::fs::create_dir_all(&p);
        return p;
    }
    let p = if is_apk() {
        PathBuf::from("/sdcard/Download/codeo_out")
    } else {
        // PC: next to where you run codeo, like any command-line tool
        std::env::current_dir().map(|d| d.join("codeo_out")).unwrap_or_else(|_| data_dir().join("codeo_out"))
    };
    if std::fs::create_dir_all(&p).is_err() {
        let q = data_dir().join("codeo_out");
        let _ = std::fs::create_dir_all(&q);
        return q;
    }
    p
}

/// Codeo_out/work: where the AI runs scripts when the private sandbox is denied (or when chosen in Settings).
pub fn work_dir() -> PathBuf {
    let p = export_dir().join("work");
    let _ = std::fs::create_dir_all(&p);
    p
}

/// The folder the AI is working in right now, given the Settings mode.
pub fn workspace_dir(mode: &str) -> PathBuf {
    crate::access::pick_workspace(mode, &sandbox_dir(), &work_dir())
}

pub fn sandbox_dir() -> PathBuf {
    let p = data_dir().join("sandbox");
    let _ = std::fs::create_dir_all(&p);
    p
}

impl Config {
    fn path() -> PathBuf {
        data_dir().join("codeo_config.json")
    }
    pub fn load() -> Self {
        let mut c: Self = std::fs::read_to_string(Self::path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        if c.inset_v < 2 {
            // detection is exact now; old manual nudges would double the gap
            c.adj_top = 0.0;
            c.adj_bottom = 0.0;
            c.inset_v = 2;
        }
        if (c.safe_top - 28.0).abs() < 0.01 {
            c.safe_top = 44.0; // old default was too small for many phones
        }
        c.sanitize();
        c
    }

    /// Repairs impossible values (from old versions or hand edits). Returns what it changed.
    pub fn sanitize(&mut self) -> Vec<String> {
        let mut ch = Vec::new();
        let mut fix = |name: &str, bad: bool, apply: &mut dyn FnMut()| {
            if bad {
                apply();
                ch.push(name.to_string());
            }
        };
        let (z, f, st, sb) = (self.zoom, self.font_size, self.safe_top, self.safe_bottom);
        fix("zoom", !(0.6..=2.0).contains(&z) || z.is_nan(), &mut || self.zoom = 1.0);
        fix("font size", !(9.0..=28.0).contains(&f) || f.is_nan(), &mut || self.font_size = 13.0);
        fix("top space", !(0.0..=120.0).contains(&st) || st.is_nan(), &mut || self.safe_top = 44.0);
        fix("bottom space", !(0.0..=120.0).contains(&sb) || sb.is_nan(), &mut || self.safe_bottom = 16.0);
        fix("adjust top", !(-60.0..=120.0).contains(&self.adj_top) || self.adj_top.is_nan(), &mut || self.adj_top = 0.0);
        fix("adjust bottom", !(-60.0..=120.0).contains(&self.adj_bottom) || self.adj_bottom.is_nan(), &mut || self.adj_bottom = 0.0);
        fix("theme", !["redline", "oled", "graphite", "light", "claude", "claude-dark"].contains(&self.theme.as_str()), &mut || self.theme = "redline".into());
        fix("timeout", self.timeout_secs < 10, &mut || self.timeout_secs = 120);
        fix("max tokens", self.max_tokens < 64, &mut || self.max_tokens = 4096);
        fix("max steps", self.max_steps < 4 || self.max_steps > 60, &mut || self.max_steps = self.max_steps.clamp(4, 60));
        if self.repo.trim().is_empty() || self.repo.trim() == "reyanshraw/kryptx" {
            self.repo = "shadoww47/codeo".into();
            ch.push("update repo".into());
        }
        ch
    }
    pub fn save(&self) {
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let _ = crate::util::write_atomic(&Self::path(), s);
        }
    }
}

pub fn preset(provider: &str) -> (&'static str, &'static str) {
    match provider {
        "nvidia" => ("https://integrate.api.nvidia.com/v1/chat/completions", "meta/llama-3.3-70b-instruct"),
        "groq" => ("https://api.groq.com/openai/v1/chat/completions", "llama-3.3-70b-versatile"),
        "openrouter" => ("https://openrouter.ai/api/v1/chat/completions", "meta-llama/llama-3.3-70b-instruct"),
        "openai" => ("https://api.openai.com/v1/chat/completions", "gpt-4o-mini"),
        "apinex" => ("https://apinex.bond/v1/chat/completions", "gpt-4o-mini"),
        "ollama" => ("http://127.0.0.1:11434/v1/chat/completions", "llama3.2"),
        "lmstudio" => ("http://127.0.0.1:1234/v1/chat/completions", "local-model"),
        "llamacpp" => ("http://127.0.0.1:8080/v1/chat/completions", "local"),
        _ => ("http://127.0.0.1:11434/v1/chat/completions", "llama3"),
    }
}
