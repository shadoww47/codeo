//! Model calls: body, reply parsing (plain JSON or SSE), retries with backoff, fallback model.
use super::args::Cfg;
use super::session::cancelled;
use crate::engine_core::json::{self, J};
use std::io::Write;

/// One HTTP POST of a JSON body; returns the raw response text or an error string
/// shaped like the Python engine's ("HTTP 429: ...", "network error: ...").
pub trait Net {
    fn post(&self, cfg: &Cfg, body: &str) -> Result<String, String>;
}

pub fn body(_cfg: &Cfg, model: &str, msgs: &[J], max_tokens: u64) -> String {
    J::obj(vec![("model", J::s(model)), ("messages", J::Arr(msgs.to_vec())), ("temperature", J::Num(0.2)), ("max_tokens", J::Num(max_tokens as f64)), ("stream", J::Bool(false))]).dump()
}

/// (content, reasoning) from an SSE stream or one plain JSON reply.
pub fn parse_reply(raw: &str) -> Result<(String, String), String> {
    let (mut content, mut reasoning, mut saw) = (String::new(), String::new(), false);
    for ln in raw.lines() {
        let Some(d) = ln.strip_prefix("data:") else { continue };
        saw = true;
        let d = d.trim();
        if d == "[DONE]" { break; }
        let Ok(v) = json::parse(d) else { continue };
        let ch = v.arr("choices").into_iter().next().unwrap_or(J::Null);
        let delta = ch.get("delta").or(ch.get("message")).cloned().unwrap_or(J::Null);
        content += &delta.str("content");
        reasoning += &{ let r = delta.str("reasoning_content"); if r.is_empty() { delta.str("reasoning") } else { r } };
    }
    if saw { return Ok((content, reasoning)); }
    let bad = || Err(format!("unexpected response: {}", raw.chars().take(300).collect::<String>()));
    let Ok(v) = json::parse(raw.trim()) else { return bad() };
    let Some(ch) = v.arr("choices").into_iter().next() else { return bad() };
    let Some(m) = ch.get("message") else { return bad() };
    Ok((m.str("content"), m.str("reasoning_content")))
}

pub fn retryable(msg: &str) -> bool {
    let m = msg.to_lowercase();
    !m.contains("cancelled") && ["http 429", "http 5", "network error", "timed out", "timeout", "empty reply", "connection", "unexpected response"].iter().any(|x| m.contains(x))
}

fn nap(ms: u64) {
    let mut t = 0;
    while t < ms && !cancelled() { std::thread::sleep(std::time::Duration::from_millis(250.min(ms - t).max(1))); t += 250; }
}

/// One model call with retries and the optional fallback model.
pub fn chat(cfg: &Cfg, net: &dyn Net, msgs: &[J], max_tokens: u64, log: &mut dyn Write, backoff_ms: u64) -> Result<(String, String), String> {
    let mut models = vec![cfg.model.clone()];
    if !cfg.fallback.is_empty() && cfg.fallback != cfg.model { models.push(cfg.fallback.clone()); }
    let mut last = String::new();
    for (mi, model) in models.iter().enumerate() {
        for attempt in 0..=cfg.retries {
            if cancelled() { return Err("cancelled".into()); }
            let r = net.post(cfg, &body(cfg, model, msgs, max_tokens)).and_then(|raw| parse_reply(&raw)).and_then(|(c, r)| if c.trim().is_empty() { Err(format!("empty reply from {model}")) } else { Ok((c, r)) });
            match r {
                Ok(x) => return Ok(x),
                Err(e) => {
                    if !retryable(&e) { return Err(e); }
                    last = e.clone();
                    if attempt < cfg.retries {
                        let _ = writeln!(log, "~ {} - retry {}/{}", e.chars().take(120).collect::<String>(), attempt + 1, cfg.retries);
                        nap(backoff_ms * (attempt as u64 + 1));
                    }
                }
            }
        }
        if mi + 1 < models.len() { let _ = writeln!(log, "~ switching to fallback model {}", models[mi + 1]); }
    }
    Err(last)
}
