//! In-app updater helpers (pure, unit-tested): file names, digest parsing, stale-APK detection.
//! Download lives in `net`, installing in `android_perm`, UI in `android_app::extras`.

/// Local file name for a release tag, e.g. `v1.8.1` -> `Kryptx-v1.8.1.apk`.
pub fn apk_name(tag: &str) -> String {
    let t: String = tag.trim().chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_')).collect();
    let t = if t.starts_with('v') { t } else { format!("v{t}") };
    format!("Kryptx-{t}.apk")
}

/// GitHub asset digest `sha256:abcd...` -> lowercase hex.
pub fn parse_digest(d: &str) -> Option<String> {
    let h = d.trim().strip_prefix("sha256:")?.to_ascii_lowercase();
    (h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit())).then_some(h)
}

fn ver(s: &str) -> Vec<u32> {
    s.trim_start_matches(['v', 'V']).split(['.', '-']).map_while(|p| p.parse::<u32>().ok()).collect()
}

/// True when `file` is a Kryptx update APK for `current` or an older version (safe to delete).
pub fn is_stale(file: &str, current: &str) -> bool {
    let Some(rest) = file.strip_prefix("Kryptx-").and_then(|r| r.strip_suffix(".apk")) else { return false };
    let (a, b) = (ver(rest), ver(current));
    !a.is_empty() && a <= b
}

/// Rough sanity check of a downloaded APK: size and zip magic.
pub fn looks_like_apk(head: &[u8], size: u64) -> Result<(), String> {
    if size < 1_000_000 {
        return Err(format!("file is only {size} bytes - not a full APK"));
    }
    if !head.starts_with(b"PK") {
        return Err("not an APK (missing zip header)".into());
    }
    Ok(())
}

pub fn progress_text(done: u64, total: u64) -> String {
    let mb = |n: u64| format!("{:.1} MB", n as f64 / 1_048_576.0);
    if total > 0 {
        format!("{} / {} ({}%)", mb(done), mb(total), (done * 100 / total).min(100))
    } else {
        mb(done)
    }
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn names() {
        assert_eq!(apk_name("v1.8.1"), "Kryptx-v1.8.1.apk");
        assert_eq!(apk_name("1.8.1"), "Kryptx-v1.8.1.apk");
        assert_eq!(apk_name("v1/../x"), "Kryptx-v1..x.apk");
    }
    #[test]
    fn digest() {
        let h = "a".repeat(64);
        assert_eq!(parse_digest(&format!("sha256:{}", h.to_uppercase())), Some(h));
        assert_eq!(parse_digest("sha1:abc"), None);
        assert_eq!(parse_digest("sha256:zz"), None);
    }
    #[test]
    fn stale() {
        assert!(is_stale("Kryptx-v1.8.0.apk", "1.8.0"));
        assert!(is_stale("Kryptx-v1.7.9.apk", "1.8.0"));
        assert!(!is_stale("Kryptx-v1.9.0.apk", "1.8.0"));
        assert!(!is_stale("other.apk", "1.8.0"));
        assert!(!is_stale("Kryptx-v1.10.0.apk", "1.9.0"));
    }
    #[test]
    fn apk_check() {
        assert!(looks_like_apk(b"PK\x03\x04", 5_000_000).is_ok());
        assert!(looks_like_apk(b"PK", 10).is_err());
        assert!(looks_like_apk(b"<html", 5_000_000).is_err());
        assert_eq!(progress_text(1_048_576, 2_097_152), "1.0 MB / 2.0 MB (50%)");
    }
}
