//! Multi-provider "profiles" file (kryptx_models.json): several API keys and model lists in one JSON file.

use serde_json::Value;
use std::path::{Path, PathBuf};

pub const EXAMPLE: &str = include_str!("../examples/kryptx_models.example.json");
const KNOWN: [&str; 8] = ["nvidia", "groq", "openrouter", "openai", "apinex", "ollama", "lmstudio", "llamacpp"];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Profile {
    pub name: String,
    pub provider: String,
    pub endpoint: String,
    /// as written in the file: the key itself, "$ENV", "env:ENV" or "file:path"
    pub key: String,
    pub models: Vec<String>,
}

fn s(v: &Value, k: &str) -> String {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("").trim().to_string()
}

/// Parses the file text. Accepts {"profiles":[...]}, a bare array, or a single profile object.
pub fn parse(text: &str) -> Result<Vec<Profile>, String> {
    let v: Value = serde_json::from_str(text).map_err(|e| format!("not valid JSON: {e}"))?;
    let list: Vec<Value> = match &v {
        Value::Array(a) => a.clone(),
        Value::Object(o) if o.contains_key("profiles") => o["profiles"].as_array().cloned().ok_or("\"profiles\" must be a list")?,
        Value::Object(_) => vec![v.clone()],
        _ => return Err("expected an object with \"profiles\"".into()),
    };
    let mut out = Vec::new();
    for (i, p) in list.iter().enumerate() {
        let provider = {
            let x = s(p, "provider").to_lowercase();
            if x.is_empty() { "custom".to_string() } else { x }
        };
        let mut models: Vec<String> = match p.get("models") {
            Some(Value::Array(a)) => a.iter().filter_map(|m| m.as_str().map(str::to_string).or_else(|| m.get("id").and_then(|x| x.as_str()).map(str::to_string))).collect(),
            _ => Vec::new(),
        };
        let one = s(p, "model");
        if !one.is_empty() && !models.contains(&one) {
            models.insert(0, one);
        }
        models.retain(|m| !m.trim().is_empty());
        if models.is_empty() {
            return Err(format!("profile {} ({provider}) has no models", i + 1));
        }
        let key = if p.get("key").is_some() { s(p, "key") } else { s(p, "api_key") };
        let name = { let n = s(p, "name"); if n.is_empty() { provider.clone() } else { n } };
        let endpoint = s(p, "endpoint");
        if provider == "custom" && endpoint.is_empty() {
            return Err(format!("profile \"{name}\" uses provider custom, so it needs an \"endpoint\""));
        }
        out.push(Profile { name, provider, endpoint, key, models });
    }
    if out.is_empty() {
        return Err("no profiles found".into());
    }
    Ok(out)
}

/// Turns the key text from the file into the real key.
pub fn resolve_key(raw: &str, base: &Path) -> Result<String, String> {
    let r = raw.trim();
    if let Some(name) = r.strip_prefix("env:").or_else(|| r.strip_prefix("${").and_then(|x| x.strip_suffix('}'))).or_else(|| r.strip_prefix('$')) {
        return std::env::var(name.trim()).map_err(|_| format!("environment variable {name} is not set"));
    }
    if let Some(f) = r.strip_prefix("file:") {
        let p = Path::new(f.trim());
        let full = if p.is_absolute() { p.to_path_buf() } else { base.join(p) };
        return std::fs::read_to_string(&full).map(|t| t.trim().to_string()).map_err(|e| format!("cannot read key file {}: {e}", full.display()));
    }
    Ok(r.to_string())
}

/// Provider name and endpoint the app should use for this profile.
pub fn route(p: &Profile) -> (String, String) {
    let provider = if KNOWN.contains(&p.provider.as_str()) || p.provider == "custom" { p.provider.clone() } else { "custom".into() };
    let endpoint = if !p.endpoint.is_empty() { p.endpoint.clone() } else if provider == "custom" { String::new() } else { crate::config::preset(&provider).0.to_string() };
    (provider, endpoint)
}

pub fn store_path() -> PathBuf {
    crate::config::data_dir().join("models.json")
}

pub fn load() -> Vec<Profile> {
    std::fs::read_to_string(store_path()).ok().and_then(|t| parse(&t).ok()).unwrap_or_default()
}

/// Validates the text, then keeps a private copy (the imported file can be deleted afterwards).
pub fn import_text(text: &str) -> Result<Vec<Profile>, String> {
    let p = parse(text)?;
    crate::util::write_atomic(&store_path(), text).map_err(|e| e.to_string())?;
    Ok(p)
}

/// Places a models file is looked for.
pub fn candidates() -> Vec<PathBuf> {
    let mut v = vec![crate::config::export_dir().join("kryptx_models.json"), crate::config::data_dir().join("kryptx_models.json")];
    if cfg!(target_os = "android") {
        v.push(PathBuf::from("/sdcard/Download/kryptx_models.json"));
        v.push(PathBuf::from("/sdcard/Kryptx/inbox/kryptx_models.json"));
    }
    v.into_iter().filter(|p| p.is_file()).collect()
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn example_file_is_valid() {
        let p = parse(EXAMPLE).unwrap();
        assert_eq!(p.len(), 6);
        assert_eq!(route(&p[0]).1, "https://integrate.api.nvidia.com/v1/chat/completions");
        assert_eq!(route(&p[4]).1, "https://example.com/v1/chat/completions");
    }
    #[test]
    fn errors_are_clear() {
        assert!(parse("{").unwrap_err().contains("not valid JSON"));
        assert!(parse(r#"{"profiles":[{"provider":"groq"}]}"#).unwrap_err().contains("no models"));
        assert!(parse(r#"[{"provider":"custom","models":["m"]}]"#).unwrap_err().contains("endpoint"));
    }
    #[test]
    fn single_object_and_model_field() {
        let p = parse(r#"{"provider":"groq","model":"m1","models":[{"id":"m2"}],"api_key":"k"}"#).unwrap();
        assert_eq!(p[0].models, vec!["m1", "m2"]);
        assert_eq!(p[0].key, "k");
    }
    #[test]
    fn key_forms() {
        std::env::set_var("KX_TEST_KEY", "abc");
        assert_eq!(resolve_key("$KX_TEST_KEY", Path::new(".")).unwrap(), "abc");
        assert_eq!(resolve_key("env:KX_TEST_KEY", Path::new(".")).unwrap(), "abc");
        assert_eq!(resolve_key("  plain ", Path::new(".")).unwrap(), "plain");
        assert!(resolve_key("file:/nonexistent/x.txt", Path::new(".")).is_err());
    }
}
