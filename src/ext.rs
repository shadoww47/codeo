//! Extensions for the terminal chat: plugins, custom slash commands and skill folders.
//! Layout (Claude Code-like):
//!   ~/.kryptx/skills/<name>/SKILL.md      <project>/.kryptx/skills/...      <plugin>/skills/...
//!   ~/.kryptx/commands/<name>.md          <project>/.kryptx/commands/...    <plugin>/commands/...
//!   ~/.kryptx/plugins/<plugin>/           plugin.json, skills/, commands/, hooks.json, tools/*.py, mcp.json
//! std-only so it can be unit tested.

use std::path::{Path, PathBuf};

pub fn plugins_dir(home: &Path) -> PathBuf {
    home.join("plugins")
}

pub fn project_dir(project: &Path) -> PathBuf {
    project.join(".kryptx")
}

/// Reads `"key": "value"` (first occurrence, string values only) from small JSON files such as plugin.json.
pub fn json_str(text: &str, key: &str) -> String {
    let pat = format!("\"{key}\"");
    let Some(i) = text.find(&pat) else { return String::new() };
    let rest = text[i + pat.len()..].trim_start();
    let Some(rest) = rest.strip_prefix(':') else { return String::new() };
    let Some(rest) = rest.trim_start().strip_prefix('"') else { return String::new() };
    let mut out = String::new();
    let mut chars = rest.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => return out,
            '\\' => match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some(o) => out.push(o),
                None => break,
            },
            c => out.push(c),
        }
    }
    out
}

#[derive(Clone, Debug, PartialEq)]
pub struct Plugin {
    pub name: String,
    pub dir: PathBuf,
    pub version: String,
    pub description: String,
}

fn manifest_path(dir: &Path) -> Option<PathBuf> {
    [dir.join("plugin.json"), dir.join(".claude-plugin").join("plugin.json")].into_iter().find(|p| p.is_file())
}

/// `name` from plugin.json, empty when there is none.
pub fn manifest_name(dir: &Path) -> String {
    manifest_path(dir).and_then(|p| std::fs::read_to_string(p).ok()).map(|t| json_str(&t, "name")).unwrap_or_default()
}

pub fn read_plugin(dir: &Path) -> Plugin {
    let text = manifest_path(dir).and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
    let dirname = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let name = json_str(&text, "name");
    Plugin { name: if name.is_empty() { dirname } else { name }, dir: dir.to_path_buf(), version: json_str(&text, "version"), description: json_str(&text, "description") }
}

pub fn list_plugins(home: &Path) -> Vec<Plugin> {
    let mut v: Vec<Plugin> = std::fs::read_dir(plugins_dir(home)).map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.is_dir() && !p.file_name().map_or(true, |n| n.to_string_lossy().starts_with('.'))).map(|p| read_plugin(&p)).collect()).unwrap_or_default();
    v.sort_by(|a, b| a.name.cmp(&b.name));
    v
}

pub fn plugin_hooks_file(dir: &Path) -> Option<PathBuf> {
    [dir.join("hooks.json"), dir.join("hooks").join("hooks.json")].into_iter().find(|p| p.is_file())
}

pub fn plugin_mcp_file(dir: &Path) -> Option<PathBuf> {
    [dir.join("mcp.json"), dir.join(".mcp.json")].into_iter().find(|p| p.is_file())
}

fn count_md(dir: &Path) -> usize {
    std::fs::read_dir(dir).map(|rd| rd.flatten().filter(|e| e.path().extension().map_or(false, |x| x == "md")).count()).unwrap_or(0)
}

/// What a plugin directory offers (also decides whether a download is a plugin at all).
#[derive(Debug, Default, PartialEq)]
pub struct Contents {
    pub skills: usize,
    pub commands: usize,
    pub tools: usize,
    pub hooks: bool,
    pub mcp: bool,
}

impl Contents {
    pub fn is_empty(&self) -> bool {
        self.skills == 0 && self.commands == 0 && self.tools == 0 && !self.hooks && !self.mcp
    }
    pub fn summary(&self) -> String {
        let mut v = Vec::new();
        if self.skills > 0 {
            v.push(format!("{} skill(s)", self.skills));
        }
        if self.commands > 0 {
            v.push(format!("{} command(s)", self.commands));
        }
        if self.tools > 0 {
            v.push(format!("{} Python tool(s)", self.tools));
        }
        if self.hooks {
            v.push("hooks".into());
        }
        if self.mcp {
            v.push("MCP servers".into());
        }
        if v.is_empty() { "nothing".into() } else { v.join(", ") }
    }
}

