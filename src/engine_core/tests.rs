use super::*;
use super::json::J;
use super::regex::Regex;
use std::fs;

fn tmp(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("codeo_core_{}_{}", name, std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn json_roundtrip() {
    let v = json::parse(r#"{"a":[1,2.5,"x\né😀"],"b":{"c":null,"d":true}}"#).unwrap();
    assert_eq!(v.arr("a").len(), 3);
    assert_eq!(v.arr("a")[2], J::s("x\né😀"));
    let again = json::parse(&v.dump()).unwrap();
    assert_eq!(v, again);
    assert!(json::parse("{bad").is_err());
}

#[test]
fn regex_basics() {
    let t = |p: &str, s: &str| Regex::new(p, false).unwrap().is_match(s);
    assert!(t("fn \\w+\\(", "pub fn main() {"));
    assert!(t("^import", "import os"));
    assert!(!t("^import", " import os"));
    assert!(t("a|b", "xxb"));
    assert!(t("(ab)+c", "ababc"));
    assert!(t("colou?r", "color"));
    assert!(t("[0-9]{3}-\\d{4}", "call 555-1234"));
    assert!(!t("[0-9]{3}-\\d{4}", "call 55-1234"));
    assert!(t("x.*y$", "xaaay"));
    assert!(!t("x.*y$", "xaaayz"));
    assert!(t("[^a-c]z", "dz"));
    assert!(Regex::new("HELLO", true).unwrap().is_match("say hello"));
    assert!(Regex::new("(unclosed", false).is_err());
    // no catastrophic hang on a simple nested quantifier with a short input
    assert!(!t("(a+)+b", "aaaaaaaaaaaaaaaac"));
}

#[test]
fn glob_rules() {
    assert!(fs_tools::glob("*.rs", "src/main.rs"));
    assert!(fs_tools::glob("src/**/*.rs", "src/a/b/c.rs"));
    assert!(fs_tools::glob("src/*.rs", "src/c.rs"));
    assert!(!fs_tools::glob("src/*.rs", "src/a/c.rs"));
    assert!(fs_tools::glob("test_?.py", "x/test_1.py"));
}

#[test]
fn project_tools() {
    let d = tmp("proj");
    fs::create_dir_all(d.join("src")).unwrap();
    fs::create_dir_all(d.join("node_modules/x")).unwrap();
    fs::write(d.join("src/main.rs"), "fn main() {\n    println!(\"hi\");\n}\n").unwrap();
    fs::write(d.join("README.md"), "# Demo\n").unwrap();
    fs::write(d.join("node_modules/x/skip.js"), "fn main").unwrap();
    fs::write(d.join("bin.dat"), [0u8, 1, 2, 3]).unwrap();
    let root = d.to_string_lossy().to_string();
    let r = json::parse(&dispatch("search", &J::obj(vec![("root", J::s(&*root)), ("pattern", J::s("fn \\w+"))]).dump())).unwrap();
    assert_eq!(r.str("out"), "src/main.rs:1: fn main() {");
    let r = json::parse(&dispatch("find", &J::obj(vec![("root", J::s(&*root)), ("pattern", J::s("*.md"))]).dump())).unwrap();
    assert_eq!(r.str("out"), "README.md");
    let r = json::parse(&dispatch("project_map", &J::obj(vec![("root", J::s(&*root))]).dump())).unwrap();
    assert!(r.str("out").contains("Rust (1)"), "{}", r.str("out"));
    assert!(r.str("out").contains("src/"));
    let p = d.join("src/main.rs").to_string_lossy().to_string();
    let r = json::parse(&dispatch("read_file", &J::obj(vec![("path", J::s(&*p)), ("start", J::Num(2.0)), ("end", J::Num(2.0))]).dump())).unwrap();
    assert_eq!(r.str("out"), "2:     println!(\"hi\");\n(lines 2-2 of 3)");
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn edit_rules() {
    assert_eq!(fs_tools::edit_text("a b a", "b", "c", false, "f").unwrap(), ("a c a".to_string(), 1));
    assert!(fs_tools::edit_text("a b a", "a", "c", false, "f").unwrap_err().contains("2 times"));
    assert_eq!(fs_tools::edit_text("a b a", "a", "c", true, "f").unwrap(), ("c b c".to_string(), 2));
    assert!(fs_tools::edit_text("a", "z", "c", false, "f").unwrap_err().contains("not found"));
    assert!(fs_tools::edit_text("a", "", "c", false, "f").is_err());
}

#[test]
fn diff_output() {
    let d = fs_tools::diff("a\nb\nc\nd\n", "a\nB\nc\nd\ne\n", "x.txt", 1);
    assert!(d.starts_with("--- a/x.txt\n+++ b/x.txt\n"));
    assert!(d.contains("-b\n+B\n"), "{d}");
    assert!(d.contains("+e\n"), "{d}");
    assert_eq!(fs_tools::diff("same\n", "same\n", "x", 3), "");
}

#[test]
fn sandbox_rules() {
    assert!(sandbox::check_command("rm -rf /").is_some());
    assert!(sandbox::check_command("ls && git push --force origin main").is_some());
    assert!(sandbox::check_command("git push origin main").is_none());
    assert!(sandbox::check_command("ls -la").is_none());
    assert!(sandbox::check_command("a;  su  ;b").is_some());
    assert_eq!(sandbox::safe_path("/home/p", "src/../a.txt").unwrap(), "/home/p/a.txt");
    assert!(sandbox::safe_path("/home/p", "../etc/passwd").is_err());
    assert!(sandbox::safe_path("/home/p", "/etc/passwd").is_err());
    assert_eq!(sandbox::safe_path("/home/p", "/home/p/x").unwrap(), "/home/p/x");
}

#[test]
fn secrets() {
    let s = sandbox::scan_secrets("let k = \"sk-abcdefghijklmnopqrstuvwxyz123456\";\npassword = \"hunter2hunter2\"\nname = bob\ntoken: ${TOKEN}\n");
    assert_eq!(s.len(), 2, "{:?}", s.iter().map(|x| (x.kind, x.line)).collect::<Vec<_>>());
    assert!(!s[0].preview.contains("klmnop"));
}

#[test]
fn trimming() {
    let mut msgs = vec![
        J::obj(vec![("role", J::s("system")), ("content", J::s("sys"))]),
        J::obj(vec![("role", J::s("user")), ("content", J::s("task"))]),
    ];
    for i in 0..12 {
        msgs.push(J::obj(vec![("role", J::s("assistant")), ("content", J::s("a".repeat(900)))]));
        msgs.push(J::obj(vec![("role", J::s("user")), ("content", J::s(format!("Result: {}", "r".repeat(3000 + i))))]));
    }
    let (out, before, after) = context::trim(&msgs, 30000, 8, 500, 400);
    assert!(before > 40000 && after < 30000, "{before} {after}");
    assert_eq!(out.len(), msgs.len());
    assert_eq!(out[0], msgs[0]);
    assert_eq!(out[out.len() - 1], msgs[msgs.len() - 1]);
    assert!(out[3].str("content").contains("trimmed"));
    let (same, _, _) = context::trim(&msgs[..4], 10, 8, 500, 400);
    assert_eq!(same.len(), 4);
    assert!(context::count_tokens("hello world") >= 2);
}

#[test]
fn dispatch_errors() {
    assert_eq!(json::parse(&dispatch("nope", "{}")).unwrap().get("ok"), Some(&J::Bool(false)));
    assert_eq!(json::parse(&dispatch("search", "{bad")).unwrap().get("ok"), Some(&J::Bool(false)));
    let p = json::parse(&dispatch("ping", "")).unwrap();
    assert_eq!(p.str("out"), "pong");
}
