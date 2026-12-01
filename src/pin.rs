//! App-lock PIN: stored as "salt:hash" (iterated FNV-1a). This keeps casual snoopers out of the app;
//! it is not protection against someone who can read the app's files.

pub fn valid(pin: &str) -> bool {
    (4..=8).contains(&pin.len()) && pin.bytes().all(|b| b.is_ascii_digit())
}

fn digest(salt: u64, pin: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325 ^ salt;
    for round in 0..4000u32 {
        for b in pin.bytes().chain(round.to_le_bytes()).chain(salt.to_le_bytes()) {
            h ^= b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
    }
    h
}

/// Create the stored form for a new PIN.
pub fn make(pin: &str) -> String {
    let salt = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(7) ^ 0x9E3779B97F4A7C15;
    format!("{salt:x}:{:x}", digest(salt, pin))
}

pub fn verify(pin: &str, stored: &str) -> bool {
    let Some((s, h)) = stored.split_once(':') else { return false };
    let (Ok(salt), Ok(want)) = (u64::from_str_radix(s, 16), u64::from_str_radix(h, 16)) else { return false };
    digest(salt, pin) == want
}

/// Seconds to wait after `fails` wrong attempts in a row (none for the first 4).
pub fn lockout_secs(fails: u32) -> u64 {
    if fails < 5 {
        0
    } else {
        (30u64 << (fails - 5).min(6)).min(1800)
    }
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn roundtrip() {
        let s = make("1234");
        assert!(verify("1234", &s));
        assert!(!verify("1235", &s));
        assert!(!verify("1234", "garbage"));
        assert_ne!(make("1234").split(':').next(), None);
    }
    #[test]
    fn rules() {
        assert!(valid("1234") && valid("12345678"));
        assert!(!valid("123") && !valid("123456789") && !valid("12a4") && !valid(""));
        assert_eq!(lockout_secs(4), 0);
        assert_eq!(lockout_secs(5), 30);
        assert_eq!(lockout_secs(6), 60);
        assert_eq!(lockout_secs(50), 1800);
    }
}
