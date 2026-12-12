//! Codeo Rust engine: the agent loop in Rust. Model calls, context trimming, permissions, sessions and the
//! fast read tools run natively; writing, shell, network and git go to the Python tool server, and the
//! helper agents (researcher, reviewer, tester, planner) are Python scripts run in parallel.
//! Anything this engine does not support is handed whole to the Python engine (see `run`).
pub mod agent;
pub mod args;
pub mod session;
pub mod shell;
pub mod transport;

use std::io::Write;

/// Entry point of `codeo agent <engine args>`; returns the process exit code.
pub fn run_with(argv: Vec<String>, net: &dyn transport::Net) -> i32 {
    let parsed = args::parse(&argv);
    let py = std::env::var("CODEO_ENGINE_PY").unwrap_or_default();
    let python = std::env::var("CODEO_PYTHON").unwrap_or_else(|_| "python3".into());
    if let Some(why) = parsed.fallback_reason() {
        return hand_over(&python, &py, &argv, &why);
    }
    let cfg = parsed.cfg();
    let mut backend = match agent::PyBackend::start(&python, &py, &parsed) {
        Ok(b) => b,
        Err(e) => return hand_over(&python, &py, &argv, &format!("tool server: {e}")),
    };
    let mut out = std::io::stdout();
    let subs = agent::PySubs { python: python.clone(), py: py.clone(), args: parsed.clone() };
    let mut eng = agent::Engine { cfg: &cfg, net, tools: &mut backend, subs: &subs, parsed: &parsed, sleep_ms: 1500 };
    eng.run(&mut out);
    let _ = out.flush();
    0
}

fn hand_over(python: &str, py: &str, argv: &[String], why: &str) -> i32 {
    if py.is_empty() || !std::path::Path::new(py).exists() {
        eprintln!("! the Rust engine cannot run this ({why}) and the Python engine was not found (CODEO_ENGINE_PY)");
        return 2;
    }
    println!("~ Rust engine: {why} - using the Python engine for this run");
    let st = std::process::Command::new(python).arg("-u").arg(py).args(argv).status();
    st.ok().and_then(|s| s.code()).unwrap_or(1)
}

#[cfg(test)]
mod tests;
