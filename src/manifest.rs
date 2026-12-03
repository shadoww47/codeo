//! Android binary XML (AndroidManifest.xml) -> readable summary: package, SDK, permissions,
//! components and risky flags. std-only; the APK zip access lives in the CLI.

fn u16le(d: &[u8], o: usize) -> Option<usize> {
    Some(u16::from_le_bytes(d.get(o..o.checked_add(2)?)?.try_into().ok()?) as usize)
}
fn u32le(d: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(o..o.checked_add(4)?)?.try_into().ok()?))
}

#[derive(Debug, Clone, Default)]
pub struct Elem {
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub depth: usize,
}

impl Elem {
    pub fn attr(&self, k: &str) -> Option<&str> {
        self.attrs.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str())
    }
}

fn pool(d: &[u8], base: usize) -> Option<Vec<String>> {
    let hdr = u16le(d, base + 2)?;
    let count = (u32le(d, base + 8)? as usize).min(200_000);
    let flags = u32le(d, base + 16)?;
    let start = u32le(d, base + 20)? as usize;
    let utf8 = flags & 0x100 != 0;
    let mut v = Vec::with_capacity(count);
    for i in 0..count {
        let off = u32le(d, base + hdr + i * 4)? as usize;
        let p = base + start + off;
        if utf8 {
            let l1 = *d.get(p)? as usize;
            let n1 = if l1 & 0x80 != 0 { 2 } else { 1 };
            let l2 = *d.get(p + n1)? as usize;
            let (blen, n2) = if l2 & 0x80 != 0 { ((((l2 & 0x7f) << 8) | *d.get(p + n1 + 1)? as usize), 2) } else { (l2, 1) };
            let s = d.get(p + n1 + n2..p + n1 + n2 + blen)?;
            v.push(String::from_utf8_lossy(s).into_owned());
        } else {
            let w = u16le(d, p)?;
            let (len, n) = if w & 0x8000 != 0 { (((w & 0x7fff) << 16) | u16le(d, p + 2)?, 4) } else { (w, 2) };
            let units: Vec<u16> = (0..len).map(|k| u16le(d, p + n + k * 2).map(|u| u as u16)).collect::<Option<_>>()?;
            v.push(String::from_utf16_lossy(&units));
        }
    }
    Some(v)
}

/// Android resource ids of the manifest attributes we care about (used when the name string was stripped).
fn res_name(id: u32) -> Option<&'static str> {
    Some(match id {
        0x0101_0003 => "name",
        0x0101_0001 => "label",
        0x0101_0006 => "permission",
        0x0101_000f => "debuggable",
        0x0101_0010 => "exported",
        0x0101_0018 => "authorities",
        0x0101_001b => "versionName_old",
        0x0101_020c => "minSdkVersion",
        0x0101_021b => "versionCode",
        0x0101_021c => "versionName",
        0x0101_0270 => "targetSdkVersion",
        0x0101_0271 => "maxSdkVersion",
        0x0101_0280 => "allowBackup",
        0x0101_04ec => "usesCleartextTraffic",
        0x0101_0027 => "scheme",
        0x0101_0028 => "host",
        _ => return None,
    })
}

pub fn parse(d: &[u8]) -> Option<Vec<Elem>> {
    if u16le(d, 0)? != 0x0003 {
        return None;
    }
    let total = (u32le(d, 4)? as usize).min(d.len());
    let mut p = u16le(d, 2)?;
    let (mut strings, mut resmap): (Vec<String>, Vec<u32>) = (Vec::new(), Vec::new());
    let mut out: Vec<Elem> = Vec::new();
    let mut depth = 0usize;
    while p + 8 <= total {
        let ty = u16le(d, p)?;
        let size = u32le(d, p + 4)? as usize;
        if size < 8 {
            break;
        }
        match ty {
            0x0001 => strings = pool(d, p)?,
            0x0180 => {
                let n = (size - 8) / 4;
                resmap = (0..n).filter_map(|i| u32le(d, p + 8 + i * 4)).collect();
            }
            0x0102 => {
                let name_i = u32le(d, p + 20)? as usize;
                let attr_start = u16le(d, p + 24)?;
                let attr_size = u16le(d, p + 26)?.max(20);
                let attr_n = u16le(d, p + 28)?.min(200);
                let mut e = Elem { name: strings.get(name_i).cloned().unwrap_or_default(), attrs: vec![], depth };
                for a in 0..attr_n {
                    let ap = p + 16 + attr_start + a * attr_size;
                    let ni = u32le(d, ap + 4)? as usize;
                    let raw = u32le(d, ap + 8)?;
                    let ty = *d.get(ap + 15)?;
                    let data = u32le(d, ap + 16)?;
                    let mut name = strings.get(ni).cloned().unwrap_or_default();
                    if name.is_empty() {
                        if let Some(r) = resmap.get(ni).and_then(|id| res_name(*id)) {
                            name = r.to_string();
                        }
                    }
                    let val = match ty {
                        0x03 => strings.get(if raw != 0xFFFF_FFFF { raw as usize } else { data as usize }).cloned().unwrap_or_default(),
                        0x12 => (data != 0).to_string(),
                        0x10 => (data as i32).to_string(),
                        0x11 => format!("0x{data:x}"),
                        0x01 => format!("@0x{data:x}"),
                        _ => format!("0x{data:x}"),
                    };
                    e.attrs.push((name, val));
                }
                out.push(e);
                depth += 1;
            }
            0x0103 => depth = depth.saturating_sub(1),
            _ => {}
        }
        p += size;
    }
    Some(out)
}

