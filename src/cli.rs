//! Command line interface. `run()` returns text so the GUI chat, the AI agent
//! (through the embedded interpreter) and a desktop terminal share one code path.

use crate::{ai_bridge, apk, binfo, config, lua_crypto, lua_inspector, lua_run, native, tools, util};
use clap::{Parser, Subcommand};
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Parser)]
#[command(name = "kryptx", version = "1.9.24", about = "Kryptx - AI terminal for Lua deobfuscation and reverse engineering")]
pub struct Cli {
    /// write output files here instead of the default output folder
    #[arg(long, global = true)]
    pub out: Option<PathBuf>,
    #[command(subcommand)]
    pub cmd: Cmd,
}

#[derive(Subcommand)]
pub enum Cmd {
    /// Auto-detect the file type (Lua / APK / DEX / ELF / other) and report
    Inspect { file: PathBuf },
    /// Peel loadstring layers + decrypt + deobfuscate Lua, writes <name>.deobf.lua
    Deobf { file: PathBuf },
    /// Decrypt a Lua file (--auto, or --method xor|rc4|xor-b64|rc4-b64 --key K)
    Decrypt {
        file: PathBuf,
        #[arg(long)]
        auto: bool,
        #[arg(long)]
        method: Option<String>,
        #[arg(long)]
        key: Option<String>,
    },
    /// Encrypt Lua into a self-decrypting loader (xor | rc4)
    Encrypt {
        file: PathBuf,
        #[arg(long, default_value = "xor")]
        method: String,
        #[arg(long)]
        key: String,
    },
    /// Printable strings
    Strings {
        file: PathBuf,
        #[arg(long, default_value_t = 6)]
        min: usize,
    },
    /// Hex dump
    Hex {
        file: PathBuf,
        #[arg(long, default_value_t = 0)]
        offset: usize,
        #[arg(long, default_value_t = 256)]
        len: usize,
    },
    /// Run a Lua file in a hooked, sandboxed Lua 5.4: captures loadstring layers and logs API calls
    Run {
        file: PathBuf,
        #[arg(long, default_value_t = 10)]
        secs: u64,
    },
    /// Search text (or --hex bytes) across files, folders and inside APK/ZIP archives
    Search {
        query: String,
        paths: Vec<PathBuf>,
        #[arg(long)]
        hex: bool,
        #[arg(long, default_value_t = 200)]
        max: usize,
    },
    /// Write a Markdown report (<name>.report.md) for a file
    Report {
        file: PathBuf,
        /// also run the hooked Lua runner and include its trace
        #[arg(long)]
        run: bool,
    },
    /// Zip the output folder (--sandbox adds the AI sandbox) or copy it to Download (--copy)
    Bundle {
        #[arg(long)]
        sandbox: bool,
        #[arg(long)]
        copy: bool,
    },
    /// Pretty-print Lua (one statement per line, indented) -> <name>.pretty.lua
    Beautify { file: PathBuf },
    /// Clean deobfuscated Lua: fold constants, drop dead `if false` blocks, rename junk locals -> <name>.clean.lua
    Clean { file: PathBuf },
    /// Convert a Markdown report to a styled HTML page (open it in a browser and Print > Save as PDF) -> <name>.html
    Html { file: PathBuf },
    /// Strip comments and whitespace from Lua -> <name>.min.lua
    Minify { file: PathBuf },
    /// Hex editor: overwrite bytes at an offset (hex digits) -> <name>.patched
    Patch {
        file: PathBuf,
        #[arg(long)]
        offset: usize,
        #[arg(long)]
        bytes: String,
    },
    /// List classes of a DEX file (or all classes.dex inside an APK), optional --filter text
    Dex {
        file: PathBuf,
        #[arg(long)]
        filter: Option<String>,
        #[arg(long, default_value_t = 300)]
        max: usize,
        /// show fields and methods (with signatures) of classes whose name contains this text
        #[arg(long)]
        class: Option<String>,
    },
    /// Native ELF report (.so): hardening, JNI exports, imports
    Elf { file: PathBuf },
    /// URLs, IPs, API keys, tokens and encoded blobs in any file (also inside APK/ZIP)
    Secrets { file: PathBuf },
    /// Decoded AndroidManifest.xml of an APK: permissions, components, flags
    Manifest { file: PathBuf },
    /// Hidden Lua strings (escapes, base64/hex, string.char, byte tables, XOR) -> <name>.strings.txt
    Lstrings { file: PathBuf },
    /// Full pipeline report: inspect + deobf + hidden strings + secrets -> <name>.full.md
    Full { file: PathBuf },
    /// APK report: manifest, permissions, DEX findings, native libs, embedded Lua
    Apk { file: PathBuf },
    /// Claude Code-style chat in this terminal (the current folder is the project)
    Chat {
        /// project folder (default: the current folder)
        #[arg(short, long)]
        dir: Option<PathBuf>,
        /// continue the most recent saved chat
        #[arg(long)]
        resume: bool,
        /// attach a file to the first message
        file: Option<PathBuf>,
    },
    /// MCP servers: `mcp list`, `mcp tools`, `mcp call <server> <tool> [json]`
    Mcp {
        action: String,
        a: Vec<String>,
        /// extension home (default: the Kryptx data folder)
        #[arg(long)]
        home: Option<PathBuf>,
        /// project folder (its servers load only when trusted)
        #[arg(long)]
        project: Option<PathBuf>,
    },
    /// Extension setup used by the AI agent: skill-install|skill-remove|plugin-install|plugin-remove|mcp-add|mcp-remove|memory-add
    Ext {
        /// options go before the action: `kryptx ext --home H --project P mcp-add name npx -y pkg`
        #[arg(long)]
        home: Option<PathBuf>,
        #[arg(long)]
        project: Option<PathBuf>,
        action: String,
        #[arg(allow_hyphen_values = true, trailing_var_arg = true)]
        a: Vec<String>,
    },
    /// Ask the AI agent one question and print the answer (no interactive terminal needed)
    Ai {
        prompt: Vec<String>,
        #[arg(short, long)]
        file: Option<PathBuf>,
    },
}

