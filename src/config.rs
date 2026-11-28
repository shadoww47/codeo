//! Persistent JSON config (`kryptx_config.json`) - theme, UI and AI settings.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Config {
    pub theme: String,
    pub zoom: f32,
    pub safe_top: f32,
    pub safe_bottom: f32,
    pub consent: bool,
    pub provider: String,
    pub endpoint: String,
    pub model: String,
    pub api_key: String,
    pub allow_install: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            theme: "Kryptx OLED".into(),
            zoom: 1.0,
            safe_top: 28.0,
            safe_bottom: 16.0,
            consent: false,
            provider: "nvidia".into(),
            endpoint: "https://integrate.api.nvidia.com/v1/chat/completions".into(),
            model: "meta/llama-3.3-70b-instruct".into(),
            api_key: String::new(),
            allow_install: false,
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

/// Shared public folder for exports.
pub fn export_dir() -> PathBuf {
    let p = if cfg!(target_os = "android") { PathBuf::from("/sdcard/Download") } else { data_dir() };
    let _ = std::fs::create_dir_all(&p);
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
        std::fs::read_to_string(Self::path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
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
        _ => ("http://127.0.0.1:11434/v1/chat/completions", "llama3"),
    }
}
