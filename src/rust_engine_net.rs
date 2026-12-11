//! The real HTTP transport of the Rust engine (the only part that needs ureq).
use crate::rust_engine::args::Cfg;
use crate::rust_engine::transport::Net;
use std::time::Duration;

pub struct Ureq;

impl Net for Ureq {
    fn post(&self, cfg: &Cfg, body: &str) -> Result<String, String> {
        let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(cfg.timeout.max(5))).build();
        let mut req = agent.post(&cfg.endpoint).set("Content-Type", "application/json").set("Accept", "application/json").set("User-Agent", "codeo-ai/1.0");
        if !cfg.key.is_empty() { req = req.set("Authorization", &format!("Bearer {}", cfg.key)); }
        match req.send_string(body) {
            Ok(r) => r.into_string().map_err(|e| format!("network error: {e}")),
            Err(ureq::Error::Status(code, r)) => Err(format!("HTTP {code}: {}", r.into_string().unwrap_or_default().chars().take(500).collect::<String>())),
            Err(e) => Err(format!("network error: {e}")),
        }
    }
}

/// `codeo agent <engine flags>`: the Rust engine with the real HTTP transport.
pub fn run(argv: Vec<String>) -> i32 { crate::rust_engine::run_with(argv, &Ureq) }
