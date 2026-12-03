//! Kryo voice helpers (std only): turn a spoken or typed order into an app command, and make replies speakable.

fn norm(s: &str) -> String {
    let mut t: String = s.to_lowercase().chars().map(|c| if c.is_alphanumeric() || c == ' ' { c } else { ' ' }).collect();
    t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    t
}

const FILLERS: [&str; 12] = ["hey", "ok", "okay", "hi", "kryo", "please", "can you", "could you", "would you", "will you", "i want you to", "i want to"];

/// Splits a leading wake word ("hey kryo", "ok kryo", "kryo") off the text. Returns (had_wake_word, rest).
pub fn strip_wake(text: &str) -> (bool, String) {
    let t = text.trim();
    let low = t.to_lowercase();
    for w in ["hey kryo", "ok kryo", "okay kryo", "hi kryo", "kryo"] {
        if let Some(rest) = low.strip_prefix(w) {
            if rest.is_empty() || rest.starts_with(|c: char| !c.is_alphanumeric()) {
                let n = w.len();
                return (true, t[n.min(t.len())..].trim_start_matches([',', ':', '.', ' ']).to_string());
            }
        }
    }
    (false, t.to_string())
}

fn has(s: &str, p: &str) -> bool {
    // whole-word / whole-phrase match
    let padded = format!(" {s} ");
    padded.contains(&format!(" {p} "))
}
fn any(s: &str, ps: &[&str]) -> bool {
    ps.iter().any(|p| has(s, p))
}

const PAGES: [(&str, &[&str]); 15] = [
    ("/home", &["home", "home screen", "dashboard"]),
    ("/chat", &["chat", "conversation"]),
    ("/files", &["files", "file", "file manager", "file browser"]),
    ("/outputs", &["outputs", "output", "results"]),
    ("/tools", &["tools", "tool"]),
    ("/settings", &["settings", "setting", "preferences"]),
    ("/projects", &["projects", "project"]),
    ("/skills", &["skills", "skill"]),
    ("/notes", &["notes", "note"]),
    ("/compare", &["compare", "diff"]),
    ("/help", &["help"]),
    ("/about", &["about"]),
    ("/usage", &["usage", "tokens"]),
    ("/scripts", &["scripts", "script"]),
    ("/chats", &["history", "saved chats", "chat history", "old chats"]),
];

/// Maps a short order to an in-app slash command. `None` means "this is a question for the AI".
pub fn intent(text: &str) -> Option<String> {
    let mut s = norm(text);
    for f in FILLERS {
        s = format!(" {s} ").replace(&format!(" {f} "), " ").trim().to_string();
    }
    if s.is_empty() || s.split(' ').count() > 8 {
        return None;
    }
    if any(&s, &["stop talking", "be quiet", "shut up", "silence", "hush", "quiet"]) {
        return Some("/hush".into());
    }
    if any(&s, &["repeat", "say that again", "read that again", "read it", "read it again", "read that", "say it again"]) {
        return Some("/speak".into());
    }
    if s == "stop" || s == "cancel" || s == "abort" || s == "stop it" {
        return Some("/stop".into());
    }
    if any(&s, &["new chat", "new conversation", "start over", "fresh chat"]) {
        return Some("/new".into());
    }
    if any(&s, &["clear chat", "clear the chat", "clear screen"]) {
        return Some("/clear".into());
    }
    if any(&s, &["retry", "try again", "do it again"]) {
        return Some("/retry".into());
    }
    if any(&s, &["clean", "tidy", "clean up", "tidy up"]) && any(&s, &["file", "script", "code", "this", "it", "lua", "up"]) || s == "clean" {
        return Some("/clean".into());
    }
    if any(&s, &["full report", "full analysis", "analyze", "analyse", "analyze it", "analyze this file", "analyze the file"]) {
        return Some("/full".into());
    }
    if any(&s, &["hidden strings", "decrypt strings", "find strings"]) {
        return Some("/lstrings".into());
    }
    if any(&s, &["secrets", "find secrets", "find keys", "api keys"]) {
        return Some("/secrets".into());
    }
    if any(&s, &["manifest", "show manifest", "permissions"]) {
        return Some("/manifest".into());
    }
    if any(&s, &["screenshot", "attach screenshot", "latest screenshot", "attach my screenshot"]) {
        return Some("/shot".into());
    }
    if any(&s, &["offline mode", "go offline", "offline"]) {
        return Some("/offline".into());
    }
    if any(&s, &["export report", "html report", "make html", "make a report", "export html"]) {
        return Some("/html".into());
    }
    if any(&s, &["fix everything", "fix the app", "fix problems", "fix it all"]) {
        return Some("/fix".into());
    }
    if any(&s, &["check for updates", "update the app", "check update", "check updates"]) {
        return Some("/settings".into());
    }
    let nav = any(&s, &["open", "go to", "show", "show me", "take me to", "switch to", "go", "launch"]);
    if nav {
        for (cmd, names) in PAGES {
            if names.iter().any(|n| has(&s, n)) {
                return Some(cmd.to_string());
            }
        }
    }
    None
}

