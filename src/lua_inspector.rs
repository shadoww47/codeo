//! Lua script / bytecode inspector (std only).

use crate::util::*;

pub struct LuaInfo {
    pub kind: String,
    pub version: Option<String>,
    pub obfuscators: Vec<String>,
    pub suspicious: Vec<String>,
    pub entropy: f32,
    pub risk: u8,
    pub lines: Vec<String>,
}

pub fn entropy(d: &[u8]) -> f32 {
    if d.is_empty() {
        return 0.0;
    }
    let mut c = [0usize; 256];
    d.iter().for_each(|&b| c[b as usize] += 1);
    c.iter().filter(|&&n| n > 0).map(|&n| {
        let p = n as f32 / d.len() as f32;
        -p * p.log2()
    }).sum()
}

pub fn bytecode_version(d: &[u8]) -> Option<String> {
    if d.starts_with(b"\x1bLJ") {
        return Some(format!("LuaJIT bytecode (v{})", d.get(3).copied().unwrap_or(0)));
    }
    if d.len() > 5 && d.starts_with(b"\x1bLua") {
        let v = match d[4] { 0x51 => "5.1", 0x52 => "5.2", 0x53 => "5.3", 0x54 => "5.4", _ => "unknown" };
        return Some(format!("Lua {v} bytecode"));
    }
    None
}

const OBF: &[(&str, &str)] = &[
    ("MoonSec", "MoonSec"), ("IronBrew", "IronBrew"), ("Luraph", "Luraph"), ("LPH_", "Luraph"),
    ("Prometheus", "Prometheus"), ("Hercules", "Hercules"), ("PSU|", "PSU"), ("Synapse Xen", "Synapse Xen"),
    ("WeAreDevs", "WeAreDevs"), ("Bytecode Stripped", "bytecode-stripped"), ("ByteCode Obfuscator", "generic VM obfuscator"),
];
const SUS: &[(&str, &str)] = &[
    ("loadstring", "dynamic code (loadstring)"), ("load(", "dynamic code (load)"), ("os.execute", "shell exec (os.execute)"),
    ("io.popen", "shell exec (io.popen)"), ("HttpGet", "downloads code (HttpGet)"), ("http.request", "HTTP request"),
    ("getfenv", "environment tampering (getfenv)"), ("setfenv", "environment tampering (setfenv)"),
    ("debug.", "debug library"), ("require(", "module load"), ("io.open", "file access"), ("os.remove", "file deletion"),
    ("socket", "network sockets"), ("string.reverse", "string reversal (obfuscation)"),
];

pub fn inspect(d: &[u8]) -> LuaInfo {
    let text = String::from_utf8_lossy(d);
    let ver = bytecode_version(d);
    let ent = entropy(d);
    let mut lines = Vec::new();
    let kind = match (&ver, printable_ratio(d)) {
        (Some(_), _) => "compiled bytecode".to_string(),
        (None, r) if r > 0.9 => "Lua source (text)".into(),
        _ if ent > 7.2 => "encrypted / compressed blob".into(),
        _ => "unknown binary".into(),
    };
    let obfuscators: Vec<String> = OBF.iter().filter(|(k, _)| text.contains(k)).map(|(_, n)| n.to_string()).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
    let suspicious: Vec<String> = SUS.iter().filter(|(k, _)| text.contains(k)).map(|(_, n)| n.to_string()).collect();
    let mut risk: i32 = obfuscators.len() as i32 * 25 + suspicious.len() as i32 * 6;
    if ent > 7.2 { risk += 20; }
    let long_line = text.lines().map(|l| l.len()).max().unwrap_or(0);
    if long_line > 2000 { risk += 10; lines.push(format!("very long line ({long_line} chars) - likely minified/packed")); }
    let hex_esc = text.matches("\\x").count() + text.matches("\\1").count();
    if hex_esc > 50 { risk += 10; lines.push(format!("{hex_esc} escape sequences in strings")); }
    if text.matches("string.char").count() > 10 { risk += 10; lines.push("heavy string.char use".into()); }
    lines.insert(0, format!("entropy {ent:.2} bits/byte, {} bytes", d.len()));
    LuaInfo { kind, version: ver, obfuscators, suspicious, entropy: ent, risk: risk.clamp(0, 100) as u8, lines }
}

impl LuaInfo {
    pub fn render(&self) -> String {
        let mut s = format!("Type: {}\n", self.kind);
        if let Some(v) = &self.version { s += &format!("Format: {v}\n"); }
        s += &format!("Risk: {}/100\n", self.risk);
        for l in &self.lines { s += &format!("• {l}\n"); }
        if !self.obfuscators.is_empty() { s += &format!("Obfuscators: {}\n", self.obfuscators.join(", ")); }
        if !self.suspicious.is_empty() { s += &format!("Suspicious APIs: {}\n", self.suspicious.join("; ")); }
        s
    }
}

/// Extract every `.lua`/`.luac` entry from an APK/ZIP. Returns (name, bytes).
pub fn scan_zip_for_lua(path: &std::path::Path) -> Result<Vec<(String, Vec<u8>)>, String> {
    use std::io::Read;
    let f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut z = zip::ZipArchive::new(f).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for i in 0..z.len() {
        let e = z.by_index(i).map_err(|e| e.to_string())?;
        let n = e.name().to_string();
        let l = n.to_lowercase();
        if l.ends_with(".lua") || l.ends_with(".luac") || l.ends_with(".lub") {
            let mut b = Vec::new();
            e.take(8 * 1024 * 1024).read_to_end(&mut b).map_err(|e| e.to_string())?;
            out.push((n, b));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn detects() {
        let i = inspect(b"-- MoonSec V3\nlocal f=loadstring(game:HttpGet('x'))");
        assert!(i.obfuscators.contains(&"MoonSec".to_string()));
        assert!(i.risk > 30);
        assert_eq!(bytecode_version(b"\x1bLua\x51\x00").unwrap(), "Lua 5.1 bytecode");
    }
}