/// Static unwrap first; if the result still loads code at runtime, run the hooked Lua runner and
/// continue from the deepest captured layer.
fn auto_deobf(file: &Path, data: &[u8]) -> Result<String, String> {
    let (mut rep, mut out) = tools::lua_lab_report(data);
    let text = String::from_utf8_lossy(&out).into_owned();
    if text.contains("loadstring") || text.contains("load(") || text.contains("getfenv") {
        let r = lua_run::run(data, 6);
        let layers: Vec<&(String, Vec<u8>)> = r.dumps.iter().filter(|d| d.0.chars().all(|c| c.is_ascii_digit())).collect();
        if r.error.is_some() && r.dumps.is_empty() {
            rep += "\n(the script still loads code at runtime; this build has no Lua runner)\n";
        } else {
            rep += &format!("\n── Auto-run (hooked Lua) ──\n{}\n", lua_run::report(&r, 6).trim_end());
            if !r.log.is_empty() {
                let p = write_out(file, ".trace.txt", r.log.join("\n").as_bytes())?;
                rep += &format!("wrote {}\n", p.display());
            }
            if let Some((_, deepest)) = layers.last() {
                let (rep2, out2) = tools::lua_lab_report(deepest);
                rep += &format!("\n── Deepest layer ({} bytes) ──\n{}\n", deepest.len(), rep2.lines().take(25).collect::<Vec<_>>().join("\n"));
                out = out2;
            }
        }
    }
    let p = write_out(file, ".deobf.lua", &out)?;
    Ok(format!("{rep}\nwrote {}", p.display()))
}