pub fn contents(dir: &Path) -> Contents {
    let sk = dir.join("skills");
    let skills = std::fs::read_dir(&sk).map(|rd| rd.flatten().filter(|e| { let p = e.path(); (p.is_dir() && p.join("SKILL.md").is_file()) || p.extension().map_or(false, |x| x == "md") }).count()).unwrap_or(0);
    let tools = std::fs::read_dir(dir.join("tools")).map(|rd| rd.flatten().filter(|e| e.path().extension().map_or(false, |x| x == "py")).count()).unwrap_or(0);
    Contents { skills, commands: count_md(&dir.join("commands")), tools, hooks: plugin_hooks_file(dir).is_some(), mcp: plugin_mcp_file(dir).is_some() }
}

/// Skill folders, lowest priority first: user, plugins, project.
pub fn skill_dirs(home: &Path, project: Option<&Path>) -> Vec<PathBuf> {
    let mut v = vec![home.join("skills")];
    v.extend(list_plugins(home).into_iter().map(|p| p.dir.join("skills")));
    if let Some(p) = project {
        v.push(project_dir(p).join("skills"));
    }
    v
}

pub fn command_dirs(home: &Path, project: Option<&Path>) -> Vec<(PathBuf, String)> {
    let mut v = vec![(home.join("commands"), "user".to_string())];
    v.extend(list_plugins(home).into_iter().map(|p| (p.dir.join("commands"), format!("plugin {}", p.name))));
    if let Some(p) = project {
        v.push((project_dir(p).join("commands"), "project".to_string()));
    }
    v
}

/// (front-matter key/values, body)
pub fn front_matter(text: &str) -> (Vec<(String, String)>, String) {
    let t = text.trim_start_matches('\u{feff}');
    let mut kv = Vec::new();
    if let Some(rest) = t.strip_prefix("---") {
        if let Some(end) = rest.find("\n---") {
            for line in rest[..end].lines() {
                if let Some((k, v)) = line.split_once(':') {
                    kv.push((k.trim().to_string(), v.trim().trim_matches(['"', '\'']).to_string()));
                }
            }
            return (kv, rest[end + 4..].trim_start_matches(['\r', '\n']).to_string());
        }
    }
    (kv, t.to_string())
}

#[derive(Clone, Debug, PartialEq)]
pub struct Command {
    pub name: String,
    pub desc: String,
    pub body: String,
    pub source: String,
}

fn cmd_name(stem: &str) -> String {
    let n: String = stem.trim().to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '-' }).collect();
    n.trim_matches('-').to_string()
}

