use super::agent::*;
use super::args::{self, Cfg};
use super::transport::{self, Net};
use crate::engine_core::json::J;
use std::cell::RefCell;

struct Script { replies: RefCell<Vec<String>>, bodies: RefCell<Vec<String>> }
impl Script {
    fn new(r: &[&str]) -> Self { Script { replies: RefCell::new(r.iter().rev().map(|s| s.to_string()).collect()), bodies: RefCell::new(vec![]) } }
}
fn wrap(c: &str) -> String { J::obj(vec![("choices", J::Arr(vec![J::obj(vec![("message", J::obj(vec![("content", J::s(c))]))])]))]).dump() }
impl Net for Script {
    fn post(&self, _c: &Cfg, body: &str) -> Result<String, String> {
        self.bodies.borrow_mut().push(body.to_string());
        match self.replies.borrow_mut().pop() {
            Some(r) if r.starts_with("ERR:") => Err(r[4..].to_string()),
            Some(r) => Ok(wrap(&r)),
            None => Err("HTTP 500: out of script".into()),
        }
    }
}
/// One project folder per test thread, so tests running in parallel never touch each other's files.
fn root_dir() -> std::path::PathBuf {
    let id: String = format!("{:?}", std::thread::current().id()).chars().filter(|c| c.is_ascii_digit()).collect();
    std::env::temp_dir().join(format!("codeo_rs_{}_{id}", std::process::id()))
}
struct Fake { log: Vec<String> }
impl Backend for Fake {
    fn root(&self) -> String { root_dir().to_string_lossy().into_owned() }
    fn switched(&self) -> bool { false }
    fn act(&mut self, a: &J) -> (String, Vec<String>) {
        self.log.push(a.dump());
        if a.str("action") == "write_file" { ("wrote x.txt (3 chars)".into(), vec!["Δ x.txt (+1 -0) new #1".into(), "│+abc".into()]) } else { ("exit 0\nok".into(), vec![]) }
    }
    fn finish(&mut self) -> (Vec<String>, String) { (vec![], String::new()) }
}
struct NoSubs;
impl Subs for NoSubs { fn run(&self, a: &J, _r: &str, _c: &Cfg, _l: &mut dyn std::io::Write) -> String { format!("helpers ran: {}", a.str("action")) } }

fn go(replies: &[&str], extra: &[&str]) -> (String, Script, Vec<String>) {
    let mut argv: Vec<String> = ["-p", "custom", "-e", "http://127.0.0.1:1/x", "-m", "m", "--agent", "--role", "code", "--confine", "--retries", "1", "--max-steps", "6"].iter().map(|s| s.to_string()).collect();
    argv.extend(extra.iter().map(|s| s.to_string()));
    argv.push("do the task".into());
    let d = root_dir();
    std::fs::create_dir_all(&d).unwrap();
    let _ = std::fs::remove_file(d.join("x.txt"));
    let parsed = args::parse(&argv);
    assert!(parsed.fallback_reason().is_none(), "{:?}", parsed.fallback_reason());
    let cfg = parsed.cfg();
    let net = Script::new(replies);
    let mut fake = Fake { log: vec![] };
    let mut out: Vec<u8> = vec![];
    { let mut e = Engine { cfg: &cfg, net: &net, tools: &mut fake, subs: &NoSubs, parsed: &parsed, sleep_ms: 0 }; e.run(&mut out); }
    (String::from_utf8_lossy(&out).into_owned(), net, fake.log)
}

#[test]
fn args_and_fallback() {
    let p = args::parse(&["--agent".into(), "--role".into(), "code".into(), "--plan".into(), "/x".into(), "task".into()]);
    assert!(p.fallback_reason().unwrap().contains("--plan"));
    let p = args::parse(&["--talk".into(), "hi".into()]);
    assert!(p.fallback_reason().is_some());
    let p = args::parse(&["--agent".into(), "--role".into(), "".into(), "t".into()]);
    assert!(p.fallback_reason().unwrap().contains("code role"));
    let p = args::parse(&["--agent".into(), "--role".into(), "code".into(), "-f".into(), "a.png".into(), "t".into()]);
    assert!(p.fallback_reason().unwrap().contains("files"));
    let p = args::parse(&["-p".into(), "groq".into(), "--agent".into(), "--role".into(), "code".into(), "--max-steps".into(), "9".into(), "fix the bug".into()]);
    assert!(p.fallback_reason().is_none());
    assert_eq!((p.max_steps, p.prompt.as_str()), (9, "fix the bug"));
    assert!(p.cfg().endpoint.contains("groq"));
}

#[test]
fn final_answer_and_prose() {
    let (o, _, _) = go(&["{\"action\":\"final\",\"answer\":\"done\"}"], &[]);
    assert!(o.trim_end().ends_with("done"), "{o}");
    let (o, _, _) = go(&["Just text, no tool."], &[]);
    assert!(o.contains("Just text, no tool."));
}

