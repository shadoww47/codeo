//! Command and path safety, and a secret scanner. A guard rail against mistakes, not a security boundary.
const BLOCKED: [&str; 26] = [
    " rm -rf /", " rm -fr /", " mkfs", " dd if=", " reboot ", " su ", " pm uninstall", " pm clear", "/data/data",
    " chmod -r 777 /", " chown -r ", ":(){", " > /dev/sd", " mv / ", " git push --force", " git push -f", " git reset --hard origin",
    " format ", " shutdown", " poweroff", " halt ", " rm -rf ~", " rm -rf $home", " rm -rf *", " curl | sh", " wget | sh",
];

/// Returns Some(pattern) when the command matches a blocked pattern.
pub fn check_command(cmd: &str) -> Option<String> {
    let mut low = String::from(" ");
    for c in cmd.to_lowercase().chars() { low.push(if matches!(c, '\n' | ';' | '&' | '|') { ' ' } else { c }); }
    low.push(' ');
    let squeezed: String = {
        let mut s = String::new();
        let mut prev_space = false;
        for c in low.chars() { if c == ' ' { if !prev_space { s.push(c); } prev_space = true; } else { s.push(c); prev_space = false; } }
        s
    };
    for bad in BLOCKED.iter() {
        let b: String = { let mut s = String::new(); let mut p = false; for c in bad.chars() { if c == ' ' { if !p { s.push(c); } p = true; } else { s.push(c); p = false; } } s };
        if squeezed.contains(&b) { return Some(bad.trim().to_string()); }
    }
    None
}

/// Joins `rel` to `root` lexically and refuses anything that climbs out of `root`.
pub fn safe_path(root: &str, rel: &str) -> Result<String, String> {
    let mut parts: Vec<&str> = root.split('/').filter(|p| !p.is_empty()).collect();
    let base = parts.len();
    let abs = rel.starts_with('/');
    if abs { parts.clear(); }
    let floor = if abs { 0 } else { base };
    for p in rel.split('/') {
        match p {
            "" | "." => {}
            ".." => { if parts.len() <= floor && !abs { return Err("path leaves the project folder".into()); } parts.pop(); }
            x => parts.push(x),
        }
    }
    let joined = format!("/{}", parts.join("/"));
    let r = format!("/{}", root.split('/').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("/"));
    if joined == r || joined.starts_with(&format!("{}/", r.trim_end_matches('/'))) || r == "/" { Ok(joined) } else { Err("path is outside the project folder".into()) }
}

pub struct Secret { pub kind: &'static str, pub line: usize, pub preview: String }

fn mask(s: &str) -> String {
    let c: Vec<char> = s.chars().collect();
    if c.len() <= 8 { return "****".into(); }
    format!("{}...{}", c[..4].iter().collect::<String>(), c[c.len() - 3..].iter().collect::<String>())
}

fn token_at(line: &str, prefix: &str, min_len: usize) -> Option<String> {
    let i = line.find(prefix)?;
    let t: String = line[i..].chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-').collect();
    if t.len() >= min_len { Some(t) } else { None }
}

pub fn scan_secrets(text: &str) -> Vec<Secret> {
    let rules: [(&str, &str, usize); 10] = [
        ("OpenAI-style key", "sk-", 24), ("GitHub token", "ghp_", 30), ("GitHub token", "github_pat_", 30), ("GitHub token", "gho_", 30),
        ("AWS access key", "AKIA", 20), ("Google API key", "AIza", 35), ("Slack token", "xoxb-", 20), ("Slack token", "xoxp-", 20),
        ("Groq key", "gsk_", 30), ("NVIDIA key", "nvapi-", 30),
    ];
    let mut out = vec![];
    for (i, line) in text.lines().enumerate() {
        for (kind, pre, min) in rules.iter() {
            if let Some(t) = token_at(line, pre, *min) { out.push(Secret { kind, line: i + 1, preview: mask(&t) }); }
        }
        if line.contains("-----BEGIN") && line.contains("PRIVATE KEY") { out.push(Secret { kind: "Private key", line: i + 1, preview: "-----BEGIN ...".into() }); }
        let low = line.to_lowercase();
        for key in ["password", "passwd", "secret", "api_key", "apikey", "token"] {
            if let Some(p) = low.find(key) {
                let rest = &line[p + key.len()..];
                let rest = rest.trim_start_matches(|c: char| c == '"' || c == '\'' || c == ' ');
                if rest.starts_with('=') || rest.starts_with(':') {
                    let v = rest[1..].trim().trim_matches(|c| c == '"' || c == '\'' || c == ',' || c == ';');
                    if v.len() >= 8 && !v.contains(' ') && !v.starts_with("$") && !v.starts_with("{") && !v.starts_with("<") && !v.to_lowercase().contains("example") && !v.contains("(") {
                        out.push(Secret { kind: "Assignment", line: i + 1, preview: mask(v) });
                        break;
                    }
                }
            }
        }
    }
    out
}