/// Reply text prepared for a speech engine: no markdown, no code blocks, no URLs, limited length.
pub fn speech_text(md: &str, max: usize) -> String {
    let mut out = String::new();
    let mut fence = false;
    for line in md.lines() {
        if line.trim_start().starts_with("```") {
            if !fence {
                out.push_str(" (code omitted). ");
            }
            fence = !fence;
            continue;
        }
        if fence {
            continue;
        }
        let l = line.trim().trim_start_matches(['#', '-', '*', '>', ' ']);
        let cleaned: String = l.replace(['`', '*', '_', '|'], "").split_whitespace().filter(|w| !w.starts_with("http://") && !w.starts_with("https://")).collect::<Vec<_>>().join(" ");
        if !cleaned.is_empty() {
            out.push_str(&cleaned);
            out.push_str(". ");
        }
        if out.chars().count() > max {
            break;
        }
    }
    let t: String = out.chars().take(max).collect();
    t.trim().to_string()
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn wake_word() {
        assert_eq!(strip_wake("Hey Kryo, open files"), (true, "open files".into()));
        assert_eq!(strip_wake("kryo new chat"), (true, "new chat".into()));
        assert_eq!(strip_wake("kryotype is a word"), (false, "kryotype is a word".into()));
        assert_eq!(strip_wake("open files"), (false, "open files".into()));
    }
    #[test]
    fn orders() {
        let cases = [
            ("Open the files", Some("/files")),
            ("hey kryo, please go to settings", Some("/settings")),
            ("show me my projects", Some("/projects")),
            ("take me to home", Some("/home")),
            ("start a new chat", Some("/new")),
            ("new chat", Some("/new")),
            ("stop", Some("/stop")),
            ("be quiet", Some("/hush")),
            ("read that again", Some("/speak")),
            ("clean up this script", Some("/clean")),
            ("analyze this file", Some("/full")),
            ("attach my latest screenshot", Some("/shot")),
            ("turn on offline mode", Some("/offline")),
            ("what does this lua script do", None),
            ("explain how moonsec works in detail with every layer please", None),
            ("open", None),
        ];
        for (t, want) in cases {
            assert_eq!(intent(t).as_deref(), want, "{t}");
        }
    }
    #[test]
    fn speech_strips_markup() {
        let t = speech_text("# Result\n- **found** `3` urls: https://x.io/a\n```lua\nprint(1)\n```\ndone", 200);
        assert!(t.contains("Result. found 3 urls:"), "{t}");
        assert!(!t.contains("print") && !t.contains("http") && !t.contains('`') && !t.contains('*'));
        assert!(t.ends_with("done."), "{t}");
        assert_eq!(speech_text(&"word ".repeat(200), 50).chars().count() <= 50, true);
    }
}