#[test]
fn write_then_check_then_final() {
    let undo = root_dir().join("undo");
    let _ = std::fs::remove_dir_all(&undo);
    let (o, _, log) = go(&[
        "{\"action\":\"write_file\",\"name\":\"x.txt\",\"content\":\"abc\"}",
        "{\"action\":\"edit_file\",\"name\":\"x.txt\",\"old\":\"abc\",\"new\":\"abd\"}",
        "{\"action\":\"final\",\"answer\":\"early\"}",
        "{\"action\":\"sh\",\"cmd\":\"cat x.txt\"}",
        "{\"action\":\"final\",\"answer\":\"all good\"}",
    ], &["--undo-dir", undo.to_str().unwrap()]);
    assert!(o.contains("● write_file(x.txt)"), "{o}");
    assert!(o.contains("Δ x.txt (+1 -0) new #") && o.contains("│+abc"), "{o}");
    assert!(o.contains("  └ wrote x.txt (3 chars)") && o.contains("  └ edited x.txt (1 replacement)") && o.contains("│-abc") && o.contains("│+abd"), "{o}");
    assert!(o.contains("~ checking the work before finishing"));
    assert!(o.trim_end().ends_with("all good"));
    // write and edit ran natively (only the shell command reached the tool process) and left two undo records
    assert_eq!(log.len(), 1, "{log:?}");
    assert_eq!(std::fs::read_to_string(root_dir().join("x.txt")).unwrap(), "abd");
    let n = std::fs::read_dir(&undo).unwrap().filter(|e| e.as_ref().unwrap().file_name().to_string_lossy().ends_with(".json")).count();
    assert_eq!(n, 2);
}

#[test]
fn bad_json_cutoff_and_duplicates() {
    let (o, net, _) = go(&["Sure: {\"action\":\"sh\", cmd: oops}", "{\"action\":\"sh\",\"cmd\":\"ls\"}", "{\"action\":\"sh\",\"cmd\":\"ls\"}", "{\"action\":\"final\",\"answer\":\"ok\"}"], &[]);
    assert!(o.contains("not valid JSON - asking the model to resend (1/2)"), "{o}");
    assert!(o.contains("you already did exactly this"));
    assert_eq!(net.bodies.borrow().len(), 4);
    let (o, _, _) = go(&["{\"action\":\"write_file\",\"name\":\"a\",\"content\":\"xxxxxxxx", "{\"action\":\"final\",\"answer\":\"ok\"}"], &[]);
    assert!(o.contains("cut off by the token limit") && o.contains("limit now 8192"), "{o}");
}

#[test]
fn retries_and_step_limit() {
    let (o, _, _) = go(&["ERR:HTTP 429: slow down", "{\"action\":\"final\",\"answer\":\"ok\"}"], &[]);
    assert!(o.contains("retry 1/1") && o.contains("ok"), "{o}");
    let (o, _, _) = go(&["ERR:HTTP 401: bad key"], &[]);
    assert!(o.contains("! HTTP 401: bad key"));
    let many: Vec<String> = (0..8).map(|i| format!("{{\"action\":\"sh\",\"cmd\":\"echo {i}\"}}")).collect();
    let r: Vec<&str> = many.iter().map(|s| s.as_str()).collect();
    let (o, _, _) = go(&r, &[]);
    assert!(o.contains("(stopped: step limit reached"));
}

#[test]
fn helpers_and_plan_and_failures() {
    let (o, _, _) = go(&["{\"action\":\"plan\",\"steps\":[\"a\",\"b\"],\"done\":[1]}", "{\"action\":\"agents\",\"jobs\":[{\"role\":\"reviewer\",\"task\":\"x\"}]}", "{\"action\":\"final\",\"answer\":\"ok\"}"], &[]);
    assert!(o.contains("\u{2611} 1. a") && o.contains("\u{2610} 2. b"));
    assert!(o.contains("helpers ran: agents"));
}

#[test]
fn native_read_and_permission() {
    let d = root_dir();
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("r.txt"), "one\ntwo\nthree\n").unwrap();
    let (o, _, log) = go(&["{\"action\":\"read_file\",\"name\":\"r.txt\"}", "{\"action\":\"final\",\"answer\":\"ok\"}"], &[]);
    assert!(o.contains("two") && log.is_empty(), "{o}");
    // denied write: the user answers n
    let ask = root_dir().join("ask");
    let _ = std::fs::remove_dir_all(&ask);
    std::fs::create_dir_all(&ask).unwrap();
    let a2 = ask.clone();
    let h = std::thread::spawn(move || {
        for _ in 0..200 {
            if a2.join("request.json").exists() { std::fs::write(a2.join("answer"), "n").unwrap(); return; }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    });
    let (o, _, log) = go(&["{\"action\":\"sh\",\"cmd\":\"rm x\"}", "{\"action\":\"final\",\"answer\":\"ok\"}"], &["--ask", ask.to_str().unwrap()]);
    h.join().unwrap();
    assert!(o.contains("the user did not allow this action") && log.is_empty(), "{o}");
}

#[test]
fn reply_parsing_and_trim() {
    let sse = "data: {\"choices\":[{\"delta\":{\"content\":\"he\"}}]}\n\ndata: {\"choices\":[{\"delta\":{\"content\":\"llo\",\"reasoning\":\"r\"}}]}\n\ndata: [DONE]\n";
    assert_eq!(transport::parse_reply(sse).unwrap(), ("hello".into(), "r".into()));
    assert!(transport::parse_reply("<html>").is_err());
    assert!(transport::retryable("HTTP 503: x") && !transport::retryable("HTTP 401: x") && transport::retryable("network error: dns"));
}
