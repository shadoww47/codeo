//! Text output of the terminal chat's extension commands: /skills /plugin /mcp /hooks /memory /init.
//! Everything returns plain text; the chat prints it. Plugin installs ask for confirmation in chat_tui.

use crate::{ext, mcp, skills};
use std::path::{Path, PathBuf};

pub const INIT_PROMPT: &str = "Look around this project folder (list files, read the README, build files and main sources) and write a file named KRYPTX.md in the project root. \
It is the project's memory that you will read at the start of every chat. Keep it under 60 lines: what the project is, how to build and test it, the main folders and files, \
conventions to follow, and anything you must avoid. If KRYPTX.md already exists, read it first and improve it instead of replacing it. Then finish with a one-line summary.";

pub const HOOKS_EXAMPLE: &str = r#"{
  "hooks": {
    "PreToolUse":  [ { "matcher": "sh", "command": "echo checking $KRYPTX_TOOL" } ],
    "PostToolUse": [ { "matcher": "write_file", "command": "echo file written" } ],
    "UserPromptSubmit": [ { "command": "date" } ],
    "Stop": [ { "command": "echo done" } ]
  }
}
// Save as ~/.kryptx/settings.json (all projects) or <project>/.kryptx/settings.json (needs /trust).
// A PreToolUse hook that exits with code 2 blocks the tool; its output is shown to the agent.
// Hooks get KRYPTX_EVENT, KRYPTX_TOOL and KRYPTX_INPUT_FILE (JSON of the action) in the environment.
"#;

fn red(s: &str) -> String {
    format!("\x1b[31m✗ {s}\x1b[0m")
}

pub fn skills_cmd(home: &Path, project: &Path, arg: &str) -> String {
    let (sub, rest) = arg.split_once(char::is_whitespace).map(|(a, b)| (a, b.trim())).unwrap_or((arg, ""));
    let user_dir = home.join("skills");
    match sub {
        "install" | "add" => {
            if rest.is_empty() {
                return "usage: /skills install <github file/folder url | raw .md url | path to a .md file or a skill folder>".into();
            }
            install_skill(&user_dir, rest).unwrap_or_else(|e| red(&e))
        }
        "remove" | "rm" | "delete" => {
            if rest.is_empty() {
                "usage: /skills remove <name>".into()
            } else if skills::delete_user(&user_dir, rest) {
                format!("removed skill {rest}")
            } else {
                red(&format!("no user skill called {rest} (built-in, plugin and project skills are removed with their owner)"))
            }
        }
        _ => {
            let mut out = String::new();
            let mut seen: Vec<String> = Vec::new();
            let dirs = ext::skill_dirs(home, Some(project));
            for b in skills::builtins() {
                out += &format!("  {:<22} built-in   {}\n", b.name, crate::util::short(&b.description, 70));
                seen.push(b.name);
            }
            for (i, d) in dirs.iter().enumerate() {
                let label = if i == 0 { "user".to_string() } else if i + 1 == dirs.len() { "project".to_string() } else { format!("plugin {}", d.parent().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()) };
                for s in skills::load_user(d) {
                    out += &format!("  {:<22} {:<10} {}\n", s.name, crate::util::short(&label, 10), crate::util::short(&s.description, 70));
                }
            }
            if out.is_empty() {
                out = "no skills\n".into();
            }
            out + "\x1b[2mAsk the agent to install a skill, or use Ctrl+K > Skills. The agent loads a skill by itself when it fits the task.\x1b[0m"
        }
    }
}

pub fn install_skill(user_dir: &Path, src: &str) -> Result<String, String> {
    let local = PathBuf::from(src.trim_matches('"'));
    let (text, fallback) = if local.is_dir() {
        let f = local.join("SKILL.md");
        (std::fs::read_to_string(&f).map_err(|_| format!("{} has no SKILL.md", local.display()))?, local.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())
    } else if local.is_file() {
        (std::fs::read_to_string(&local).map_err(|e| e.to_string())?, local.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())
    } else if src.starts_with("http://") || src.starts_with("https://") {
        let url = skills::raw_url(src);
        let t = crate::net::fetch_text(&url)?;
        let stem = url.trim_end_matches('/').rsplit('/').next().unwrap_or("skill").trim_end_matches(".md").to_string();
        let stem = if stem.eq_ignore_ascii_case("SKILL") { url.trim_end_matches('/').rsplit('/').nth(1).unwrap_or("skill").to_string() } else { stem };
        (t, stem)
    } else {
        return Err(format!("cannot find {src}"));
    };
    let s = skills::parse(&text, &fallback, false).ok_or("that file is not a skill (it needs text, optionally with name/description front matter)")?;
    let f = skills::save_user(user_dir, &s).map_err(|e| e.to_string())?;
    Ok(format!("installed skill {} ({})", s.name, f.display()))
}

pub fn plugin_list(home: &Path) -> String {
    let v = ext::list_plugins(home);
    if v.is_empty() {
        return "no plugins installed.\n\x1b[2mAsk the agent to install one, or use Ctrl+K > Plugins (user/repo, GitHub or .zip URL, folder, .zip file)\x1b[0m".into();
    }
    let mut out = String::new();
    for p in v {
        let c = ext::contents(&p.dir);
        out += &format!("  {:<22} {:<8} {}\n", p.name, p.version, c.summary());
    }
    out + "\x1b[2mCtrl+K > Plugins for details and removal\x1b[0m"
}

