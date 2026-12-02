//! Finds URLs, IPs, e-mails, API keys/tokens and long encoded blobs in any bytes (std-only, no regex).

#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    pub kind: &'static str,
    pub value: String,
    pub offset: usize,
}

const PREFIXES: &[(&str, &str, usize)] = &[
    ("AIza", "Google API key", 39),
    ("AKIA", "AWS access key id", 20),
    ("ASIA", "AWS temp key id", 20),
    ("ghp_", "GitHub token", 40),
    ("gho_", "GitHub OAuth token", 40),
    ("github_pat_", "GitHub fine-grained token", 50),
    ("sk-ant-", "Anthropic API key", 40),
    ("sk-", "OpenAI-style secret key", 30),
    ("xoxb-", "Slack bot token", 30),
    ("xoxp-", "Slack user token", 30),
    ("nvapi-", "NVIDIA API key", 40),
    ("hf_", "Hugging Face token", 30),
    ("SG.", "SendGrid key", 40),
    ("AAAA", "Firebase/FCM-style key", 60),
];

fn is_tok(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b'/' | b'+' | b'@')
}

fn is_url_char(b: u8) -> bool {
    b.is_ascii_graphic() && !matches!(b, b'"' | b'\'' | b'<' | b'>' | b'\\' | b'`' | b'{' | b'}' | b'|' | b'^')
}

fn hex_ratio(s: &[u8]) -> bool {
    s.iter().all(|b| b.is_ascii_hexdigit())
}

fn is_ip(s: &str) -> bool {
    let p: Vec<&str> = s.split('.').collect();
    p.len() == 4 && p.iter().all(|x| !x.is_empty() && x.len() <= 3 && x.bytes().all(|b| b.is_ascii_digit()) && x.parse::<u16>().map_or(false, |n| n <= 255))
}

/// Scan `data` (binary safe). Caps each kind so huge files stay readable.
pub fn scan(data: &[u8]) -> Vec<Hit> {
    let mut hits: Vec<Hit> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut push = |hits: &mut Vec<Hit>, kind: &'static str, value: String, offset: usize| {
        if seen.insert((kind, value.clone())) && hits.iter().filter(|h| h.kind == kind).count() < 200 {
            hits.push(Hit { kind, value, offset });
        }
    };
    let n = data.len();
    let mut i = 0;
    while i < n {
        // URLs
        if data[i..].starts_with(b"http://") || data[i..].starts_with(b"https://") || data[i..].starts_with(b"ws://") || data[i..].starts_with(b"wss://") {
            let mut j = i;
            while j < n && is_url_char(data[j]) && j - i < 300 {
                j += 1;
            }
            let u = String::from_utf8_lossy(&data[i..j]).trim_end_matches(['.', ',', ';', ')']).to_string();
            if u.len() > 10 {
                push(&mut hits, "URL", u, i);
            }
            i = j.max(i + 1);
            continue;
        }
        // token-like runs
        if is_tok(data[i]) && (i == 0 || !is_tok(data[i - 1])) {
            let mut j = i;
            while j < n && is_tok(data[j]) && j - i < 400 {
                j += 1;
            }
            let run = &data[i..j];
            let s = String::from_utf8_lossy(run).to_string();
            let mut matched = false;
            for (p, kind, min) in PREFIXES {
                if s.starts_with(p) && s.len() >= *min && s.len() <= *min + 60 && s.bytes().filter(|b| b.is_ascii_digit()).count() >= 2 {
                    push(&mut hits, kind, s.clone(), i);
                    matched = true;
                    break;
                }
            }
            if !matched {
                if s.matches('.').count() == 2 && s.starts_with("eyJ") && s.len() > 40 {
                    push(&mut hits, "JWT", s.clone(), i);
                } else if is_ip(&s) && s != "0.0.0.0" && !s.starts_with("127.") {
                    push(&mut hits, "IPv4", s.clone(), i);
                } else if s.len() >= 32 && s.len() <= 128 && hex_ratio(run) && (s.len() == 32 || s.len() == 40 || s.len() == 64) && s.bytes().any(|b| b.is_ascii_digit()) && s.bytes().any(|b| b.is_ascii_alphabetic()) {
                    push(&mut hits, "hex hash/key", s.clone(), i);
                } else if s.len() >= 40 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'/') && s.bytes().any(|b| b.is_ascii_uppercase()) && s.bytes().any(|b| b.is_ascii_lowercase()) && s.bytes().any(|b| b.is_ascii_digit()) {
                    push(&mut hits, "base64 blob", s.clone(), i);
                } else if let Some(at) = s.find('@') {
                    let (l, d) = (&s[..at], &s[at + 1..]);
                    if !l.is_empty() && d.contains('.') && !d.ends_with('.') && d.len() > 3 && d.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-') && l.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b'+')) {
                        push(&mut hits, "e-mail", s.clone(), i);
                    }
                }
            }
            i = j.max(i + 1);
            continue;
        }
        i += 1;
    }
    // key = "value" assignments that look like secrets
    let text = String::from_utf8_lossy(data);
    for line in text.lines().take(200_000) {
        let low = line.to_ascii_lowercase();
        for key in ["password", "passwd", "secret", "api_key", "apikey", "token", "auth", "private_key"] {
            if let Some(p) = low.find(key) {
                if let Some(q) = line[p..].find(['=', ':']) {
                    let v = line[p + q + 1..].trim().trim_matches(['"', '\'', ',', ';', ' ']);
                    if v.len() >= 6 && v.len() <= 120 && !v.contains(' ') && !v.starts_with("function") && !v.starts_with("self") {
                        push(&mut hits, "secret-looking assignment", format!("{}: {}", &line[p..p + key.len()], v), 0);
                    }
                }
                break;
            }
        }
    }
    hits.sort_by_key(|h| (h.kind, h.offset));
    hits
}

