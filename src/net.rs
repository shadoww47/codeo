//! Update check (GitHub Releases) and model listing. Pure helpers first (testable),
//! network code after the marker.

/// Parse "v1.2.3" / "1.2" into numbers.
fn nums(v: &str) -> Vec<u64> {
    v.trim().trim_start_matches(['v', 'V']).split(['.', '-', '+']).map_while(|p| p.parse::<u64>().ok()).collect()
}

/// True when `latest` is a higher version than `current`.
pub fn is_newer(latest: &str, current: &str) -> bool {
    let (a, b) = (nums(latest), nums(current));
    for i in 0..a.len().max(b.len()) {
        let (x, y) = (a.get(i).copied().unwrap_or(0), b.get(i).copied().unwrap_or(0));
        if x != y {
            return x > y;
        }
    }
    false
}

/// `https://host/v1/chat/completions` → `https://host/v1/models`
pub fn models_url(endpoint: &str) -> String {
    match endpoint.find("/chat/completions") {
        Some(i) => format!("{}/models", &endpoint[..i]),
        None => format!("{}/models", endpoint.trim_end_matches('/')),
    }
}

#[derive(Clone, Debug)]
pub struct Release {
    pub tag: String,
    pub page: String,
    pub apk: Option<String>,
    pub notes: String,
}

// ==== network (needs ureq + serde_json) ====
fn get(url: &str, key: Option<&str>) -> Result<String, String> {
    let mut req = ureq::get(url).set("User-Agent", "kryptx-app").set("Accept", "application/json").timeout(std::time::Duration::from_secs(20));
    if let Some(k) = key.filter(|k| !k.is_empty()) {
        req = req.set("Authorization", &format!("Bearer {k}"));
    }
    match req.call() {
        Ok(r) => r.into_string().map_err(|e| e.to_string()),
        Err(ureq::Error::Status(c, _)) => Err(format!("HTTP {c}")),
        Err(e) => Err(format!("network error: {e}")),
    }
}

pub fn latest_release(repo: &str) -> Result<Release, String> {
    let body = get(&format!("https://api.github.com/repos/{}/releases/latest", repo.trim()), None).map_err(|e| if e == "HTTP 404" { "no releases published yet".to_string() } else { e })?;
    let v: serde_json::Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
    let apk = v["assets"].as_array().and_then(|a| a.iter().filter_map(|x| x["browser_download_url"].as_str()).find(|u| u.ends_with(".apk"))).map(str::to_string);
    Ok(Release {
        tag: v["tag_name"].as_str().unwrap_or("").to_string(),
        page: v["html_url"].as_str().unwrap_or("").to_string(),
        apk,
        notes: v["body"].as_str().unwrap_or("").chars().take(600).collect(),
    })
}

pub fn list_models(endpoint: &str, key: &str) -> Result<Vec<String>, String> {
    let body = get(&models_url(endpoint), Some(key))?;
    let v: serde_json::Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
    let mut ids: Vec<String> = v["data"].as_array().map(|a| a.iter().filter_map(|m| m["id"].as_str()).map(str::to_string).collect()).unwrap_or_default();
    ids.sort();
    if ids.is_empty() {
        Err("provider returned no models".into())
    } else {
        Ok(ids)
    }
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn versions() {
        assert!(is_newer("v1.2.0", "1.1.9"));
        assert!(is_newer("2.0", "1.9.9"));
        assert!(!is_newer("1.1.0", "1.1.0"));
        assert!(!is_newer("v1.0.9", "1.1.0"));
        assert!(is_newer("1.1.1", "1.1"));
    }
    #[test]
    fn urls() {
        assert_eq!(models_url("https://integrate.api.nvidia.com/v1/chat/completions"), "https://integrate.api.nvidia.com/v1/models");
        assert_eq!(models_url("http://127.0.0.1:11434/v1/"), "http://127.0.0.1:11434/v1/models");
    }
}
