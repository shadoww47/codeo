//! Command line interface. `run()` returns text so the GUI, the AI agent
//! (through the embedded interpreter) and the terminal all share one code path.

use crate::{ai_bridge, config, deobf, embedded_src, lua_crypto, lua_inspector, termux, tools, util};
use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "kryptx", version = "1.0.0", about = "Kryptx - Lua decrypt / deobfuscation lab with AI engine")]
pub struct Cli {
    #[command(subcommand)]
    pub cmd: Cmd,
}

#[derive(Subcommand)]
pub enum Cmd {
    /// Decrypt a Lua file (auto layers, or --method/--key)
    Decrypt {
        file: PathBuf,
        #[arg(long)]
        auto: bool,
        /// xor | rc4 | xor-b64 | rc4-b64
        #[arg(long)]
        method: Option<String>,
        #[arg(long)]
        key: Option<String>,
        #[arg(short, long)]
        out: Option<PathBuf>,
    },
    /// Encrypt a Lua file into a self-decrypting loader
    Encrypt {
        file: PathBuf,
        #[arg(long, default_value = "xor")]
        method: String,
        #[arg(long)]
        key: String,
        #[arg(short, long)]
        out: Option<PathBuf>,
    },
    /// Deobfuscate a Lua script (string.char, escapes, concat, base64, beautify)
    Deobf {
        file: PathBuf,
        #[arg(short, long)]
        out: Option<PathBuf>,
    },
    /// Inspect a Lua source/bytecode file (or every Lua inside an APK/ZIP)
    Inspect { file: PathBuf },
    /// Regex search a file (or the Lua files of an APK)
    Search { pattern: String, file: PathBuf },
    /// Line diff of two files
    Diff { a: PathBuf, b: PathBuf },
    /// Ask the AI engine (add --agent to let it write/run scripts in the sandbox)
    Ai {
        prompt: Vec<String>,
        #[arg(short, long)]
        file: Vec<PathBuf>,
        #[arg(long)]
        agent: bool,
    },
    /// Write Termux helper scripts + the AI engine to the export folder
    Termux,
    /// Export the built-in source to <export>/kryptx_src
    ExportSrc,
}

fn out_path(file: &std::path::Path, out: &Option<PathBuf>, suffix: &str) -> PathBuf {
    out.clone().unwrap_or_else(|| PathBuf::from(format!("{}{}", file.display(), suffix)))
}

pub fn run(cli: Cli) -> Result<String, String> {
    match cli.cmd {
        Cmd::Decrypt { file, auto, method, key, out } => {
            let data = util::read_file(&file)?;
            let (msg, plain) = match (method, key) {
                (Some(m), Some(k)) if !auto => (format!("decrypted with {m}"), lua_crypto::decrypt_with_key(&data, &m, &k)?),
                _ => {
                    let (trail, p) = lua_crypto::auto_decrypt(&data);
                    (trail.join("\n"), p)
                }
            };
            let o = out_path(&file, &out, ".dec.lua");
            std::fs::write(&o, &plain).map_err(|e| e.to_string())?;
            Ok(format!("{msg}\nwrote {} ({} bytes)", o.display(), plain.len()))
        }
        Cmd::Encrypt { file, method, key, out } => {
            let s = lua_crypto::encrypt_lua(&util::read_file(&file)?, &method, &key)?;
            let o = out_path(&file, &out, ".enc.lua");
            std::fs::write(&o, &s).map_err(|e| e.to_string())?;
            Ok(format!("wrote {} ({method}, key length {})", o.display(), key.len()))
        }
        Cmd::Deobf { file, out } => {
            let r = deobf::run_all(&String::from_utf8_lossy(&util::read_file(&file)?));
            let o = out_path(&file, &out, ".deobf.lua");
            std::fs::write(&o, &r.output).map_err(|e| e.to_string())?;
            Ok(format!("{}\nwrote {}", r.steps.join("\n"), o.display()))
        }
        Cmd::Inspect { file } => {
            let ext = file.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
            if matches!(ext.as_str(), "apk" | "zip" | "jar") {
                let list = lua_inspector::scan_zip_for_lua(&file)?;
                let mut s = format!("{} Lua file(s) inside\n", list.len());
                for (n, d) in list {
                    s += &format!("\n▸ {n}\n{}", lua_inspector::inspect(&d).render());
                }
                Ok(s)
            } else {
                Ok(tools::lua_lab_report(&util::read_file(&file)?).0)
            }
        }
        Cmd::Search { pattern, file } => tools::regex_search(&pattern, &file),
        Cmd::Diff { a, b } => Ok(tools::simple_diff(
            &String::from_utf8_lossy(&util::read_file(&a)?),
            &String::from_utf8_lossy(&util::read_file(&b)?),
        )),
        Cmd::Ai { prompt, file, agent } => ai_bridge::run_ai(&config::Config::load(), &prompt.join(" "), &file, agent),
        Cmd::Termux => {
            let d = config::export_dir();
            ai_bridge::extract_engine()?;
            for (n, b) in [("kryptx_termux.sh", termux::SETUP_SCRIPT), ("kryptx_pull_installed.sh", termux::PULL_INSTALLED), ("kryptx_vt.sh", termux::VT_HELPER)] {
                std::fs::write(d.join(n), b).map_err(|e| e.to_string())?;
            }
            Ok(format!("wrote Termux scripts + kryptx_ai_engine.py to {}", d.display()))
        }
        Cmd::ExportSrc => embedded_src::export_all(),
    }
}

/// Used by the embedded Python interpreter (`kryptx_native.kryptx`).
pub fn exec_args(args: &[String]) -> String {
    let argv = std::iter::once("kryptx".to_string()).chain(args.iter().cloned());
    match Cli::try_parse_from(argv) {
        Ok(c) => run(c).unwrap_or_else(|e| format!("error: {e}")),
        Err(e) => format!("error: {e}"),
    }
}