const DANGEROUS: &[&str] = &[
    "READ_SMS", "SEND_SMS", "RECEIVE_SMS", "READ_CONTACTS", "WRITE_CONTACTS", "READ_CALL_LOG", "CALL_PHONE", "RECORD_AUDIO", "CAMERA",
    "ACCESS_FINE_LOCATION", "ACCESS_BACKGROUND_LOCATION", "READ_EXTERNAL_STORAGE", "WRITE_EXTERNAL_STORAGE", "MANAGE_EXTERNAL_STORAGE",
    "SYSTEM_ALERT_WINDOW", "REQUEST_INSTALL_PACKAGES", "BIND_ACCESSIBILITY_SERVICE", "BIND_DEVICE_ADMIN", "QUERY_ALL_PACKAGES", "READ_PHONE_STATE",
    "PACKAGE_USAGE_STATS", "WRITE_SETTINGS", "RECEIVE_BOOT_COMPLETED", "FOREGROUND_SERVICE", "READ_PHONE_NUMBERS", "GET_ACCOUNTS",
];

pub fn summary(els: &[Elem]) -> String {
    let mut s = String::new();
    if let Some(m) = els.iter().find(|e| e.name == "manifest") {
        s += &format!("package: {}\n", m.attr("package").unwrap_or("?"));
        s += &format!("version: {} (code {})\n", m.attr("versionName").unwrap_or("?"), m.attr("versionCode").unwrap_or("?"));
    }
    if let Some(u) = els.iter().find(|e| e.name == "uses-sdk") {
        s += &format!("sdk: min {} · target {}{}\n", u.attr("minSdkVersion").unwrap_or("?"), u.attr("targetSdkVersion").unwrap_or("?"), u.attr("maxSdkVersion").map(|m| format!(" · max {m}")).unwrap_or_default());
    }
    if let Some(a) = els.iter().find(|e| e.name == "application") {
        let mut flags = Vec::new();
        if a.attr("debuggable") == Some("true") {
            flags.push("DEBUGGABLE");
        }
        if a.attr("allowBackup") != Some("false") {
            flags.push("allowBackup (data can be extracted with adb backup)");
        }
        if a.attr("usesCleartextTraffic") == Some("true") {
            flags.push("cleartext HTTP allowed");
        }
        if !flags.is_empty() {
            s += &format!("application flags: {}\n", flags.join(", "));
        }
    }
    let perms: Vec<&str> = els.iter().filter(|e| e.name == "uses-permission" || e.name == "uses-permission-sdk-23").filter_map(|e| e.attr("name")).collect();
    s += &format!("\npermissions ({}):\n", perms.len());
    for p in &perms {
        let short = p.rsplit('.').next().unwrap_or(p);
        let risky = DANGEROUS.contains(&short);
        s += &format!("  {}{p}\n", if risky { "! " } else { "  " });
    }
    for (tag, title) in [("activity", "activities"), ("service", "services"), ("receiver", "receivers"), ("provider", "providers")] {
        let v: Vec<&Elem> = els.iter().filter(|e| e.name == tag).collect();
        if v.is_empty() {
            continue;
        }
        s += &format!("\n{title} ({}):\n", v.len());
        for e in v.iter().take(60) {
            let exp = e.attr("exported") == Some("true");
            s += &format!("  {}{}\n", if exp { "[exported] " } else { "" }, e.attr("name").unwrap_or("?"));
        }
    }
    let schemes: Vec<String> = els.iter().filter(|e| e.name == "data").filter_map(|e| e.attr("scheme").map(|sc| format!("{sc}://{}", e.attr("host").unwrap_or("*")))).collect();
    if !schemes.is_empty() {
        s += &format!("\nURL schemes: {}\n", schemes.join(", "));
    }
    if s.is_empty() {
        s = "(no manifest elements found)".into();
    }
    s
}