pub fn render(hits: &[Hit], limit_per_kind: usize) -> String {
    if hits.is_empty() {
        return "No URLs, keys or tokens found.\n".into();
    }
    let mut kinds: Vec<&str> = hits.iter().map(|h| h.kind).collect();
    kinds.dedup();
    let mut out = format!("{} finding(s)\n", hits.len());
    for k in kinds {
        let v: Vec<&Hit> = hits.iter().filter(|h| h.kind == k).collect();
        out += &format!("\n{k} ({})\n", v.len());
        for h in v.iter().take(limit_per_kind) {
            let val = if h.value.len() > 140 { format!("{}…", &h.value[..140]) } else { h.value.clone() };
            out += &format!("  {val}\n");
        }
        if v.len() > limit_per_kind {
            out += &format!("  … {} more\n", v.len() - limit_per_kind);
        }
    }
    out
}

#[cfg(test)]
mod t {
    use super::*;
    fn kinds(d: &[u8]) -> Vec<&'static str> {
        scan(d).iter().map(|h| h.kind).collect()
    }
    #[test]
    fn finds_url_and_ip() {
        let h = scan(b"x = 'https://api.example.com/v1/login?a=1' ; ip 10.20.30.40 ok");
        assert!(h.iter().any(|h| h.kind == "URL" && h.value == "https://api.example.com/v1/login?a=1"));
        assert!(h.iter().any(|h| h.kind == "IPv4" && h.value == "10.20.30.40"));
    }
    #[test]
    fn finds_keys() {
        let k = kinds(b"key=AIzaSyA1234567890abcdefghijklmnopqrstuv9 and ghp_abcdefghijklmnopqrstuvwxyz0123456789ab");
        assert!(k.contains(&"Google API key"), "{k:?}");
        assert!(k.contains(&"GitHub token"), "{k:?}");
    }
    #[test]
    fn email_jwt_hash() {
        let k = kinds(b"mail bob.x@mail.example.org eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.abcdefghijklmnopqrstuvwxyz0123 d41d8cd98f00b204e9800998ecf8427e");
        assert!(k.contains(&"e-mail") && k.contains(&"JWT") && k.contains(&"hex hash/key"), "{k:?}");
    }
    #[test]
    fn assignment() {
        let h = scan(b"local password = \"hunter2hunter2\"\nlocal x = 5\n");
        assert!(h.iter().any(|h| h.kind == "secret-looking assignment" && h.value.contains("hunter2hunter2")));
    }
    #[test]
    fn nothing() {
        assert!(scan(b"print('hello world')").is_empty());
        assert_eq!(render(&[], 5), "No URLs, keys or tokens found.\n");
    }
}
