//! AI skills (Claude-style SKILL.md): parsing, built-ins, user skills on disk, import URLs and the JSON the
//! Python agent reads. std-only so it can be unit tested.

use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct Skill {
    pub name: String,
    pub description: String,
    pub body: String,
    pub builtin: bool,
}

pub const BUILTIN: &[(&str, &str)] = &[
    ("code-review", include_str!("../skills/code-review.md")),
    ("explain-code", include_str!("../skills/explain-code.md")),
    ("fix-failing-tests", include_str!("../skills/fix-failing-tests.md")),
    ("git-helper", include_str!("../skills/git-helper.md")),
    ("new-project", include_str!("../skills/new-project.md")),
    ("readme-writer", include_str!("../skills/readme-writer.md")),
    ("refactor", include_str!("../skills/refactor.md")),
    ("write-tests", include_str!("../skills/write-tests.md")),
];

/// Lowercase file-safe name.
pub fn slug(s: &str) -> String {
    let mut o: String = s.trim().to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    while o.contains("--") {
        o = o.replace("--", "-");
    }
    o.trim_matches('-').chars().take(48).collect()
}

/// Parse a SKILL.md (frontmatter with name/description, then the body).
pub fn parse(text: &str, fallback_name: &str, builtin: bool) -> Option<Skill> {
    let t = text.trim_start_matches('\u{feff}').trim();
    if t.is_empty() {
        return None;
    }
    let (mut name, mut desc, mut body) = (String::new(), String::new(), t.to_string());
    if let Some(rest) = t.strip_prefix("---") {
        if let Some(end) = rest.find("\n---") {
            for line in rest[..end].lines() {
                if let Some((k, v)) = line.split_once(':') {
                    let v = v.trim().trim_matches(['"', '\'']).to_string();
                    match k.trim() {
                        "name" => name = v,
                        "description" => desc = v,
                        _ => {}
                    }
                }
            }
            body = rest[end + 4..].trim().to_string();
        }
    }
    let name = slug(if name.is_empty() { fallback_name } else { &name });
    if name.is_empty() || body.is_empty() {
        return None;
    }
    if desc.is_empty() {
        desc = body.lines().find(|l| !l.trim().is_empty()).unwrap_or("").trim_start_matches('#').trim().chars().take(120).collect();
    }
    Some(Skill { name, description: desc, body: body.chars().take(20_000).collect(), builtin })
}

pub fn builtins() -> Vec<Skill> {
    BUILTIN.iter().filter_map(|(n, t)| parse(t, n, true)).collect()
}

/// User skills: `<dir>/<name>/SKILL.md` or `<dir>/<name>.md`.
pub fn load_user(dir: &Path) -> Vec<Skill> {
    let mut v = Vec::new();
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            let (file, fallback) = if p.is_dir() { (p.join("SKILL.md"), e.file_name().to_string_lossy().into_owned()) } else if p.extension().map_or(false, |x| x == "md") { (p.clone(), p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()) } else { continue };
            if let Some(s) = std::fs::read_to_string(&file).ok().and_then(|t| parse(&t, &fallback, false)) {
                v.push(s);
            }
        }
    }
    v
}

/// Built-ins first, user skills override a built-in of the same name; sorted by name.
pub fn all(dir: &Path) -> Vec<Skill> {
    let mut m: Vec<Skill> = builtins();
    for u in load_user(dir) {
        m.retain(|b| b.name != u.name);
        m.push(u);
    }
    m.sort_by(|a, b| a.name.cmp(&b.name));
    m
}

pub fn save_user(dir: &Path, s: &Skill) -> std::io::Result<PathBuf> {
    let d = dir.join(&s.name);
    std::fs::create_dir_all(&d)?;
    let f = d.join("SKILL.md");
    std::fs::write(&f, format!("---\nname: {}\ndescription: {}\n---\n{}\n", s.name, s.description.replace('\n', " "), s.body))?;
    Ok(f)
}