/// Custom slash commands; later folders override earlier ones with the same name.
pub fn load_commands(home: &Path, project: Option<&Path>) -> Vec<Command> {
    let mut out: Vec<Command> = Vec::new();
    for (dir, source) in command_dirs(home, project) {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        let mut files: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().map_or(false, |x| x == "md")).collect();
        files.sort();
        for f in files {
            let Ok(text) = std::fs::read_to_string(&f) else { continue };
            let name = cmd_name(&f.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default());
            let (kv, body) = front_matter(&text);
            if name.is_empty() || body.trim().is_empty() {
                continue;
            }
            let desc = kv.iter().find(|(k, _)| k == "description").map(|(_, v)| v.clone()).unwrap_or_else(|| body.lines().find(|l| !l.trim().is_empty()).unwrap_or("").trim_start_matches('#').trim().chars().take(70).collect());
            out.retain(|c| c.name != name);
            out.push(Command { name, desc, body: body.chars().take(20_000).collect(), source: source.clone() });
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// `$ARGUMENTS` = everything after the command, `$1`..`$9` = words. Without a placeholder the arguments are appended.
pub fn expand(body: &str, args: &str) -> String {
    let words: Vec<&str> = args.split_whitespace().collect();
    let mut out = body.replace("$ARGUMENTS", args);
    let had = body.contains("$ARGUMENTS");
    let mut used = had;
    for i in (1..=9).rev() {
        let ph = format!("${i}");
        if out.contains(&ph) {
            used = true;
            out = out.replace(&ph, words.get(i - 1).copied().unwrap_or(""));
        }
    }
    if !used && !args.trim().is_empty() {
        out.push_str(&format!("\n\nArguments: {args}"));
    }
    out
}

fn canon(p: &Path) -> String {
    p.canonicalize().unwrap_or_else(|_| p.to_path_buf()).display().to_string()
}

/// Project hooks and MCP servers run commands, so a project (maybe a cloned repo) only gets them after `/trust`.
pub fn is_trusted(home: &Path, project: &Path) -> bool {
    let me = canon(project);
    std::fs::read_to_string(home.join("trusted_projects.txt")).map(|t| t.lines().any(|l| l.trim() == me)).unwrap_or(false)
}

pub fn trust(home: &Path, project: &Path) -> std::io::Result<()> {
    use std::io::Write;
    if is_trusted(home, project) {
        return Ok(());
    }
    std::fs::create_dir_all(home)?;
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(home.join("trusted_projects.txt"))?;
    writeln!(f, "{}", canon(project))
}

/// Does the project define hooks or MCP servers (things that need trust)?
pub fn project_needs_trust(project: &Path) -> bool {
    let d = project_dir(project);
    let hooks = std::fs::read_to_string(d.join("settings.json")).map(|t| t.contains("\"hooks\"")).unwrap_or(false);
    hooks || d.join("mcp.json").is_file() || project.join(".mcp.json").is_file()
}

/// "top/" when every zip entry sits inside one top-level folder (GitHub archives do), else "".
pub fn common_top(names: &[String]) -> String {
    let first = match names.iter().find(|n| !n.is_empty()) {
        Some(n) => n.replace('\\', "/"),
        None => return String::new(),
    };
    let Some((top, _)) = first.split_once('/') else { return String::new() };
    let pre = format!("{top}/");
    if !top.is_empty() && names.iter().all(|n| n.replace('\\', "/").starts_with(&pre)) { pre } else { String::new() }
}

/// A zip entry or relative path that stays inside its folder.
pub fn safe_rel(p: &str) -> bool {
    let p = p.replace('\\', "/");
    !p.is_empty() && !p.starts_with('/') && !p.contains(':') && !p.split('/').any(|c| c == "..")
}

/// Plugin folder name from where it came from: "user/repo", a GitHub or zip URL, or a local path.
pub fn plugin_slug(source: &str) -> String {
    let s = source.trim().trim_end_matches('/');
    let last = s.rsplit(['/', '\\']).next().unwrap_or(s);
    let last = last.strip_suffix(".git").or_else(|| last.strip_suffix(".zip")).unwrap_or(last);
    let n = cmd_name(last);
    if n.is_empty() { "plugin".into() } else { n }
}

/// "user/repo" or a github.com URL -> codeload zip URL of the default branch; other http(s) URLs unchanged.
pub fn download_url(source: &str) -> Option<String> {
    let s = source.trim().trim_end_matches('/');
    for pre in ["https://github.com/", "http://github.com/"] {
        if let Some(rest) = s.strip_prefix(pre) {
            let p: Vec<&str> = rest.split('/').collect();
            if p.len() >= 2 && !p[0].is_empty() && !p[1].is_empty() {
                let repo = p[1].trim_end_matches(".git");
                return Some(match (p.get(2), p.get(3)) {
                    (Some(&"tree"), Some(branch)) => format!("https://codeload.github.com/{}/{}/zip/refs/heads/{}", p[0], repo, branch),
                    _ => format!("https://codeload.github.com/{}/{}/zip/HEAD", p[0], repo),
                });
            }
        }
    }
    if s.starts_with("https://") || s.starts_with("http://") {
        return Some(s.to_string());
    }
    let parts: Vec<&str> = s.split('/').collect();
    if parts.len() == 2 && parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))) && !Path::new(s).exists() {
        return Some(format!("https://codeload.github.com/{}/{}/zip/HEAD", parts[0], parts[1].trim_end_matches(".git")));
    }
    None
}

#[cfg(test)]
mod t {
    use super::*;