#[cfg(test)]
mod t {
    use super::*;
    fn w16(v: &mut Vec<u8>, x: u16) {
        v.extend(x.to_le_bytes());
    }
    fn w32(v: &mut Vec<u8>, x: u32) {
        v.extend(x.to_le_bytes());
    }
    /// Build a tiny UTF-16 binary XML with the given strings and elements.
    fn build(strs: &[&str], elems: &[(usize, Vec<(usize, u8, u32, u32)>)]) -> Vec<u8> {
        // string pool (UTF-16)
        let mut sp = Vec::new();
        let mut offs = Vec::new();
        for s in strs {
            offs.push(sp.len() as u32);
            let u: Vec<u16> = s.encode_utf16().collect();
            w16(&mut sp, u.len() as u16);
            for c in &u {
                w16(&mut sp, *c);
            }
            w16(&mut sp, 0);
        }
        while sp.len() % 4 != 0 {
            sp.push(0);
        }
        let mut pool = Vec::new();
        w16(&mut pool, 1);
        w16(&mut pool, 28);
        w32(&mut pool, (28 + strs.len() * 4 + sp.len()) as u32);
        w32(&mut pool, strs.len() as u32);
        w32(&mut pool, 0);
        w32(&mut pool, 0);
        w32(&mut pool, (28 + strs.len() * 4) as u32);
        w32(&mut pool, 0);
        for o in &offs {
            w32(&mut pool, *o);
        }
        pool.extend(&sp);
        let mut body = pool;
        for (name, attrs) in elems {
            let mut e = Vec::new();
            w16(&mut e, 0x0102);
            w16(&mut e, 16);
            w32(&mut e, (36 + attrs.len() * 20) as u32);
            w32(&mut e, 1);
            w32(&mut e, 0xFFFF_FFFF);
            w32(&mut e, 0xFFFF_FFFF);
            w32(&mut e, *name as u32);
            w16(&mut e, 20);
            w16(&mut e, 20);
            w16(&mut e, attrs.len() as u16);
            w16(&mut e, 0);
            w16(&mut e, 0);
            w16(&mut e, 0);
            for (n, ty, raw, data) in attrs {
                w32(&mut e, 0xFFFF_FFFF);
                w32(&mut e, *n as u32);
                w32(&mut e, *raw);
                w16(&mut e, 8);
                e.push(0);
                e.push(*ty);
                w32(&mut e, *data);
            }
            body.extend(e);
            // matching end element
            let mut en = Vec::new();
            w16(&mut en, 0x0103);
            w16(&mut en, 16);
            w32(&mut en, 24);
            w32(&mut en, 1);
            w32(&mut en, 0xFFFF_FFFF);
            w32(&mut en, 0xFFFF_FFFF);
            w32(&mut en, *name as u32);
            body.extend(en);
        }
        let mut f = Vec::new();
        w16(&mut f, 3);
        w16(&mut f, 8);
        w32(&mut f, (8 + body.len()) as u32);
        f.extend(body);
        f
    }
    #[test]
    fn parses_manifest() {
        let strs = ["manifest", "package", "com.example.app", "uses-permission", "name", "android.permission.READ_SMS", "application", "debuggable", "activity", "exported", ".Main"];
        let els = vec![
            (0, vec![(1, 3, 2, 2)]),
            (3, vec![(4, 3, 5, 5)]),
            (6, vec![(7, 0x12, 0xFFFF_FFFF, 0xFFFF_FFFF)]),
            (8, vec![(4, 3, 10, 10), (9, 0x12, 0xFFFF_FFFF, 0xFFFF_FFFF)]),
        ];
        let d = build(&strs, &els);
        let p = parse(&d).expect("parse");
        assert_eq!(p.len(), 4);
        assert_eq!(p[0].attr("package"), Some("com.example.app"));
        let s = summary(&p);
        assert!(s.contains("package: com.example.app"), "{s}");
        assert!(s.contains("! android.permission.READ_SMS"), "{s}");
        assert!(s.contains("DEBUGGABLE"), "{s}");
        assert!(s.contains("[exported] .Main"), "{s}");
    }
    #[test]
    fn rejects_junk() {
        assert!(parse(b"not xml at all").is_none());
        assert!(parse(&[]).is_none());
    }
}
