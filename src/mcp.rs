//! MCP (Model Context Protocol) servers over stdio: config files, a small JSON-RPC client, and what the
//! AI agent needs (`kryptx mcp tools` lists the tools, `kryptx mcp call` runs one).
//! Config: `{"mcpServers": {"name": {"command": "npx", "args": ["-y", "pkg"], "env": {"KEY": "v"}}}}`
//! in ~/.kryptx/mcp.json, a plugin's mcp.json, or (after /trust) <project>/.kryptx/mcp.json and <project>/.mcp.json.

use crate::ext;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq)]
pub struct Server {
    pub name: String,
    pub command: String,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    pub source: String,
}

/// Config files in priority order (later ones override servers of the same name).
pub fn config_files(home: &Path, project: Option<&Path>) -> Vec<(PathBuf, String)> {
    let mut v = vec![(home.join("mcp.json"), "user".to_string())];
    for p in ext::list_plugins(home) {
        if let Some(f) = ext::plugin_mcp_file(&p.dir) {
            v.push((f, format!("plugin {}", p.name)));
        }
    }
    if let Some(pr) = project.filter(|pr| ext::is_trusted(home, pr)) {
        v.push((ext::project_dir(pr).join("mcp.json"), "project".to_string()));
        v.push((pr.join(".mcp.json"), "project".to_string()));
    }
    v
}

pub fn parse_servers(text: &str, source: &str) -> Vec<Server> {
    let Ok(v) = serde_json::from_str::<Value>(text) else { return Vec::new() };
    let Some(map) = v.get("mcpServers").or_else(|| v.get("servers")).and_then(|x| x.as_object()) else { return Vec::new() };
    map.iter()
        .filter_map(|(name, s)| {
            let command = s.get("command")?.as_str()?.to_string();
            let args = s.get("args").and_then(|a| a.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
            let env = s.get("env").and_then(|e| e.as_object()).map(|e| e.iter().filter_map(|(k, v)| v.as_str().map(|v| (k.clone(), v.to_string()))).collect()).unwrap_or_default();
            Some(Server { name: name.clone(), command, args, env, source: source.to_string() })
        })
        .collect()
}

pub fn load_servers(home: &Path, project: Option<&Path>) -> Vec<Server> {
    let mut out: Vec<Server> = Vec::new();
    for (file, source) in config_files(home, project) {
        if let Ok(text) = std::fs::read_to_string(&file) {
            for s in parse_servers(&text, &source) {
                out.retain(|o| o.name != s.name);
                out.push(s);
            }
        }
    }
    out
}

fn read_json(path: &Path) -> Value {
    std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).filter(|v| v.is_object()).unwrap_or_else(|| json!({}))
}

fn write_json(path: &Path, v: &Value) -> Result<(), String> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    std::fs::write(path, serde_json::to_string_pretty(v).unwrap_or_default()).map_err(|e| format!("{}: {e}", path.display()))
}

/// Adds (or replaces) a server in a config file.
pub fn add_server(file: &Path, name: &str, command: &str, args: &[String]) -> Result<(), String> {
    let mut v = read_json(file);
    let servers = v.as_object_mut().ok_or("bad config")?.entry("mcpServers").or_insert_with(|| json!({}));
    if !servers.is_object() {
        *servers = json!({});
    }
    servers.as_object_mut().ok_or("bad config")?.insert(name.to_string(), json!({ "command": command, "args": args }));
    write_json(file, &v)
}

pub fn remove_server(file: &Path, name: &str) -> Result<bool, String> {
    let mut v = read_json(file);
    let hit = v.get_mut("mcpServers").and_then(|s| s.as_object_mut()).map(|s| s.remove(name).is_some()).unwrap_or(false);
    if hit {
        write_json(file, &v)?;
    }
    Ok(hit)
}

struct Conn {
    child: Child,
    stdin: ChildStdin,
    rx: Receiver<String>,
    next: u64,
}