    fn tmp(n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("kx_ext_{n}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn json_strings() {
        let j = "{\n \"name\" : \"my-plugin\", \"version\":\"1.2\", \"description\": \"does \\\"x\\\"\\nnew\" }";
        assert_eq!(json_str(j, "name"), "my-plugin");
        assert_eq!(json_str(j, "version"), "1.2");
        assert_eq!(json_str(j, "description"), "does \"x\"\nnew");
        assert_eq!(json_str(j, "missing"), "");
        assert_eq!(json_str("{\"name\": 5}", "name"), "");
    }

    #[test]
    fn expands_placeholders() {
        assert_eq!(expand("Review $ARGUMENTS now", "a.lua b.lua"), "Review a.lua b.lua now");
        assert_eq!(expand("Compare $1 with $2", "x y z"), "Compare x with y");
        assert_eq!(expand("Do the thing", "extra words"), "Do the thing\n\nArguments: extra words");
        assert_eq!(expand("Do the thing", ""), "Do the thing");
    }

    #[test]
    fn paths_and_sources() {
        assert!(safe_rel("skills/a/SKILL.md") && !safe_rel("../x") && !safe_rel("/etc/x") && !safe_rel("a/../../b") && !safe_rel("C:/x") && !safe_rel(""));
        assert_eq!(plugin_slug("user/My_Repo.git"), "my_repo");
        assert_eq!(plugin_slug("https://github.com/u/r-2/"), "r-2");
        assert_eq!(plugin_slug("C:\\tmp\\stuff.zip"), "stuff");
        assert_eq!(download_url("u/r").unwrap(), "https://codeload.github.com/u/r/zip/HEAD");
        assert_eq!(download_url("https://github.com/u/r.git").unwrap(), "https://codeload.github.com/u/r/zip/HEAD");
        assert_eq!(download_url("https://github.com/u/r/tree/dev").unwrap(), "https://codeload.github.com/u/r/zip/refs/heads/dev");
        assert_eq!(download_url("https://x.org/p.zip").unwrap(), "https://x.org/p.zip");
        assert_eq!(download_url("./local/dir"), None);
        assert_eq!(download_url("just-a-name"), None);
    }

    #[test]
    fn trust_is_per_project() {
        let home = tmp("trust_home");
        let proj = tmp("trust_proj");
        assert!(!is_trusted(&home, &proj) && !project_needs_trust(&proj));
        std::fs::create_dir_all(project_dir(&proj)).unwrap();
        std::fs::write(project_dir(&proj).join("settings.json"), "{\"hooks\":{}}").unwrap();
        assert!(project_needs_trust(&proj));
        trust(&home, &proj).unwrap();
        trust(&home, &proj).unwrap();
        assert!(is_trusted(&home, &proj));
        assert_eq!(std::fs::read_to_string(home.join("trusted_projects.txt")).unwrap().lines().count(), 1);
        assert!(!is_trusted(&home, &tmp("trust_other")));
    }

    #[test]
    fn strips_the_github_top_folder() {
        let n = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(common_top(&n(&["repo-main/", "repo-main/a.md", "repo-main/skills/x.md"])), "repo-main/");
        assert_eq!(common_top(&n(&["a.md", "skills/x.md"])), "");
        assert_eq!(common_top(&n(&["one/a.md", "two/b.md"])), "");
        assert_eq!(common_top(&n(&[])), "");
    }

    #[test]
    fn front_matter_and_commands_override() {
        let (kv, body) = front_matter("---\ndescription: \"Check it\"\nx: 1\n---\nLook at $ARGUMENTS\n");
        assert_eq!(kv[0], ("description".into(), "Check it".into()));
        assert_eq!(body, "Look at $ARGUMENTS\n");
        let home = tmp("cmd_home");
        let proj = tmp("cmd_proj");
        std::fs::create_dir_all(home.join("commands")).unwrap();
        std::fs::create_dir_all(project_dir(&proj).join("commands")).unwrap();
        std::fs::write(home.join("commands/Review Lua.md"), "---\ndescription: Review\n---\nuser version").unwrap();
        std::fs::write(home.join("commands/other.md"), "# Other thing\nbody").unwrap();
        std::fs::write(project_dir(&proj).join("commands/review-lua.md"), "project version").unwrap();
        std::fs::write(home.join("commands/empty.md"), "---\ndescription: x\n---\n").unwrap();
        let c = load_commands(&home, Some(&proj));
        let names: Vec<&str> = c.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, vec!["other", "review-lua"]);
        assert_eq!(c[1].body, "project version");
        assert_eq!(c[1].source, "project");
        assert_eq!(c[0].desc, "Other thing");
    }

    #[test]
    fn plugin_discovery_and_contents() {
        let home = tmp("plug_home");
        let p = plugins_dir(&home).join("demo");
        std::fs::create_dir_all(p.join("skills/one")).unwrap();
        std::fs::create_dir_all(p.join("commands")).unwrap();
        std::fs::create_dir_all(p.join("tools")).unwrap();
        std::fs::write(p.join("plugin.json"), "{\"name\":\"Demo Plugin\",\"version\":\"0.3\",\"description\":\"d\"}").unwrap();
        std::fs::write(p.join("skills/one/SKILL.md"), "---\nname: one\n---\nsteps").unwrap();
        std::fs::write(p.join("skills/two.md"), "steps").unwrap();
        std::fs::write(p.join("commands/go.md"), "go").unwrap();
        std::fs::write(p.join("tools/t.py"), "NAME='t'").unwrap();
        std::fs::write(p.join("hooks.json"), "{}").unwrap();
        let l = list_plugins(&home);
        assert_eq!((l.len(), l[0].name.as_str(), l[0].version.as_str()), (1, "Demo Plugin", "0.3"));
        let c = contents(&p);
        assert_eq!(c, Contents { skills: 2, commands: 1, tools: 1, hooks: true, mcp: false });
        assert_eq!(c.summary(), "2 skill(s), 1 command(s), 1 Python tool(s), hooks");
        assert!(contents(&home).is_empty());
        let dirs = skill_dirs(&home, Some(Path::new("/proj")));
        assert_eq!(dirs.len(), 3);
        assert!(dirs[1].ends_with("demo/skills") && dirs[2].ends_with(".kryptx/skills"));
        let c2 = load_commands(&home, None);
        assert_eq!(c2.len(), 1);
        assert_eq!(c2[0].source, "plugin Demo Plugin");
    }
}