fn out_file(file: &Path, suffix: &str) -> PathBuf {
    let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "out".into());
    config::export_dir().join(format!("{name}{suffix}"))
}

fn write_out(file: &Path, suffix: &str, data: &[u8]) -> Result<PathBuf, String> {
    let p = out_file(file, suffix);
    std::fs::write(&p, data).map_err(|e| format!("{}: {e}", p.display()))?;
    Ok(p)
}

pub fn run(cli: Cli) -> Result<String, String> {
    config::set_out_override(cli.out.clone());
    match cli.cmd {
        Cmd::Inspect { file } => {
            let data = util::read_file(&file)?;
            let kind = binfo::sniff(&data);
            let mut s = format!("{}  ({}, {} bytes)\n{}\n", file.display(), binfo::describe(kind), data.len(), tools::hashes(&data));
            s += &match kind {
                "zip" => apk::report(&file)?,
                "elf" => native::elf_report(&data)?,
                "dex" => apk::dex_report(&data),
                "lua-bytecode" | "luajit-bytecode" | "text" => {
                    let (rep, out) = tools::lua_lab_report(&data);
                    let p = write_out(&file, ".deobf.lua", &out)?;
                    format!("{rep}\nwrote {}", p.display())
                }
                _ => binfo::overview(&data),
            };
            Ok(s)
        }
        Cmd::Deobf { file } => auto_deobf(&file, &util::read_file(&file)?),
        Cmd::Beautify { file } => {
            let out = crate::lua_fmt::beautify(&String::from_utf8_lossy(&util::read_file(&file)?));
            let p = write_out(&file, ".pretty.lua", out.as_bytes())?;
            Ok(format!("formatted {} lines\nwrote {}", out.lines().count(), p.display()))
        }
        Cmd::Clean { file } => {
            let src = String::from_utf8_lossy(&util::read_file(&file)?).into_owned();
            let (out, st) = crate::lua_clean::clean(&src);
            let p = write_out(&file, ".clean.lua", out.as_bytes())?;
            Ok(format!("folded {} constants, removed {} dead blocks, renamed {} locals\nwrote {}", st.folded, st.dead_blocks, st.renamed, p.display()))
        }
        Cmd::Html { file } => {
            let md = String::from_utf8_lossy(&util::read_file(&file)?).into_owned();
            let title = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let html = crate::mdhtml::to_html(&title, &md);
            let p = write_out(&file, ".html", html.as_bytes())?;
            Ok(format!("wrote {}\nOpen it in a browser and use Print > Save as PDF for a PDF.", p.display()))
        }
        Cmd::Minify { file } => {
            let data = util::read_file(&file)?;
            let out = crate::lua_fmt::minify(&String::from_utf8_lossy(&data));
            let p = write_out(&file, ".min.lua", out.as_bytes())?;
            Ok(format!("{} -> {} bytes\nwrote {}", data.len(), out.len(), p.display()))
        }
        Cmd::Patch { file, offset, bytes } => {
            let mut data = util::read_file(&file)?;
            let patch = crate::hexedit::parse_hex(&bytes)?;
            crate::hexedit::patch(&mut data, offset, &patch)?;
            let p = write_out(&file, ".patched", &data)?;
            Ok(format!("patched {} byte(s) at 0x{offset:X}\n{}\nwrote {}", patch.len(), binfo::hexdump(&data, offset.saturating_sub(offset % 16), 48), p.display()))
        }
        Cmd::Secrets { file } => {
            let data = util::read_file(&file)?;
            let hits = scan_any(&data);
            let out = crate::secrets::render(&hits, 25);
            let p = write_out(&file, ".secrets.txt", out.as_bytes())?;
            Ok(format!("{out}\nwrote {}", p.display()))
        }
        Cmd::Manifest { file } => {
            let data = util::read_file(&file)?;
            let xml = if data.starts_with(b"PK") { zip_entry(&data, "AndroidManifest.xml").ok_or("no AndroidManifest.xml inside the archive")? } else { data };
            let els = crate::manifest::parse(&xml).ok_or("not a binary AndroidManifest.xml")?;
            let out = crate::manifest::summary(&els);
            let p = write_out(&file, ".manifest.txt", out.as_bytes())?;
            Ok(format!("{out}\nwrote {}", p.display()))
        }
        Cmd::Lstrings { file } => {
            let text = String::from_utf8_lossy(&util::read_file(&file)?).into_owned();
            let rep = crate::lua_strings::report(&text);
            let p = write_out(&file, ".strings.txt", rep.as_bytes())?;
            let note = if rep.starts_with("No encoded") { String::new() } else { format!("\nannotated copy: {}", write_out(&file, ".annotated.lua", crate::lua_strings::annotate(&text).as_bytes())?.display()) };
            Ok(format!("{rep}\nwrote {}{note}", p.display()))
        }
        Cmd::Full { file } => full_report(&file),
        Cmd::Dex { file, filter, max, class } => crate::dex::report(&file, filter.as_deref(), max, class.as_deref()),
        Cmd::Decrypt { file, auto, method, key } => {
            let data = util::read_file(&file)?;
            let (msg, plain) = match (method, key) {
                (Some(m), Some(k)) if !auto => (format!("decrypted with {m}"), lua_crypto::decrypt_with_key(&data, &m, &k)?),
                _ => {
                    let (trail, p) = lua_crypto::auto_decrypt(&data);
                    (trail.join("\n"), p)
                }
            };
            let p = write_out(&file, ".dec.lua", &plain)?;
            Ok(format!("{msg}\nresult: {}\nwrote {} ({} bytes)", lua_inspector::inspect(&plain).kind, p.display(), plain.len()))
        }
        Cmd::Encrypt { file, method, key } => {
            let s = lua_crypto::encrypt_lua(&util::read_file(&file)?, &method, &key)?;
            let p = write_out(&file, ".enc.lua", s.as_bytes())?;
            Ok(format!("encrypted ({method}, key length {})\nwrote {}", key.len(), p.display()))
        }
        Cmd::Run { file, secs } => {
            let data = util::read_file(&file)?;
            let r = lua_run::run(&data, secs);
            let mut s = lua_run::report(&r, secs);
            if !r.log.is_empty() {
                let p = write_out(&file, ".trace.txt", r.log.join("\n").as_bytes())?;
                s += &format!("wrote {} ({} lines)\n", p.display(), r.log.len());
            }
            for (i, (label, bytes)) in r.dumps.iter().enumerate() {
                let safe: String = label.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').take(24).collect();
                let p = write_out(&file, &format!(".layer{}_{}.lua", i + 1, safe), bytes)?;
                s += &format!("wrote {} ({} bytes)\n", p.display(), bytes.len());
            }
            Ok(s.trim_end().to_string())
        }
        Cmd::Search { query, paths, hex, max } => {
            let roots = if paths.is_empty() { vec![config::sandbox_dir()] } else { paths };
            Ok(crate::search::render(&crate::search::run(&roots, &query, hex, max), &query))
        }
        Cmd::Report { file, run } => {
            let md = crate::report::build(&file, run)?;
            let p = write_out(&file, ".report.md", md.as_bytes())?;
            Ok(format!("report: {} lines\nwrote {} ({} bytes)", md.lines().count(), p.display(), md.len()))
        }
        Cmd::Bundle { sandbox, copy } => crate::bundle::run(sandbox, copy),
        Cmd::Strings { file, min } => Ok(binfo::strings_report(&util::read_file(&file)?, min, 300)),
        Cmd::Hex { file, offset, len } => Ok(binfo::hexdump(&util::read_file(&file)?, offset, len)),
        Cmd::Elf { file } => native::elf_report(&util::read_file(&file)?),
        Cmd::Apk { file } => apk::report(&file),
        Cmd::Chat { dir, resume, file } => {
            crate::chat_tui::run(dir, resume, file)?;
            Ok(String::new())
        }
        Cmd::Mcp { action, a, home, project } => {
            let home = home.unwrap_or_else(config::data_dir);
            let proj = project.as_deref();
            match action.as_str() {
                "list" => {
                    let v = crate::mcp::load_servers(&home, proj);
                    if v.is_empty() {
                        return Ok("no MCP servers configured".into());
                    }
                    Ok(v.iter().map(|s| format!("{}  [{}]  {} {}", s.name, s.source, s.command, s.args.join(" "))).collect::<Vec<_>>().join("\n"))
                }
                "tools" => Ok(crate::mcp::tools_text(&home, proj)),
                "call" => {
                    if a.len() < 2 {
                        return Err("usage: mcp call <server> <tool> [json-args]".into());
                    }
                    crate::mcp::call(&home, proj, &a[0], &a[1], a.get(2).map(|s| s.as_str()).unwrap_or(""))
                }
                _ => Err("usage: mcp list | tools | call <server> <tool> [json]".into()),
            }
        }
        Cmd::Ext { action, a, home, project } => {
            let home = home.unwrap_or_else(config::data_dir);
            let first = a.first().cloned().unwrap_or_default();
            match action.as_str() {
                "skill-install" => crate::chat_ext::install_skill(&home.join("skills"), &first),
                "skill-remove" => Ok(if crate::skills::delete_user(&home.join("skills"), &first) { format!("removed skill {first}") } else { format!("no user skill called {first}") }),
                "plugin-install" => {
                    let st = crate::plugins::stage(&home, &first)?;
                    let msg = format!("installed plugin {} ({})", st.plugin.name, st.contents.summary());
                    crate::plugins::commit(&home, &st)?;
                    Ok(msg)
                }
                "plugin-remove" => crate::plugins::remove(&home, &first).map(|_| format!("removed plugin {first}")),
                "mcp-add" => {
                    if a.len() < 2 {
                        return Err("usage: ext mcp-add <name> <command> [args...]".into());
                    }
                    crate::mcp::add_server(&home.join("mcp.json"), &a[0], &a[1], &a[2..]).map(|_| format!("added MCP server {}", a[0]))
                }
                "mcp-remove" => crate::mcp::remove_server(&home.join("mcp.json"), &first).map(|hit| if hit { format!("removed MCP server {first}") } else { format!("no MCP server {first} in the user config") }),
                "memory-add" => {
                    use std::io::Write;
                    if first.trim().is_empty() {
                        return Err("usage: ext memory-add <text>".into());
                    }
                    let f = project.unwrap_or_else(|| home.clone()).join("KRYPTX.md");
                    let mut o = std::fs::OpenOptions::new().create(true).append(true).open(&f).map_err(|e| format!("{}: {e}", f.display()))?;
                    writeln!(o, "- {}", first.trim()).map_err(|e| e.to_string())?;
                    Ok(format!("added to {}", f.display()))
                }
                _ => Err("usage: ext skill-install|skill-remove|plugin-install|plugin-remove|mcp-add|mcp-remove|memory-add <args>".into()),
            }
        }
        Cmd::Ai { prompt, file } => {
            let files: Vec<PathBuf> = file.into_iter().collect();
            ai_bridge::run_agent(&config::Config::load(), &prompt.join(" "), &files, &config::sandbox_dir().join("session_cli.json"), |c| {
                if c.starts_with('\u{5}') {
                    return;
                }
                print!("{c}");
                let _ = std::io::stdout().flush();
            })?;
            Ok(String::new())
        }
    }
}

