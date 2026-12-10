//! Fast project tools: search, find, project_map, read ranges, exact edits, line diffs.
use super::regex::Regex;
use std::fs;
use std::path::{Path, PathBuf};

pub const SKIP_DIRS: [&str; 10] = [".git", "node_modules", "pkgs", "__pycache__", "target", "build", ".gradle", "venv", ".venv", "dist"];

pub fn glob_match(pat: &[char], text: &[char]) -> bool {
    match pat.first() {
        None => text.is_empty(),
        Some('*') => {
            if pat.get(1) == Some(&'*') {
                let rest = if pat.get(2) == Some(&'/') { &pat[3..] } else { &pat[2..] };
                (0..=text.len()).any(|i| glob_match(rest, &text[i..]))
            } else {
                let rest = &pat[1..];
                (0..=text.len()).any(|i| glob_match(rest, &text[i..]) && !text[..i].contains(&'/'))
            }
        }
        Some('?') => !text.is_empty() && text[0] != '/' && glob_match(&pat[1..], &text[1..]),
        Some(c) => !text.is_empty() && text[0] == *c && glob_match(&pat[1..], &text[1..]),
    }
}

pub fn glob(pattern: &str, rel: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let target = if pattern.contains('/') { rel } else { rel.rsplit('/').next().unwrap_or(rel) };
    let t: Vec<char> = target.chars().collect();
    glob_match(&p, &t)
}

/// Every file under `root` (relative paths with '/'), skipping build and vendor folders, sorted.
pub fn walk(root: &Path, max: usize) -> Vec<String> {
    let mut out = vec![];
    let mut stack: Vec<PathBuf> = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_dir() {
                if !SKIP_DIRS.contains(&name.as_str()) { stack.push(e.path()); }
            } else if ft.is_file() {
                if let Ok(r) = e.path().strip_prefix(root) {
                    out.push(r.to_string_lossy().replace('\\', "/"));
                    if out.len() >= max * 4 { out.sort(); out.truncate(max); return out; }
                }
            }
        }
    }
    out.sort();
    out.truncate(max);
    out
}

fn read_text(p: &Path, cap: u64) -> Option<String> {
    let md = fs::metadata(p).ok()?;
    if md.len() > cap { return None; }
    let b = fs::read(p).ok()?;
    if b.iter().take(1024).any(|c| *c == 0) { return None; }
    Some(String::from_utf8_lossy(&b).to_string())
}

pub fn search(root: &Path, pattern: &str, file_glob: &str, icase: bool, max: usize) -> Result<String, String> {
    let re = Regex::new(pattern, icase).map_err(|e| format!("bad pattern: {e}"))?;
    let mut hits = vec![];
    let mut files = 0;
    'outer: for rel in walk(root, 20000) {
        if !file_glob.is_empty() && !glob(file_glob, &rel) { continue; }
        let Some(text) = read_text(&root.join(&rel), 1_000_000) else { continue };
        files += 1;
        for (i, line) in text.lines().enumerate() {
            if re.is_match(line) {
                let l: String = line.trim().chars().take(200).collect();
                hits.push(format!("{}:{}: {}", rel, i + 1, l));
                if hits.len() >= max { hits.push(format!("... (stopped at {max} matches; narrow the pattern or add a file glob)")); break 'outer; }
            }
        }
    }
    if hits.is_empty() { return Ok(format!("no matches in {files} files")); }
    Ok(hits.join("\n"))
}

pub fn find(root: &Path, pattern: &str) -> String {
    let hits: Vec<String> = walk(root, 20000).into_iter().filter(|r| glob(pattern, r)).take(500).collect();
    if hits.is_empty() { "no files match".to_string() } else { hits.join("\n") }
}

