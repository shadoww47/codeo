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
    /// SHA-256 of the APK asset as published by GitHub (when available)
    pub sha256: Option<String>,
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
    let asset = v["assets"].as_array().and_then(|a| a.iter().find(|x| x["name"].as_str().map_or(false, |n| n.ends_with(".apk"))));
    let apk = asset.and_then(|x| x["browser_download_url"].as_str()).map(str::to_string);
    let sha256 = asset.and_then(|x| x["digest"].as_str()).and_then(crate::updater::parse_digest);
    Ok(Release {
        sha256,
        tag: v["tag_name"].as_str().unwrap_or("").to_string(),
        page: v["html_url"].as_str().unwrap_or("").to_string(),
        apk,
        notes: v["body"].as_str().unwrap_or("").chars().take(600).collect(),
    })
}

/// Streams `url` into `dest` (via a .part file). `progress(done, total)` is called a few times a second.
pub fn download_to(url: &str, dest: &std::path::Path, progress: &dyn Fn(u64, u64), cancel: &std::sync::atomic::AtomicBool) -> Result<(), String> {
    use std::io::{Read, Write};
    let agent = ureq::AgentBuilder::new().timeout_connect(std::time::Duration::from_secs(20)).timeout_read(std::time::Duration::from_secs(60)).redirects(6).build();
    let resp = agent
        .get(url)
        .set("User-Agent", "kryptx-app")
        .call()
        .map_err(|e| match e {
            ureq::Error::Status(c, _) => format!("HTTP {c}"),
            e => format!("network error: {e}"),
        })?;
    let total: u64 = resp.header("Content-Length").and_then(|v| v.parse().ok()).unwrap_or(0);
    let tmp = dest.with_extension("part");
    let mut f = std::fs::File::create(&tmp).map_err(|e| format!("{}: {e}", tmp.display()))?;
    let mut rd = resp.into_reader();
    let (mut buf, mut done, mut last) = (vec![0u8; 64 * 1024], 0u64, std::time::Instant::now());
    loop {
        if cancel.load(std::sync::atomic::Ordering::SeqCst) {
            drop(f);
            let _ = std::fs::remove_file(&tmp);
            return Err("cancelled".into());
        }
        let n = rd.read(&mut buf).map_err(|e| format!("download interrupted: {e}"))?;
        if n == 0 {
            break;
        }
        f.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        done += n as u64;
        if last.elapsed() > std::time::Duration::from_millis(200) {
            progress(done, total);
            last = std::time::Instant::now();
        }
    }
    drop(f);
    std::fs::rename(&tmp, dest).map_err(|e| e.to_string())?;
    progress(done, total.max(done));
    Ok(())
}

/// Small text download (skills, notes): max 300 KB.
pub fn fetch_text(url: &str) -> Result<String, String> {
    use std::io::Read;
    let resp = ureq::get(url).set("User-Agent", "kryptx-app").timeout(std::time::Duration::from_secs(20)).call().map_err(|e| match e {
        ureq::Error::Status(c, _) => format!("HTTP {c}"),
        e => format!("network error: {e}"),
    })?;
    let mut s = String::new();
    resp.into_reader().take(300 * 1024).read_to_string(&mut s).map_err(|e| e.to_string())?;
    Ok(s)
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
