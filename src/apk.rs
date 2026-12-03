//! APK / DEX / AXML analysis (parsers are std-only; zip access at the bottom).

fn u16le(d: &[u8], o: usize) -> Option<usize> {
    Some(u16::from_le_bytes(d.get(o..o.checked_add(2)?)?.try_into().ok()?) as usize)
}
fn u32le(d: &[u8], o: usize) -> Option<usize> {
    Some(u32::from_le_bytes(d.get(o..o.checked_add(4)?)?.try_into().ok()?) as usize)
}

/// Strings of an Android binary XML file (AndroidManifest.xml): package, permissions, class names.
pub fn axml_strings(d: &[u8]) -> Vec<String> {
    axml_inner(d).unwrap_or_default()
}

fn axml_inner(d: &[u8]) -> Option<Vec<String>> {
    let base = 8usize;
    if u16le(d, base)? != 0x0001 {
        return None;
    }
    let hdr = u16le(d, base + 2)?;
    let count = u32le(d, base + 8)?.min(100_000);
    let utf8 = u32le(d, base + 16)? & 0x100 != 0;
    let sstart = u32le(d, base + 20)?;
    let mut v = Vec::new();
    for i in 0..count {
        let off = u32le(d, base + hdr + i * 4)?;
        let p = base + sstart + off;
        if utf8 {
            let (_, n1) = len8(d, p)?;
            let (blen, n2) = len8(d, p + n1)?;
            let s = d.get(p + n1 + n2..p + n1 + n2 + blen)?;
            v.push(String::from_utf8_lossy(s).into_owned());
        } else {
            let (len, n) = len16(d, p)?;
            let units: Vec<u16> = (0..len).map(|k| u16le(d, p + n + k * 2).map(|u| u as u16)).collect::<Option<_>>()?;
            v.push(String::from_utf16_lossy(&units));
        }
    }
    Some(v)
}

fn len8(d: &[u8], p: usize) -> Option<(usize, usize)> {
    let b = *d.get(p)? as usize;
    if b & 0x80 != 0 { Some((((b & 0x7f) << 8) | *d.get(p + 1)? as usize, 2)) } else { Some((b, 1)) }
}
fn len16(d: &[u8], p: usize) -> Option<(usize, usize)> {
    let w = u16le(d, p)?;
    if w & 0x8000 != 0 { Some((((w & 0x7fff) << 16) | u16le(d, p + 2)?, 4)) } else { Some((w, 2)) }
}

/// All string_ids of a DEX file (capped).
pub fn dex_strings(d: &[u8], cap: usize) -> Vec<String> {
    let go = || -> Option<Vec<String>> {
        if !d.starts_with(b"dex\n") {
            return None;
        }
        let (n, off) = (u32le(d, 0x38)?, u32le(d, 0x3c)?);
        let mut out = Vec::new();
        for i in 0..n.min(cap) {
            let mut p = u32le(d, off + i * 4)?;
            while *d.get(p)? & 0x80 != 0 {
                p += 1; // skip ULEB128 utf16 length
            }
            p += 1;
            let end = d.get(p..)?.iter().position(|&b| b == 0)?.min(4000);
            out.push(String::from_utf8_lossy(&d[p..p + end]).into_owned());
        }
        Some(out)
    };
    go().unwrap_or_default()
}

#[derive(Default, Debug)]
pub struct Findings {
    pub urls: Vec<String>,
    pub secrets: Vec<String>,
    pub risky: Vec<&'static str>,
    pub permissions: Vec<String>,
}

const RISKY: &[(&str, &str)] = &[
    ("DexClassLoader", "dynamic dex loading"),
    ("Ljava/lang/Runtime;", "Runtime.exec (shell)"),
    ("ProcessBuilder", "process execution"),
    ("/system/bin/su", "root / su"),
    ("frida", "frida detection/use"),
    ("xposed", "Xposed"),
    ("SmsManager", "SMS access"),
    ("AccessibilityService", "accessibility service"),
    ("addJavascriptInterface", "WebView JS bridge"),
    ("javax/crypto/Cipher", "crypto (Cipher)"),
    ("System;->loadLibrary", "native library load"),
    ("getDeviceId", "device identifier"),
];