fn lang(ext: &str) -> &'static str {
    match ext {
        "py" => "Python", "rs" => "Rust", "kt" | "kts" => "Kotlin", "java" => "Java", "js" | "mjs" | "cjs" => "JavaScript",
        "ts" | "tsx" => "TypeScript", "jsx" => "JavaScript", "html" | "htm" => "HTML", "css" => "CSS", "go" => "Go", "c" | "h" => "C",
        "cpp" | "cc" | "hpp" => "C++", "sh" => "Shell", "md" => "Markdown", "json" => "JSON", "toml" | "yml" | "yaml" => "Config",
        "lua" => "Lua", "rb" => "Ruby", "php" => "PHP", "swift" => "Swift", "xml" => "XML",
        _ => "",
    }
}

pub fn project_map(root: &Path) -> String {
    let files = walk(root, 5000);
    if files.is_empty() { return "(the project folder is empty)".into(); }
    let mut langs: Vec<(String, usize)> = vec![];
    for f in &files {
        let ext = f.rsplit('.').next().unwrap_or("").to_lowercase();
        let l = lang(&ext);
        if l.is_empty() || !f.contains('.') { continue; }
        match langs.iter_mut().find(|(n, _)| n == l) { Some(x) => x.1 += 1, None => langs.push((l.to_string(), 1)) }
    }
    langs.sort_by(|a, b| b.1.cmp(&a.1));
    let key = ["README.md", "Cargo.toml", "package.json", "pyproject.toml", "requirements.txt", "build.gradle.kts", "Makefile", "CODEO.md", "index.html", "main.py", "main.rs", "main.go"];
    let found: Vec<&&str> = key.iter().filter(|k| files.iter().any(|f| f == **k)).collect();
    let mut dirs: Vec<(String, usize)> = vec![];
    let mut top_files = vec![];
    for f in &files {
        match f.split_once('/') {
            Some((d, _)) => match dirs.iter_mut().find(|(n, _)| n == d) { Some(x) => x.1 += 1, None => dirs.push((d.to_string(), 1)) },
            None => top_files.push(f.clone()),
        }
    }
    let mut s = format!("{} files. Languages: {}\n", files.len(), langs.iter().take(6).map(|(n, c)| format!("{n} ({c})")).collect::<Vec<_>>().join(", "));
    if !found.is_empty() { s += &format!("Key files: {}\n", found.iter().map(|x| **x).collect::<Vec<_>>().join(", ")); }
    s += "Folders:\n";
    for (d, c) in dirs.iter().take(25) { s += &format!("  {d}/  ({c} files)\n"); }
    if !top_files.is_empty() { s += &format!("Top-level files: {}\n", top_files.iter().take(25).cloned().collect::<Vec<_>>().join(", ")); }
    s.trim_end().to_string()
}

pub fn read_range(path: &Path, name: &str, start: i64, end: i64) -> Result<String, String> {
    let raw = fs::read(path).map_err(|e| format!("error: {e}"))?;
    let raw = &raw[..raw.len().min(2_000_000)];
    let text = String::from_utf8_lossy(raw).to_string();
    let _ = name;
    if start > 0 || end > 0 {
        let lines: Vec<&str> = text.lines().collect();
        let lo = start.max(1) as usize;
        let hi = (if end > 0 { end as usize } else { lo + 199 }).min(lines.len());
        let mut body = String::new();
        for i in lo..=hi { if i <= lines.len() { body += &format!("{}: {}\n", i, lines[i - 1]); } }
        let body = body.trim_end_matches('\n');
        let body: String = body.chars().take(12000).collect();
        let body = if body.is_empty() { "(no such lines)".to_string() } else { body };
        return Ok(format!("{body}\n(lines {lo}-{hi} of {})", lines.len()));
    }
    let n = text.chars().count();
    if n > 12000 {
        let head: String = text.chars().take(12000).collect();
        return Ok(format!("{head}\n... ({} more chars; read a range with start and end line numbers)", n - 12000));
    }
    Ok(text)
}

