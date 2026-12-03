use clap::Parser;
use colored::Colorize;
use kryptx::{ai_bridge, cli, config};
use std::io::{self, BufRead, Write};
use std::path::PathBuf;

const HELP: &str = "Commands (a file must be attached first with: open <path>)\n\
  open <path>        attach a file (you can also drag a file onto kryptx.exe)\n\
  inspect | deobf | elf | apk | strings | hex     analyse the attached file\n\
  decrypt [xor|rc4|xor-b64|rc4-b64 KEY]           decrypt (auto when no key)\n\
  key <api key> | provider <nvidia|groq|openrouter|openai|custom> | model <id>\n\
  help | exit        anything else is sent to the AI agent (needs Python 3 on this PC)\n";


/// Interactive mode: used when the exe is double-clicked or a file is dropped onto it.
fn interactive(first: Option<PathBuf>) {
    println!("{}", "{ ||| }  Kryptx".bold().truecolor(239, 92, 44));
    println!("Lua deobfuscation & reverse engineering. Type 'help' for commands.\n");
    let mut file = first;
    if let Some(f) = &file {
        println!("attached {}", f.display());
        println!("{}\n", cli::exec_args(&["inspect".into(), f.display().to_string()]));
    }
    let stdin = io::stdin();
    loop {
        print!("{} ", "kryptx>".truecolor(239, 92, 44).bold());
        let _ = io::stdout().flush();
        let mut line = String::new();
        if stdin.lock().read_line(&mut line).unwrap_or(0) == 0 {
            break;
        }
        let line = line.trim();
        let mut it = line.split_whitespace();
        let cmd = it.next().unwrap_or("");
        let rest: Vec<String> = it.map(String::from).collect();
        match cmd {
            "" => {}
            "exit" | "quit" | "q" => break,
            "help" | "?" => println!("{HELP}"),
            "open" => {
                let p = PathBuf::from(line[cmd.len()..].trim().trim_matches('"'));
                if p.is_file() {
                    println!("attached {}", p.display());
                    file = Some(p);
                } else {
                    println!("! not a file: {}", p.display());
                }
            }
            "key" | "provider" | "model" => {
                let mut c = config::Config::load();
                match (cmd, rest.first()) {
                    ("key", Some(k)) => c.api_key = k.clone(),
                    ("model", Some(m)) => c.model = m.clone(),
                    ("provider", Some(p)) => {
                        let (e, m) = config::preset(p);
                        c.provider = p.clone();
                        c.endpoint = e.into();
                        c.model = m.into();
                    }
                    _ => {
                        println!("! missing value");
                        continue;
                    }
                }
                c.save();
                println!("saved");
            }
            "inspect" | "deobf" | "elf" | "apk" | "strings" | "hex" | "decrypt" => match &file {
                None => println!("! attach a file first: open <path>"),
                Some(f) => {
                    let f = f.display().to_string();
                    let a: Vec<String> = match cmd {
                        "decrypt" if rest.len() >= 2 => vec!["decrypt".into(), f, "--method".into(), rest[0].clone(), "--key".into(), rest[1..].join(" ")],
                        "decrypt" => vec!["decrypt".into(), f, "--auto".into()],
                        _ => vec![cmd.to_string(), f],
                    };
                    println!("{}", cli::exec_args(&a));
                }
            },
            _ => {
                let cfg = config::Config::load();
                let session = config::sandbox_dir().join("session_cli.json");
                if let Err(e) = ai_bridge::run_agent(&cfg, line, &file.iter().cloned().collect::<Vec<_>>(), &session, |c| {
                    if c.starts_with('\u{5}') {
                        return;
                    }
                    print!("{c}");
                    let _ = io::stdout().flush();
                }) {
                    println!("! {e}");
                }
            }
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // double-click (no arguments) or a file dropped on the exe -> interactive mode
    if args.is_empty() {
        interactive(None);
        return;
    }
    if args.len() == 1 && PathBuf::from(&args[0]).is_file() {
        interactive(Some(PathBuf::from(&args[0])));
        return;
    }
    let cli = kryptx::cli::Cli::parse();
    match kryptx::cli::run(cli) {
        Ok(s) => println!("{s}"),
        Err(e) => {
            eprintln!("{} {e}", "error:".red().bold());
            std::process::exit(1);
        }
    }
}