pub fn classify(strings: &[String]) -> Findings {
    let mut f = Findings::default();
    for s in strings {
        if let Some(i) = s.find("http://").or_else(|| s.find("https://")) {
            let u: String = s[i..].chars().take_while(|c| !c.is_whitespace() && *c != '"' && *c != '\'').collect();
            if u.len() > 10 && !f.urls.contains(&u) && f.urls.len() < 80 {
                f.urls.push(u);
            }
        }
        if s.contains("permission.") && s.starts_with("android.") || s.starts_with("com.android.") && s.contains(".permission.") {
            if !f.permissions.contains(s) {
                f.permissions.push(s.clone());
            }
        }
        let b = s.as_bytes();
        let aws = s.find("AKIA").map_or(false, |i| b.get(i..i + 20).map_or(false, |t| t.iter().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())));
        let google = s.find("AIza").map_or(false, |i| b.get(i..i + 39).map_or(false, |t| t.iter().all(|c| c.is_ascii_alphanumeric() || *c == b'-' || *c == b'_')));
        let kw = {
            let l = s.to_lowercase();
            s.len() < 200 && ["api_key", "apikey", "client_secret", "secret=", "password=", "passwd=", "token="].iter().any(|k| l.contains(k))
        };
        let label = if aws { Some("AWS access key") } else if google { Some("Google API key") } else if s.contains("-----BEGIN") && s.contains("PRIVATE KEY") { Some("private key") } else if kw { Some("credential keyword") } else { None };
        if let Some(l) = label {
            let line = format!("[{l}] {}", crate::util::short(s, 100));
            if !f.secrets.contains(&line) && f.secrets.len() < 60 {
                f.secrets.push(line);
            }
        }
    }
    for (needle, label) in RISKY {
        if strings.iter().any(|s| s.contains(needle)) {
            f.risky.push(label);
        }
    }
    f
}

pub fn render_findings(f: &Findings, with_perms: bool) -> String {
    let mut s = String::new();
    if with_perms && !f.permissions.is_empty() {
        s += &format!("Permissions ({}):\n", f.permissions.len());
        for p in &f.permissions {
            s += &format!("  {p}\n");
        }
    }
    if !f.risky.is_empty() {
        s += &format!("Risky APIs: {}\n", f.risky.join(", "));
    }
    if !f.secrets.is_empty() {
        s += "Possible secrets:\n";
        for x in f.secrets.iter().take(20) {
            s += &format!("  {x}\n");
        }
    }
    if !f.urls.is_empty() {
        s += &format!("URLs ({}):\n", f.urls.len());
        for u in f.urls.iter().take(25) {
            s += &format!("  {u}\n");
        }
    }
    s
}

pub fn dex_report(d: &[u8]) -> String {
    let st = dex_strings(d, 300_000);
    format!("DEX: {} strings\n{}", st.len(), render_findings(&classify(&st), false))
}

// ==== ZIP REPORT (needs the `zip` crate) ====
pub fn report(path: &std::path::Path) -> Result<String, String> {
    use std::io::Read;
    let mut z = zip::ZipArchive::new(std::fs::File::open(path).map_err(|e| e.to_string())?).map_err(|e| format!("not a zip/apk: {e}"))?;
    let mut rep = format!("Archive: {} entries\n", z.len());
    let (mut dex, mut libs, mut signs) = (Vec::new(), Vec::new(), Vec::new());
    let mut all = Vec::new();
    for i in 0..z.len() {
        let e = z.by_index(i).map_err(|e| e.to_string())?;
        let n = e.name().to_string();
        if n.ends_with(".dex") && !n.contains('/') {
            dex.push((n.clone(), e.size()));
        } else if n.starts_with("lib/") && n.ends_with(".so") {
            libs.push(n.clone());
        } else if n.starts_with("META-INF/") && (n.ends_with(".RSA") || n.ends_with(".DSA") || n.ends_with(".EC")) {
            signs.push(n.clone());
        }
        all.push(n);
    }
    if let Ok(mut m) = z.by_name("AndroidManifest.xml") {
        let mut b = Vec::new();
        m.by_ref().take(8 << 20).read_to_end(&mut b).ok();
        let st = axml_strings(&b);
        let pkg = st.iter().find(|s| s.matches('.').count() >= 2 && !s.starts_with("android.") && !s.contains('/') && !s.contains(' ') && !s.starts_with("http"));
        rep += &format!("Package: {}\n", pkg.map_or("?", |p| p.as_str()));
        let f = classify(&st);
        rep += &render_findings(&Findings { urls: vec![], secrets: vec![], risky: vec![], permissions: f.permissions }, true);
        let comps: Vec<&String> = st.iter().filter(|s| s.ends_with("Activity") || s.ends_with("Service") || s.ends_with("Receiver") || s.ends_with("Provider")).take(15).collect();
        if !comps.is_empty() {
            rep += "Components:\n";
            for c in comps {
                rep += &format!("  {c}\n");
            }
        }
    } else {
        rep += "(no AndroidManifest.xml - not an APK?)\n";
    }
    rep += &format!("DEX files: {}\n", dex.iter().map(|(n, s)| format!("{n} ({} KB)", s / 1024)).collect::<Vec<_>>().join(", "));
    if !libs.is_empty() {
        rep += &format!("Native libs ({}): {}\n", libs.len(), libs.iter().take(10).cloned().collect::<Vec<_>>().join(", "));
    }
    rep += &format!("Signature files: {}\n", if signs.is_empty() { "none (unsigned?)".into() } else { signs.join(", ") });
    for (n, _) in dex.iter().take(6) {
        let mut b = Vec::new();
        z.by_name(n).map_err(|e| e.to_string())?.take(40 << 20).read_to_end(&mut b).ok();
        rep += &format!("\n▸ {n}\n{}", dex_report(&b));
    }
    drop(z);
    if let Ok(lua) = crate::lua_inspector::scan_zip_for_lua(path) {
        if !lua.is_empty() {
            rep += &format!("\nEmbedded Lua ({} files):\n", lua.len());
            for (n, d) in lua.iter().take(30) {
                let i = crate::lua_inspector::inspect(d);
                rep += &format!("  {n}  [{} · risk {}{}]\n", i.kind, i.risk, if i.obfuscators.is_empty() { String::new() } else { format!(" · {}", i.obfuscators.join("/")) });
            }
            rep += "Tip: extract a file and run /deobf on it.\n";
        }
    }
    Ok(rep)
}

