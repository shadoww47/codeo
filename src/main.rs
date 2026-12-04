use clap::Parser;
use colored::Colorize;
use std::path::PathBuf;

/// Starts the chat; on failure shows the reason and waits (a double-clicked window would vanish otherwise).
fn chat(dir: Option<PathBuf>, resume: bool, file: Option<PathBuf>) {
    if let Err(e) = kryptx::chat_tui::run(dir, resume, file) {
        eprintln!("{} {e}", "error:".red().bold());
        let mut s = String::new();
        let _ = std::io::stdin().read_line(&mut s);
        std::process::exit(1);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // `kryptx` alone (or a double-click, or a file dropped on the exe) opens the chat, like `claude`
    if args.is_empty() {
        chat(None, false, None);
        return;
    }
    if args.len() == 1 && PathBuf::from(&args[0]).is_file() {
        chat(None, false, Some(PathBuf::from(&args[0])));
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