impl Drop for Conn {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Conn {
    fn start(s: &Server) -> Result<Conn, String> {
        let mut cmd = if cfg!(windows) {
            let mut c = Command::new("cmd");
            c.arg("/C").arg(&s.command);
            c
        } else {
            Command::new(&s.command)
        };
        cmd.args(&s.args).envs(s.env.iter().cloned()).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        let mut child = cmd.spawn().map_err(|e| format!("cannot start `{}`: {e}", s.command))?;
        let stdin = child.stdin.take().ok_or_else(|| "no stdin".to_string())?;
        let out = child.stdout.take().ok_or_else(|| "no stdout".to_string())?;
        let (tx, rx) = channel::<String>();
        std::thread::spawn(move || {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        Ok(Conn { child, stdin, rx, next: 0 })
    }

    fn send(&mut self, v: &Value) -> Result<(), String> {
        let mut s = v.to_string();
        s.push('\n');
        self.stdin.write_all(s.as_bytes()).and_then(|_| self.stdin.flush()).map_err(|e| format!("write failed: {e}"))
    }

    fn request(&mut self, method: &str, params: Value, secs: u64) -> Result<Value, String> {
        self.next += 1;
        let id = self.next;
        self.send(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }))?;
        let end = Instant::now() + Duration::from_secs(secs);
        loop {
            match self.rx.recv_timeout(end.saturating_duration_since(Instant::now())) {
                Ok(line) => {
                    let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
                    if v.get("id").and_then(|x| x.as_u64()) == Some(id) && v.get("method").is_none() {
                        if let Some(e) = v.get("error") {
                            return Err(e.get("message").and_then(|m| m.as_str()).unwrap_or("MCP error").to_string());
                        }
                        return Ok(v.get("result").cloned().unwrap_or(Value::Null));
                    }
                    if v.get("method").is_some() && v.get("id").is_some() {
                        let rid = v.get("id").cloned().unwrap_or(Value::Null);
                        let _ = self.send(&json!({ "jsonrpc": "2.0", "id": rid, "error": { "code": -32601, "message": "not supported" } }));
                    }
                }
                Err(RecvTimeoutError::Timeout) => return Err(format!("{method}: no answer within {secs}s")),
                Err(RecvTimeoutError::Disconnected) => return Err("the server closed the connection".into()),
            }
        }
    }

    fn open(s: &Server) -> Result<Conn, String> {
        let mut c = Conn::start(s)?;
        c.request("initialize", json!({ "protocolVersion": "2024-11-05", "capabilities": {}, "clientInfo": { "name": "kryptx", "version": env!("CARGO_PKG_VERSION") } }), 30)?;
        c.send(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }))?;
        Ok(c)
    }
}

fn clip(s: &str, n: usize) -> String {
    if s.chars().count() <= n { s.to_string() } else { format!("{}…", s.chars().take(n).collect::<String>()) }
}

/// One line per tool: `- server/tool: description | args schema: {...}`; empty when no server is configured.
pub fn tools_text(home: &Path, project: Option<&Path>) -> String {
    let mut out = String::new();
    for s in load_servers(home, project) {
        match Conn::open(&s).and_then(|mut c| c.request("tools/list", json!({}), 30)) {
            Ok(r) => {
                for t in r.get("tools").and_then(|t| t.as_array()).into_iter().flatten() {
                    let name = t.get("name").and_then(|n| n.as_str()).unwrap_or("?");
                    let desc = clip(t.get("description").and_then(|d| d.as_str()).unwrap_or("").replace('\n', " ").as_str(), 200);
                    let schema = t.get("inputSchema").map(|x| clip(&x.to_string(), 400)).unwrap_or_default();
                    out += &format!("- {}/{}: {} | args schema: {}\n", s.name, name, desc, schema);
                }
            }
            Err(e) => out += &format!("! {}: {e}\n", s.name),
        }
    }
    out
}

pub fn call(home: &Path, project: Option<&Path>, server: &str, tool: &str, args_json: &str) -> Result<String, String> {
    let servers = load_servers(home, project);
    let Some(s) = servers.iter().find(|s| s.name == server) else {
        let names: Vec<&str> = servers.iter().map(|s| s.name.as_str()).collect();
        return Err(format!("unknown MCP server {server:?}; configured: {}", if names.is_empty() { "(none)".to_string() } else { names.join(", ") }));
    };
    let args: Value = if args_json.trim().is_empty() { json!({}) } else { serde_json::from_str(args_json).map_err(|e| format!("arguments are not valid JSON: {e}"))? };
    let mut c = Conn::open(s)?;
    let r = c.request("tools/call", json!({ "name": tool, "arguments": args }), 120)?;
    let mut text = String::new();
    for item in r.get("content").and_then(|c| c.as_array()).into_iter().flatten() {
        match item.get("type").and_then(|t| t.as_str()) {
            Some("text") => {
                text += item.get("text").and_then(|t| t.as_str()).unwrap_or("");
                text.push('\n');
            }
            Some(other) => text += &format!("[{other} content omitted]\n"),
            None => {}
        }
    }
    if text.is_empty() {
        text = r.to_string();
    }
    if r.get("isError").and_then(|b| b.as_bool()).unwrap_or(false) {
        text = format!("error: {text}");
    }
    Ok(text.chars().take(12_000).collect())
}