#[cfg(test)]
mod t {
    use super::*;

    fn synthetic_dex(strs: &[&str]) -> Vec<u8> {
        let mut d = vec![0u8; 0x70];
        d[..4].copy_from_slice(b"dex\n");
        let off = 0x70usize;
        d[0x38..0x3c].copy_from_slice(&(strs.len() as u32).to_le_bytes());
        d[0x3c..0x40].copy_from_slice(&(off as u32).to_le_bytes());
        let mut data = Vec::new();
        let mut ids = Vec::new();
        let data_start = off + strs.len() * 4;
        for s in strs {
            ids.extend_from_slice(&((data_start + data.len()) as u32).to_le_bytes());
            data.push(s.len() as u8);
            data.extend_from_slice(s.as_bytes());
            data.push(0);
        }
        d.extend(ids);
        d.extend(data);
        d
    }

    #[test]
    fn dex_roundtrip_and_findings() {
        let d = synthetic_dex(&["Ldalvik/system/DexClassLoader;", "https://evil.example.com/x", "AKIAABCDEFGHIJKLMNOP", "hello"]);
        let st = dex_strings(&d, 100);
        assert_eq!(st.len(), 4);
        let f = classify(&st);
        assert!(f.risky.contains(&"dynamic dex loading"));
        assert_eq!(f.urls[0], "https://evil.example.com/x");
        assert!(f.secrets[0].starts_with("[AWS access key]"));
    }

    #[test]
    fn axml_utf16_pool() {
        // header(8) + string pool chunk with 2 UTF-16 strings
        let strs = ["com.demo.app", "android.permission.INTERNET"];
        let mut pool_data = Vec::new();
        let mut offs = Vec::new();
        for s in strs {
            offs.push(pool_data.len() as u32);
            pool_data.extend_from_slice(&(s.len() as u16).to_le_bytes());
            for u in s.encode_utf16() {
                pool_data.extend_from_slice(&u.to_le_bytes());
            }
            pool_data.extend_from_slice(&[0, 0]);
        }
        let hdr = 28u16;
        let sstart = hdr as u32 + 4 * strs.len() as u32;
        let mut c = Vec::new();
        c.extend_from_slice(&1u16.to_le_bytes());
        c.extend_from_slice(&hdr.to_le_bytes());
        c.extend_from_slice(&((sstart as usize + pool_data.len()) as u32).to_le_bytes());
        c.extend_from_slice(&(strs.len() as u32).to_le_bytes());
        c.extend_from_slice(&0u32.to_le_bytes());
        c.extend_from_slice(&0u32.to_le_bytes()); // flags: UTF-16
        c.extend_from_slice(&sstart.to_le_bytes());
        c.extend_from_slice(&0u32.to_le_bytes());
        for o in offs {
            c.extend_from_slice(&o.to_le_bytes());
        }
        c.extend(pool_data);
        let mut file = vec![3, 0, 8, 0, 0, 0, 0, 0];
        file.extend(c);
        assert_eq!(axml_strings(&file), vec!["com.demo.app", "android.permission.INTERNET"]);
        assert_eq!(classify(&axml_strings(&file)).permissions.len(), 1);
    }
}
