//! Projects: a named group of files + chats + instructions. Stored as a small tab-separated text file (std only).

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Project {
    pub name: String,
    pub instructions: String,
    pub files: Vec<String>,
    pub chats: Vec<String>,
}

fn esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('\n', "\\n").replace('\t', "\\t").replace('\r', "")
}
fn unesc(s: &str) -> String {
    let mut o = String::new();
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c == '\\' {
            match it.next() {
                Some('n') => o.push('\n'),
                Some('t') => o.push('\t'),
                Some(x) => o.push(x),
                None => {}
            }
        } else {
            o.push(c);
        }
    }
    o
}

pub fn serialize(ps: &[Project]) -> String {
    let mut s = String::new();
    for p in ps {
        s += &format!("P\t{}\n", esc(&p.name));
        if !p.instructions.is_empty() {
            s += &format!("I\t{}\n", esc(&p.instructions));
        }
        for f in &p.files {
            s += &format!("F\t{}\n", esc(f));
        }
        for c in &p.chats {
            s += &format!("C\t{}\n", esc(c));
        }
    }
    s
}

pub fn parse(s: &str) -> Vec<Project> {
    let mut out: Vec<Project> = Vec::new();
    for line in s.lines() {
        let Some((k, v)) = line.split_once('\t') else { continue };
        let v = unesc(v);
        if k == "P" {
            out.push(Project { name: v, ..Default::default() });
            continue;
        }
        let Some(p) = out.last_mut() else { continue };
        match k {
            "I" => p.instructions = v,
            "F" if !p.files.contains(&v) => p.files.push(v),
            "C" if !p.chats.contains(&v) => p.chats.push(v),
            _ => {}
        }
    }
    out
}

/// Text put in front of the user's message so the agent follows the project's rules.
pub fn preamble(p: &Project) -> String {
    let mut s = format!("[Project: {}]\n", p.name);
    if !p.instructions.trim().is_empty() {
        s += &format!("Project instructions (always follow):\n{}\n", p.instructions.trim());
    }
    if !p.files.is_empty() {
        let names: Vec<&str> = p.files.iter().map(|f| f.rsplit('/').next().unwrap_or(f)).collect();
        s += &format!("Project files: {}\n", names.join(", "));
    }
    s + "\n"
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn roundtrip_with_special_chars() {
        let ps = vec![
            Project { name: "Tool\tX".into(), instructions: "line1\nline2 \\ end".into(), files: vec!["/a/b.lua".into(), "/c d/e.apk".into()], chats: vec!["1f".into()] },
            Project { name: "Empty".into(), ..Default::default() },
        ];
        assert_eq!(parse(&serialize(&ps)), ps);
    }
    #[test]
    fn ignores_garbage_and_dupes() {
        let ps = parse("junk\nF\torphan\nP\tA\nF\tx\nF\tx\nC\t1\nC\t1\nZ\tq\n");
        assert_eq!(ps.len(), 1);
        assert_eq!(ps[0].files, vec!["x"]);
        assert_eq!(ps[0].chats, vec!["1"]);
    }
    #[test]
    fn preamble_has_rules() {
        let p = Project { name: "N".into(), instructions: " be brief ".into(), files: vec!["/x/y.lua".into()], chats: vec![] };
        let t = preamble(&p);
        assert!(t.contains("[Project: N]") && t.contains("be brief") && t.contains("y.lua") && !t.contains("/x/"));
    }
}
