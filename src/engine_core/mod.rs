//! Codeo core: fast, dependency-free tools for the AI engine, reached as `codeo core <op>` with JSON on stdin.
//! Every op answers one JSON object: {"ok":true,"out":"text for the model",...} or {"ok":false,"error":"..."}.
pub mod context;
pub mod fs_tools;
pub mod json;
pub mod regex;
pub mod sandbox;

use json::J;
use std::path::Path;

fn fail(msg: impl Into<String>) -> String { J::obj(vec![("ok", J::Bool(false)), ("error", J::s(msg))]).dump() }
fn out(text: impl Into<String>) -> String { J::obj(vec![("ok", J::Bool(true)), ("out", J::s(text))]).dump() }

pub const OPS: [&str; 13] = ["search", "find", "project_map", "read_file", "edit_text", "diff", "check_command", "safe_path", "scan_secrets", "count_tokens", "trim_context", "ping", "walk"];

pub fn dispatch(op: &str, input: &str) -> String {
    let req = if input.trim().is_empty() { J::Obj(vec![]) } else { match json::parse(input) { Ok(v) => v, Err(e) => return fail(format!("bad JSON: {e}")) } };
    let root = req.str("root");
    let root = Path::new(if root.is_empty() { "." } else { &root }).to_path_buf();
    match op {
        "ping" => J::obj(vec![("ok", J::Bool(true)), ("out", J::s("pong")), ("version", J::s(env!("CARGO_PKG_VERSION"))), ("ops", J::Arr(OPS.iter().map(|o| J::s(*o)).collect()))]).dump(),
        "search" => {
            let max = req.int("max", 200).clamp(1, 2000) as usize;
            match fs_tools::search(&root, &req.str("pattern"), &req.str("glob"), req.bool("ignore_case"), max) { Ok(s) => out(s), Err(e) => fail(e) }
        }
        "find" => out(fs_tools::find(&root, &{ let p = req.str("pattern"); if p.is_empty() { "*".to_string() } else { p } })),
        "walk" => J::obj(vec![("ok", J::Bool(true)), ("files", J::Arr(fs_tools::walk(&root, req.int("max", 5000) as usize).into_iter().map(J::Str).collect()))]).dump(),
        "project_map" => out(fs_tools::project_map(&root)),
        "read_file" => match fs_tools::read_range(Path::new(&req.str("path")), &req.str("name"), req.int("start", 0), req.int("end", 0)) { Ok(s) => out(s), Err(e) => fail(e) },
        "edit_text" => match fs_tools::edit_text(&req.str("text"), &req.str("old"), &req.str("new"), req.bool("all"), &req.str("name")) {
            Ok((t, n)) => J::obj(vec![("ok", J::Bool(true)), ("text", J::Str(t)), ("count", J::Num(n as f64))]).dump(),
            Err(e) => fail(e),
        },
        "diff" => out(fs_tools::diff(&req.str("old"), &req.str("new"), &req.str("name"), req.int("context", 3).clamp(0, 20) as usize)),
        "check_command" => match sandbox::check_command(&req.str("cmd")) {
            Some(p) => J::obj(vec![("ok", J::Bool(true)), ("blocked", J::Bool(true)), ("out", J::s(format!("denied: blocked command pattern '{p}'")))]).dump(),
            None => J::obj(vec![("ok", J::Bool(true)), ("blocked", J::Bool(false)), ("out", J::s(""))]).dump(),
        },
        "safe_path" => match sandbox::safe_path(&req.str("root"), &req.str("path")) { Ok(p) => out(p), Err(e) => fail(e) },
        "scan_secrets" => {
            let found = sandbox::scan_secrets(&req.str("text"));
            let items: Vec<J> = found.iter().map(|s| J::obj(vec![("kind", J::s(s.kind)), ("line", J::Num(s.line as f64)), ("preview", J::s(s.preview.clone()))])).collect();
            J::obj(vec![("ok", J::Bool(true)), ("count", J::Num(items.len() as f64)), ("secrets", J::Arr(items))]).dump()
        }
        "count_tokens" => J::obj(vec![("ok", J::Bool(true)), ("tokens", J::Num(context::count_tokens(&req.str("text")) as f64))]).dump(),
        "trim_context" => {
            let (m, before, after) = context::trim(&req.arr("messages"), req.int("budget", 48000) as usize, req.int("keep_recent", 8) as usize, req.int("old_result", 500) as usize, req.int("old_action", 400) as usize);
            J::obj(vec![("ok", J::Bool(true)), ("messages", J::Arr(m)), ("before", J::Num(before as f64)), ("after", J::Num(after as f64))]).dump()
        }
        other => fail(format!("unknown core op '{other}'")),
    }
}

#[cfg(test)]
mod tests;
