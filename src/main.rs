use clap::Parser;
use colored::Colorize;

fn main() {
    let cli = kryptx::cli::Cli::parse();
    match kryptx::cli::run(cli) {
        Ok(s) => println!("{s}"),
        Err(e) => {
            eprintln!("{} {e}", "error:".red().bold());
            std::process::exit(1);
        }
    }
}
