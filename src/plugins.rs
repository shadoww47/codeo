//! Installing plugins: from a GitHub repo ("user/repo" or URL), a .zip URL, a local .zip or a local folder.
//! Two steps so the chat can show what a plugin contains and ask first: `stage` then `commit`.

use crate::ext::{self, Contents, Plugin};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

const MAX_TOTAL: u64 = 60 * 1024 * 1024;
const MAX_FILES: usize = 4000;

pub struct Staged {
    pub slug: String,
    pub dir: PathBuf,
    pub plugin: Plugin,
    pub contents: Contents,
    pub replaces: bool,
}

fn staging_root(home: &Path) -> PathBuf {
    ext::plugins_dir(home).join(".staging")
}

fn extract(zip_path: &Path, dest: &Path) -> Result<(), String> {
    let f = fs::File::open(zip_path).map_err(|e| format!("{}: {e}", zip_path.display()))?;
    let mut z = zip::ZipArchive::new(f).map_err(|e| format!("not a zip file: {e}"))?;
    if z.len() > MAX_FILES {
        return Err(format!("too many files in the archive ({})", z.len()));
    }
    let mut names = Vec::new();
    for i in 0..z.len() {
        names.push(z.by_index(i).map_err(|e| e.to_string())?.name().to_string());
    }
    let strip = ext::common_top(&names);
    let mut total = 0u64;
    for i in 0..z.len() {
        let mut f = z.by_index(i).map_err(|e| e.to_string())?;
        if f.is_dir() {
            continue;
        }
        let name = f.name().replace('\\', "/");
        let rel = name.strip_prefix(&strip).unwrap_or(&name).to_string();
        if rel.is_empty() || !ext::safe_rel(&rel) || rel.starts_with(".git/") || rel.contains("/.git/") {
            continue;
        }
        total += f.size();
        if total > MAX_TOTAL {
            return Err("the archive is larger than 60 MB".into());
        }
        let out = dest.join(&rel);
        if let Some(parent) = out.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut o = fs::File::create(&out).map_err(|e| format!("{}: {e}", out.display()))?;
        std::io::copy(&mut (&mut f).take(MAX_TOTAL), &mut o).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn copy_dir(src: &Path, dest: &Path, count: &mut usize, bytes: &mut u64) -> Result<(), String> {
    fs::create_dir_all(dest).map_err(|e| e.to_string())?;
    for e in fs::read_dir(src).map_err(|e| format!("{}: {e}", src.display()))?.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name == ".git" || name == "node_modules" || name == ".staging" {
            continue;
        }
        let (p, d) = (e.path(), dest.join(&name));
        let md = e.metadata().map_err(|e| e.to_string())?;
        if md.is_dir() {
            copy_dir(&p, &d, count, bytes)?;
        } else if md.is_file() {
            *count += 1;
            *bytes += md.len();
            if *count > MAX_FILES || *bytes > MAX_TOTAL {
                return Err("that folder is too large to be a plugin".into());
            }
            fs::copy(&p, &d).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// Fetches/unpacks `source` into a staging folder and checks that it is a plugin.
pub fn stage(home: &Path, source: &str) -> Result<Staged, String> {
    let source = source.trim().trim_matches('"');
    if source.is_empty() {
        return Err("usage: /plugin install <user/repo | github url | .zip url | folder | .zip file>".into());
    }
    let root = staging_root(home);
    let dest = root.join(format!("{}-{}", ext::plugin_slug(source), std::process::id()));
    let _ = fs::remove_dir_all(&dest);
    fs::create_dir_all(&dest).map_err(|e| format!("{}: {e}", dest.display()))?;
    let res = (|| -> Result<(), String> {
        let local = Path::new(source);
        if local.is_dir() {
            copy_dir(local, &dest, &mut 0, &mut 0)
        } else if local.is_file() && source.to_lowercase().ends_with(".zip") {
            extract(local, &dest)
        } else if let Some(url) = ext::download_url(source) {
            let zip = root.join(format!("dl-{}.zip", std::process::id()));
            let r = crate::net::download_to(&url, &zip, &|_, _| {}, &std::sync::atomic::AtomicBool::new(false));
            let r = r.and_then(|_| {
                if fs::metadata(&zip).map(|m| m.len()).unwrap_or(0) > MAX_TOTAL {
                    Err("the download is larger than 60 MB".to_string())
                } else {
                    extract(&zip, &dest)
                }
            });
            let _ = fs::remove_file(&zip);
            r
        } else {
            Err(format!("cannot find {source}: use user/repo, a GitHub or .zip URL, a folder or a .zip file"))
        }
    })();
    if let Err(e) = res {
        let _ = fs::remove_dir_all(&dest);
        return Err(e);
    }
    let contents = ext::contents(&dest);
    if contents.is_empty() {
        let _ = fs::remove_dir_all(&dest);
        return Err("this is not a Kryptx plugin: it has no skills/, commands/, tools/*.py, hooks.json or mcp.json".into());
    }
    let manifest = ext::manifest_name(&dest);
    let slug = ext::plugin_slug(if manifest.is_empty() { source } else { &manifest });
    let mut plugin = ext::read_plugin(&dest);
    plugin.name = if manifest.is_empty() { slug.clone() } else { manifest };
    let replaces = ext::plugins_dir(home).join(&slug).is_dir();
    Ok(Staged { slug, dir: dest, plugin, contents, replaces })
}

pub fn commit(home: &Path, st: &Staged) -> Result<PathBuf, String> {
    let target = ext::plugins_dir(home).join(&st.slug);
    let _ = fs::remove_dir_all(&target);
    fs::rename(&st.dir, &target).map_err(|e| format!("cannot install into {}: {e}", target.display()))?;
    let _ = fs::remove_dir(staging_root(home));
    Ok(target)
}

pub fn discard(home: &Path, st: &Staged) {
    let _ = fs::remove_dir_all(&st.dir);
    let _ = fs::remove_dir(staging_root(home));
}

pub fn remove(home: &Path, name: &str) -> Result<(), String> {
    let wanted = ext::plugin_slug(name);
    let hit = ext::list_plugins(home).into_iter().find(|p| p.name == name || ext::plugin_slug(&p.name) == wanted || p.dir.file_name().map_or(false, |d| d.to_string_lossy() == wanted));
    match hit {
        Some(p) => fs::remove_dir_all(&p.dir).map_err(|e| e.to_string()),
        None => Err(format!("no plugin called {name}")),
    }
}