pub fn plugin_info(home: &Path, name: &str) -> String {
    match ext::list_plugins(home).into_iter().find(|p| p.name == name || ext::plugin_slug(&p.name) == ext::plugin_slug(name)) {
        None => red(&format!("no plugin called {name}")),
        Some(p) => {
            let c = ext::contents(&p.dir);
            format!("{} {}\n{}\nfolder: {}\ncontains: {}", p.name, p.version, p.description, p.dir.display(), c.summary())
        }
    }
}

pub fn mcp_cmd(home: &Path, project: &Path, arg: &str) -> String {
    let (sub, rest) = arg.split_once(char::is_whitespace).map(|(a, b)| (a, b.trim())).unwrap_or((arg, ""));
    let file = home.join("mcp.json");
    match sub {
        "add" => {
            let parts: Vec<String> = rest.split_whitespace().map(String::from).collect();
            if parts.len() < 2 {
                return "usage: /mcp add <name> <command> [args…]   e.g. /mcp add files npx -y @modelcontextprotocol/server-filesystem .".into();
            }
            match mcp::add_server(&file, &parts[0], &parts[1], &parts[2..]) {
                Ok(_) => format!("added MCP server {} to {}. Starts with your next message; /mcp tools tests it.", parts[0], file.display()),
                Err(e) => red(&e),
            }
        }
        "remove" | "rm" => match mcp::remove_server(&file, rest) {
            Ok(true) => format!("removed {rest}"),
            Ok(false) => red(&format!("{rest} is not in {} (plugin and project servers are removed with their owner)", file.display())),
            Err(e) => red(&e),
        },
        "tools" => {
            let t = mcp::tools_text(home, Some(project));
            if t.trim().is_empty() { "no MCP servers configured (ask the agent to add one, or Ctrl+K > MCP servers)".into() } else { t.trim_end().to_string() }
        }
        _ => {
            let v = mcp::load_servers(home, Some(project));
            let mut out = if v.is_empty() { "no MCP servers configured.\n".to_string() } else { v.iter().map(|s| format!("  {:<16} [{}]  {} {}\n", s.name, s.source, s.command, s.args.join(" "))).collect() };
            if ext::project_needs_trust(project) && !ext::is_trusted(home, project) {
                out += "\x1b[33mThis project defines MCP servers or hooks; they are off until you trust the project (Ctrl+K > Hooks & memory).\x1b[0m\n";
            }
            out + "\x1b[2mCtrl+K > MCP servers adds, tests and removes servers\x1b[0m"
        }
    }
}

pub fn hooks_cmd(home: &Path, project: &Path, arg: &str) -> String {
    if arg.trim() == "example" {
        let p = project.join("kryptx_hooks.example.json");
        return match std::fs::write(&p, HOOKS_EXAMPLE) {
            Ok(_) => format!("wrote {}", p.display()),
            Err(e) => red(&e.to_string()),
        };
    }
    let mut files = vec![home.join("settings.json")];
    for p in ext::list_plugins(home) {
        if let Some(f) = ext::plugin_hooks_file(&p.dir) {
            files.push(f);
        }
    }
    let proj = ext::project_dir(project).join("settings.json");
    let trusted = ext::is_trusted(home, project);
    let mut out = String::new();
    for f in files.iter().chain(std::iter::once(&proj)) {
        let is_proj = f == &proj;
        if let Ok(t) = std::fs::read_to_string(f) {
            if t.contains("\"hooks\"") || !is_proj && f.file_name().map_or(false, |n| n == "hooks.json") {
                out += &format!("  {}{}\n", f.display(), if is_proj && !trusted { "   (off until the project is trusted)" } else { "" });
            }
        }
    }
    if out.is_empty() {
        out = "no hooks configured.\n".into();
    }
    out + "\x1b[2mCtrl+K > Hooks & memory can write a template (PreToolUse, PostToolUse, UserPromptSubmit, Stop).\x1b[0m"
}

pub fn memory_cmd(home: &Path, project: &Path) -> String {
    let mut out = String::new();
    for (label, p) in [("user", home.join("KRYPTX.md")), ("project", project.join("KRYPTX.md"))] {
        match std::fs::read_to_string(&p) {
            Ok(t) if !t.trim().is_empty() => out += &format!("{label}: {} ({} lines)\n{}\n\n", p.display(), t.lines().count(), crate::util::short(t.lines().take(12).collect::<Vec<_>>().join("\n").as_str(), 1200)),
            _ => out += &format!("{label}: {} (none yet)\n", p.display()),
        }
    }
    out + "\x1b[2mEdit these files in any editor, or ask the agent to write the project one (\"create a KRYPTX.md for this project\").\x1b[0m"
}

pub fn trust_cmd(home: &Path, project: &Path) -> String {
    match ext::trust(home, project) {
        Ok(_) => format!("trusted: {} — its hooks and MCP servers load from your next message.", project.display()),
        Err(e) => red(&e.to_string()),
    }
}