/// Exact, unique text replacement. Returns the new text and the number of replacements.
pub fn edit_text(text: &str, old: &str, new: &str, all: bool, name: &str) -> Result<(String, usize), String> {
    if old.is_empty() { return Err("error: edit_file needs a non-empty old text (copy it exactly from the file)".into()); }
    let n = text.matches(old).count();
    if n == 0 { return Err(format!("error: old text not found in {name}. Read the file again and copy the text exactly, including spaces and indentation.")); }
    if n > 1 && !all { return Err(format!("error: old text appears {n} times in {name}. Add more surrounding lines to make it unique, or set \"all\":true.")); }
    Ok((if all { text.replace(old, new) } else { text.replacen(old, new, 1) }, if all { n } else { 1 }))
}

/// Unified diff (line based, LCS). Large inputs fall back to "everything replaced".
pub fn diff(old: &str, new: &str, name: &str, ctx: usize) -> String {
    let a: Vec<&str> = old.lines().collect();
    let b: Vec<&str> = new.lines().collect();
    if a == b { return String::new(); }
    // trim common head and tail so the table stays small
    let mut h = 0;
    while h < a.len() && h < b.len() && a[h] == b[h] { h += 1; }
    let mut t = 0;
    while t < a.len() - h && t < b.len() - h && a[a.len() - 1 - t] == b[b.len() - 1 - t] { t += 1; }
    let am = &a[h..a.len() - t];
    let bm = &b[h..b.len() - t];
    // ops: (' ', line) | ('-', line) | ('+', line)
    let mut ops: Vec<(char, &str)> = vec![];
    if am.len().saturating_mul(bm.len()) > 4_000_000 {
        ops.extend(am.iter().map(|l| ('-', *l)));
        ops.extend(bm.iter().map(|l| ('+', *l)));
    } else {
        let (n, m) = (am.len(), bm.len());
        let mut dp = vec![0u32; (n + 1) * (m + 1)];
        for i in (0..n).rev() { for j in (0..m).rev() {
            dp[i * (m + 1) + j] = if am[i] == bm[j] { dp[(i + 1) * (m + 1) + j + 1] + 1 } else { dp[(i + 1) * (m + 1) + j].max(dp[i * (m + 1) + j + 1]) };
        } }
        let (mut i, mut j) = (0, 0);
        while i < n && j < m {
            if am[i] == bm[j] { ops.push((' ', am[i])); i += 1; j += 1; }
            else if dp[(i + 1) * (m + 1) + j] >= dp[i * (m + 1) + j + 1] { ops.push(('-', am[i])); i += 1; }
            else { ops.push(('+', bm[j])); j += 1; }
        }
        while i < n { ops.push(('-', am[i])); i += 1; }
        while j < m { ops.push(('+', bm[j])); j += 1; }
    }
    let mut full: Vec<(char, &str)> = a[..h].iter().map(|l| (' ', *l)).collect();
    full.extend(ops);
    full.extend(a[a.len() - t..].iter().map(|l| (' ', *l)));
    // hunks with context
    let changed: Vec<usize> = full.iter().enumerate().filter(|(_, (c, _))| *c != ' ').map(|(i, _)| i).collect();
    let mut out = format!("--- a/{name}\n+++ b/{name}\n");
    let mut idx = 0;
    while idx < changed.len() {
        let lo = changed[idx].saturating_sub(ctx);
        let mut hi = (changed[idx] + ctx).min(full.len() - 1);
        let mut k = idx;
        while k + 1 < changed.len() && changed[k + 1] <= hi + ctx + 1 { k += 1; hi = (changed[k] + ctx).min(full.len() - 1); }
        let (mut ol, mut nl) = (0, 0);
        for (c, _) in &full[..lo] { if *c != '+' { ol += 1; } if *c != '-' { nl += 1; } }
        let oc = full[lo..=hi].iter().filter(|(c, _)| *c != '+').count();
        let nc = full[lo..=hi].iter().filter(|(c, _)| *c != '-').count();
        out += &format!("@@ -{},{} +{},{} @@\n", ol + 1, oc, nl + 1, nc);
        for (c, l) in &full[lo..=hi] { out.push(*c); out += l; out.push('\n'); }
        idx = k + 1;
    }
    out
}