/// Used by the embedded Python interpreter (`kryptx_native.kryptx`) and the GUI chat.
/// Zip entry bytes (None if missing / not a zip).
fn zip_entry(data: &[u8], name: &str) -> Option<Vec<u8>> {
    use std::io::Read;
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(data)).ok()?;
    let mut f = z.by_name(name).ok()?;
    let mut b = Vec::new();
    f.by_ref().take(16 << 20).read_to_end(&mut b).ok()?;
    Some(b)
}

/// Secret scan of raw bytes, or of every useful entry of a zip/APK (hits are tagged with the entry name).
fn scan_any(data: &[u8]) -> Vec<crate::secrets::Hit> {
    use std::io::Read;
    if !data.starts_with(b"PK") {
        return crate::secrets::scan(data);
    }
    let mut all = Vec::new();
    let Ok(mut z) = zip::ZipArchive::new(std::io::Cursor::new(data)) else { return crate::secrets::scan(data) };
    let mut total = 0u64;
    for i in 0..z.len().min(600) {
        let Ok(mut f) = z.by_index(i) else { continue };
        let n = f.name().to_string();
        let lower = n.to_lowercase();
        if f.is_dir() || [".png", ".jpg", ".jpeg", ".webp", ".gif", ".mp3", ".ogg", ".mp4", ".ttf", ".otf"].iter().any(|e| lower.ends_with(e)) {
            continue;
        }
        total += f.size();
        if total > 150 << 20 {
            break;
        }
        let mut b = Vec::new();
        if f.by_ref().take(30 << 20).read_to_end(&mut b).is_err() {
            continue;
        }
        for mut h in crate::secrets::scan(&b) {
            h.value = format!("{}   [{n}]", h.value);
            all.push(h);
        }
    }
    all
}

