//! Command line interface. `run()` returns text so the GUI chat, the AI agent
//! (through the embedded interpreter) and a desktop terminal share one code path.

use crate::{ai_bridge, apk, binfo, config, lua_crypto, lua_inspector, lua_run, native, tools, util};
use clap::{Parser, Subcommand};
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Parser)]
#[command(name = "kryptx", version = "1.7.8", about = "Kryptx - AI terminal for Lua deobfuscation and reverse engineering")]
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
    /// APK report: manifest, permissions, DEX findings, native libs, embedded Lua
    Apk { file: PathBuf },
    /// Chat with the AI agent from a desktop terminal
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
pub fn exec_args(args: &[String]) -> String {
    let argv = std::iter::once("kryptx".to_string()).chain(args.iter().cloned());
    match Cli::try_parse_from(argv) {
        Ok(c) => run(c).unwrap_or_else(|e| format!("! {e}")),
        Err(e) => format!("! {e}"),
    }
}
