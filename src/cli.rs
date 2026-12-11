//! Command line interface. `run()` returns text so the GUI chat, the AI agent
//! (through the embedded interpreter) and a desktop terminal share one code path.

use crate::{ai_bridge, binfo, config, native, tools, util};
use clap::{Parser, Subcommand};
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Parser)]
#[command(name = "codeo", version = env!("CARGO_PKG_VERSION"), about = "Codeo - AI coding assistant for the terminal")]
pub struct Cli {
    /// write output files here instead of the default output folder
    #[arg(long, global = true)]
    pub out: Option<PathBuf>,
    #[command(subcommand)]
    pub cmd: Cmd,
}

#[derive(Subcommand)]
pub enum Cmd {
    /// Auto-detect the file type and report
    Inspect { file: PathBuf },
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
    /// Search text (or --hex bytes) across files, folders and inside APK/ZIP archives
    Search {
        query: String,
        paths: Vec<PathBuf>,
        #[arg(long)]
        hex: bool,
        #[arg(long, default_value_t = 200)]
        max: usize,
    },
    /// Zip the output folder (--sandbox adds the AI sandbox) or copy it to Download (--copy)
    Bundle {
        #[arg(long)]
        sandbox: bool,
        #[arg(long)]
        copy: bool,
    },
    /// Convert a Markdown report to a styled HTML page (open it in a browser and Print > Save as PDF) -> <name>.html
    Html { file: PathBuf },
    /// Native ELF report (.so): hardening, JNI exports, imports
    Elf { file: PathBuf },
    /// URLs, IPs, API keys, tokens and encoded blobs in any file (also inside APK/ZIP)
    Secrets { file: PathBuf },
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
        /// extension home (default: the Codeo data folder)
        #[arg(long)]
        home: Option<PathBuf>,
        /// project folder (its servers load only when trusted)
        #[arg(long)]
        project: Option<PathBuf>,
    },
    /// Extension setup used by the AI agent: skill-install|skill-remove|plugin-install|plugin-remove|mcp-add|mcp-remove|memory-add
    Ext {
        /// options go before the action: `codeo ext --home H --project P mcp-add name npx -y pkg`
        #[arg(long)]
        home: Option<PathBuf>,
        #[arg(long)]
        project: Option<PathBuf>,
        action: String,
        #[arg(allow_hyphen_values = true, trailing_var_arg = true)]
        a: Vec<String>,
    },
    /// Fast engine tools (search, find, diff, command checks...). Reads a JSON request on stdin, prints a JSON answer.
    Core { op: String },
    /// Rust AI engine (same flags as the Python engine; unsupported runs are handed to it)
    Agent {
        #[arg(allow_hyphen_values = true, trailing_var_arg = true)]
        args: Vec<String>,
    },
    /// Ask the AI agent one question and print the answer (no interactive terminal needed)
    Ai {
        prompt: Vec<String>,
        #[arg(short, long)]
        file: Option<PathBuf>,
    },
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
        Cmd::Agent { args } => {
            let code = crate::rust_engine_net::run(args);
            std::process::exit(code);
        }
        Cmd::Core { op } => {
            use std::io::Read;
            let mut input = String::new();
            std::io::stdin().read_to_string(&mut input).map_err(|e| e.to_string())?;
            Ok(crate::engine_core::dispatch(&op, &input))
        }
        Cmd::Inspect { file } => {
            let data = util::read_file(&file)?;
            let kind = binfo::sniff(&data);
            let mut s = format!("{}  ({}, {} bytes)\n{}\n", file.display(), binfo::describe(kind), data.len(), tools::hashes(&data));
            s += &match kind {
                "elf" => native::elf_report(&data)?,
                _ => binfo::overview(&data),
            };
            Ok(s)
        }
        Cmd::Html { file } => {
            let md = String::from_utf8_lossy(&util::read_file(&file)?).into_owned();
            let title = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let html = crate::mdhtml::to_html(&title, &md);
            let p = write_out(&file, ".html", html.as_bytes())?;
            Ok(format!("wrote {}\nOpen it in a browser and use Print > Save as PDF for a PDF.", p.display()))
        }
        Cmd::Secrets { file } => {
            let data = util::read_file(&file)?;
            let hits = scan_any(&data);
            let out = crate::secrets::render(&hits, 25);
            let p = write_out(&file, ".secrets.txt", out.as_bytes())?;
            Ok(format!("{out}\nwrote {}", p.display()))
        }
        Cmd::Search { query, paths, hex, max } => {
            let roots = if paths.is_empty() { vec![config::sandbox_dir()] } else { paths };
            Ok(crate::search::render(&crate::search::run(&roots, &query, hex, max), &query))
        }
        Cmd::Bundle { sandbox, copy } => crate::bundle::run(sandbox, copy),
        Cmd::Strings { file, min } => Ok(binfo::strings_report(&util::read_file(&file)?, min, 300)),
        Cmd::Hex { file, offset, len } => Ok(binfo::hexdump(&util::read_file(&file)?, offset, len)),
        Cmd::Elf { file } => native::elf_report(&util::read_file(&file)?),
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
                    let f = project.unwrap_or_else(|| home.clone()).join("CODEO.md");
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

pub fn exec_args(args: &[String]) -> String {
    let argv = std::iter::once("codeo".to_string()).chain(args.iter().cloned());
    match Cli::try_parse_from(argv) {
        Ok(c) => run(c).unwrap_or_else(|e| format!("! {e}")),
        Err(e) => format!("! {e}"),
    }
}