fn full_report(file: &Path) -> Result<String, String> {
    let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let fs = file.display().to_string();
    let mut md = format!("# Kryptx full report: {name}\n\n## Inspect\n```\n{}\n```\n", exec_args(&["inspect".into(), fs.clone()]).trim_end());
    let data = util::read_file(file)?;
    let is_text = !data.iter().take(4096).any(|&b| b == 0);
    let mut target = file.to_path_buf();
    if is_text && String::from_utf8_lossy(&data[..data.len().min(200_000)]).contains(['(', '=']) {
        let d = exec_args(&["deobf".into(), fs.clone()]);
        md += &format!("\n## Deobfuscation\n```\n{}\n```\n", d.trim_end());
        let deobf = out_file(file, ".deobf.lua");
        if deobf.is_file() {
            target = deobf;
        }
    }
    if is_text && target != file.to_path_buf() {
        let (c, st) = crate::lua_clean::clean(&String::from_utf8_lossy(&util::read_file(&target)?));
        let _ = write_out(file, ".clean.lua", c.as_bytes());
        md += &format!("\n## Cleanup\nfolded {}, dead blocks {}, renamed {} (wrote .clean.lua)\n", st.folded, st.dead_blocks, st.renamed);
    }
    if data.starts_with(b"PK") {
        md += &format!("\n## Manifest\n```\n{}\n```\n", exec_args(&["manifest".into(), fs.clone()]).trim_end());
    }
    if is_text {
        let t = String::from_utf8_lossy(&util::read_file(&target)?).into_owned();
        md += &format!("\n## Hidden strings\n```\n{}```\n", crate::lua_strings::report(&t));
    }
    md += &format!("\n## Secrets and URLs\n```\n{}```\n", crate::secrets::render(&scan_any(&data), 20));
    let p = write_out(file, ".full.md", md.as_bytes())?;
    Ok(format!("{}\nwrote {}", md.lines().take(60).collect::<Vec<_>>().join("\n"), p.display()))
}

pub fn exec_args(args: &[String]) -> String {
    let argv = std::iter::once("kryptx".to_string()).chain(args.iter().cloned());
    match Cli::try_parse_from(argv) {
        Ok(c) => run(c).unwrap_or_else(|e| format!("! {e}")),
        Err(e) => format!("! {e}"),
    }
}
