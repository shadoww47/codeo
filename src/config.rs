//! Persistent JSON config (`kryptx_config.json`).

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Config {
    pub theme: String,
    pub font_size: f32,
    pub auto_fit: bool,
    pub auto_update: bool,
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
    pub yolo: bool,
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
            repo: "reyanshraw/kryptx".into(),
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
            yolo: true,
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

/// App-private writable directory.
pub fn data_dir() -> PathBuf {
    let p = if cfg!(target_os = "android") {
        PathBuf::from("/data/data/com.kryptx.analyzer/files")
    } else {
        std::env::var_os("KRYPTX_HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."))
    };
    let _ = std::fs::create_dir_all(&p);
    p
}

static OUT_OVERRIDE: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);

/// `kryptx --out DIR ...` redirects every output file (the AI agent points this at its sandbox).
pub fn set_out_override(p: Option<PathBuf>) {
    *OUT_OVERRIDE.lock().unwrap() = p;
}

/// Where results are written (visible to file managers on Android).
pub fn export_dir() -> PathBuf {
    if let Some(p) = OUT_OVERRIDE.lock().unwrap().clone() {
        let _ = std::fs::create_dir_all(&p);
        return p;
    }
    let p = if cfg!(target_os = "android") { PathBuf::from("/sdcard/Download/kryptx_out") } else { data_dir().join("kryptx_out") };
    if std::fs::create_dir_all(&p).is_err() {
        let q = data_dir().join("kryptx_out");
        let _ = std::fs::create_dir_all(&q);
        return q;
    }
    p
}

pub fn sandbox_dir() -> PathBuf {
    let p = data_dir().join("sandbox");
    let _ = std::fs::create_dir_all(&p);
    p
}

impl Config {
    fn path() -> PathBuf {
        data_dir().join("kryptx_config.json")
    }
    pub fn load() -> Self {
        let mut c: Self = std::fs::read_to_string(Self::path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        if (c.safe_top - 28.0).abs() < 0.01 {
            c.safe_top = 44.0; // old default was too small for many phones
        }
        c
    }
    pub fn save(&self) {
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(Self::path(), s);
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
        _ => ("http://127.0.0.1:11434/v1/chat/completions", "llama3"),
    }
}