pub fn delete_user(dir: &Path, name: &str) -> bool {
    let n = slug(name);
    !n.is_empty() && std::fs::remove_dir_all(dir.join(&n)).is_ok() || std::fs::remove_file(dir.join(format!("{n}.md"))).is_ok()
}

/// github.com/u/r/blob/b/path -> raw.githubusercontent.com/u/r/b/path (other URLs unchanged).
pub fn raw_url(url: &str) -> String {
    let u = url.trim();
    for pre in ["https://github.com/", "http://github.com/"] {
        if let Some(rest) = u.strip_prefix(pre) {
            let p: Vec<&str> = rest.split('/').collect();
            if p.len() >= 5 && p[2] == "blob" {
                return format!("https://raw.githubusercontent.com/{}/{}/{}/{}", p[0], p[1], p[3], p[4..].join("/"));
            }
        }
    }
    u.to_string()
}

fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 8);
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => {}
            '\t' => o.push_str("\\t"),
            c if (c as u32) < 0x20 => o.push(' '),
            c => o.push(c),
        }
    }
    o
}

/// JSON for the Python agent: enabled skills, pinned ones flagged. {"skills":[{"name","description","body","pinned"}]}
pub fn engine_json(skills: &[Skill], off: &[String], pinned: &[String]) -> String {
    let items: Vec<String> = skills
        .iter()
        .filter(|s| !off.contains(&s.name))
        .map(|s| format!("{{\"name\":\"{}\",\"description\":\"{}\",\"body\":\"{}\",\"pinned\":{}}}", esc(&s.name), esc(&s.description), esc(&s.body), pinned.contains(&s.name)))
        .collect();
    format!("{{\"skills\":[{}]}}", items.join(","))
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn parses_frontmatter() {
        let s = parse("---\nname: My Skill!\ndescription: \"does x\"\n---\n# Title\nbody here", "fb", false).unwrap();
        assert_eq!(s.name, "my-skill");
        assert_eq!(s.description, "does x");
        assert!(s.body.starts_with("# Title"));
    }
    #[test]
    fn no_frontmatter_uses_fallback() {
        let s = parse("# Hello world\nsome text", "My_File", false).unwrap();
        assert_eq!(s.name, "my-file");
        assert_eq!(s.description, "Hello world");
        assert!(parse("   ", "x", false).is_none());
        assert!(parse("---\nname: a\n---\n", "x", false).is_none());
    }
    #[test]
    fn builtins_are_valid() {
        let b = builtins();
        assert_eq!(b.len(), 8);
        for s in &b {
            assert!(!s.description.is_empty() && s.body.len() > 100, "{}", s.name);
        }
        assert!(b.iter().any(|s| s.name == "code-review"));
    }
    #[test]
    fn raw_urls() {
        assert_eq!(raw_url("https://github.com/a/b/blob/main/skills/x/SKILL.md"), "https://raw.githubusercontent.com/a/b/main/skills/x/SKILL.md");
        assert_eq!(raw_url("https://example.com/s.md"), "https://example.com/s.md");
    }
    #[test]
    fn json_is_escaped() {
        let s = Skill { name: "a".into(), description: "q\"uote".into(), body: "l1\nl2\\".into(), builtin: false };
        let j = engine_json(&[s.clone()], &[], &["a".to_string()]);
        assert_eq!(j, "{\"skills\":[{\"name\":\"a\",\"description\":\"q\\\"uote\",\"body\":\"l1\\nl2\\\\\",\"pinned\":true}]}");
        assert_eq!(engine_json(&[s], &["a".to_string()], &[]), "{\"skills\":[]}");
    }
    #[test]
    fn save_load_roundtrip() {
        let d = std::env::temp_dir().join(format!("kx_sk_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let s = Skill { name: "mine".into(), description: "desc".into(), body: "steps".into(), builtin: false };
        save_user(&d, &s).unwrap();
        let all = all(&d);
        assert!(all.iter().any(|x| x.name == "mine" && x.body == "steps"));
        assert!(delete_user(&d, "mine"));
        assert!(!super::all(&d).iter().any(|x| x.name == "mine"));
        let _ = std::fs::remove_dir_all(&d);
    }
}
