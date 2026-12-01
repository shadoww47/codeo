//! DEX class browser: lists classes, access flags, superclass and member counts.
//! Works on a .dex file or on every classes*.dex inside an APK.

#[derive(Debug, Clone, PartialEq)]
pub struct Class {
    pub name: String,
    pub access: u32,
    pub superclass: Option<String>,
    pub fields: u32,
    pub methods: u32,
}

fn u32_at(d: &[u8], off: usize) -> Option<u32> {
    d.get(off..off.checked_add(4)?).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn uleb(d: &[u8], off: &mut usize) -> Option<u32> {
    let (mut r, mut shift) = (0u32, 0);
    loop {
        let b = *d.get(*off)?;
        *off += 1;
        r |= ((b & 0x7F) as u32).checked_shl(shift).unwrap_or(0);
        if b & 0x80 == 0 {
            return Some(r);
        }
        shift += 7;
        if shift > 35 {
            return None;
        }
    }
}

fn read_string(d: &[u8], idx: u32, ids_off: usize) -> Option<String> {
    let data_off = u32_at(d, ids_off + idx as usize * 4)? as usize;
    let mut p = data_off;
    let _utf16_len = uleb(d, &mut p)?;
    let end = d.get(p..)?.iter().position(|b| *b == 0)? + p;
    Some(String::from_utf8_lossy(&d[p..end]).into_owned())
}

/// `Lcom/foo/Bar;` -> `com.foo.Bar`
pub fn dotted(desc: &str) -> String {
    let t = desc.strip_prefix('L').and_then(|s| s.strip_suffix(';')).unwrap_or(desc);
    t.replace('/', ".")
}

pub fn access_words(a: u32) -> String {
    let mut v = Vec::new();
    for (bit, w) in [(0x1, "public"), (0x2, "private"), (0x4, "protected"), (0x10, "final"), (0x200, "interface"), (0x400, "abstract"), (0x2000, "annotation"), (0x4000, "enum")] {
        if a & bit != 0 {
            v.push(w);
        }
    }
    v.join(" ")
}

pub fn parse_classes(d: &[u8]) -> Result<Vec<Class>, String> {
    if d.len() < 0x70 || &d[0..4] != b"dex\n" {
        return Err("not a DEX file".into());
    }
    let str_n = u32_at(d, 0x38).ok_or("bad header")? as usize;
    let str_off = u32_at(d, 0x3C).ok_or("bad header")? as usize;
    let type_n = u32_at(d, 0x40).ok_or("bad header")? as usize;
    let type_off = u32_at(d, 0x44).ok_or("bad header")? as usize;
    let cls_n = u32_at(d, 0x60).ok_or("bad header")? as usize;
    let cls_off = u32_at(d, 0x64).ok_or("bad header")? as usize;
    let type_name = |idx: u32| -> Option<String> {
        if idx as usize >= type_n {
            return None;
        }
        let s = u32_at(d, type_off + idx as usize * 4)?;
        if s as usize >= str_n {
            return None;
        }
        read_string(d, s, str_off)
    };
    let mut out = Vec::new();
    for i in 0..cls_n.min(200_000) {
        let b = cls_off + i * 32;
        let (Some(ci), Some(access), Some(sup), Some(data_off)) = (u32_at(d, b), u32_at(d, b + 4), u32_at(d, b + 8), u32_at(d, b + 24)) else {
            break;
        };
        let name = type_name(ci).unwrap_or_else(|| format!("<type {ci}>"));
        let superclass = if sup == 0xFFFF_FFFF { None } else { type_name(sup) };
        let (mut fields, mut methods) = (0, 0);
        if data_off != 0 {
            let mut p = data_off as usize;
            if let (Some(sf), Some(inf), Some(dm), Some(vm)) = (uleb(d, &mut p), uleb(d, &mut p), uleb(d, &mut p), uleb(d, &mut p)) {
                fields = sf + inf;
                methods = dm + vm;
            }
        }
        out.push(Class { name, access, superclass, fields, methods });
    }
    Ok(out)
}


/// `Ljava/lang/String;` -> `String`, `[I` -> `int[]`, `V` -> `void`.
pub fn type_pretty(d: &str) -> String {
    let dims = d.chars().take_while(|c| *c == '[').count();
    let base = &d[dims..];
    let name = match base {
        "V" => "void".to_string(),
        "Z" => "boolean".into(),
        "B" => "byte".into(),
        "S" => "short".into(),
        "C" => "char".into(),
        "I" => "int".into(),
        "J" => "long".into(),
        "F" => "float".into(),
        "D" => "double".into(),
        _ => {
            let n = dotted(base);
            match n.strip_prefix("java.lang.") {
                Some(r) if !r.contains('.') => r.to_string(),
                _ => n,
            }
        }
    };
    format!("{name}{}", "[]".repeat(dims))
}

fn member_access(a: u32) -> String {
    let mut v = Vec::new();
    for (bit, w) in [(0x1, "public"), (0x2, "private"), (0x4, "protected"), (0x8, "static"), (0x10, "final"), (0x20, "synchronized"), (0x100, "native"), (0x400, "abstract")] {
        if a & bit != 0 {
            v.push(w);
        }
    }
    if v.is_empty() {
        String::new()
    } else {
        v.join(" ") + " "
    }
}

/// Fields and methods (with signatures) of every class whose name contains `needle`.
pub fn members(d: &[u8], needle: &str, max_classes: usize) -> Result<String, String> {
    if d.len() < 0x70 || &d[0..4] != b"dex\n" {
        return Err("not a DEX file".into());
    }
    let h = |o: usize| u32_at(d, o).unwrap_or(0) as usize;
    let (str_off, type_n, type_off) = (h(0x3C), h(0x40), h(0x44));
    let (proto_n, proto_off, field_n, field_off, meth_n, meth_off) = (h(0x48), h(0x4C), h(0x50), h(0x54), h(0x58), h(0x5C));
    let (cls_n, cls_off) = (h(0x60), h(0x64));
    let string = |i: u32| read_string(d, i, str_off).unwrap_or_else(|| "?".into());
    let type_s = |i: usize| -> String {
        if i >= type_n {
            return "?".into();
        }
        u32_at(d, type_off + i * 4).map(string).unwrap_or_else(|| "?".into())
    };
    let u16_at = |o: usize| d.get(o..o + 2).map(|b| u16::from_le_bytes([b[0], b[1]]) as usize);
    let method_sig = |idx: usize| -> String {
        if idx >= meth_n {
            return format!("<method {idx}>");
        }
        let b = meth_off + idx * 8;
        let (Some(proto), Some(name)) = (u16_at(b + 2), u32_at(d, b + 4)) else { return "?".into() };
        let mut ret = "?".to_string();
        let mut params = Vec::new();
        if proto < proto_n {
            let pb = proto_off + proto * 12;
            if let Some(r) = u32_at(d, pb + 4) {
                ret = type_pretty(&type_s(r as usize));
            }
            if let Some(po) = u32_at(d, pb + 8).filter(|o| *o != 0) {
                let po = po as usize;
                for k in 0..u32_at(d, po).unwrap_or(0).min(64) as usize {
                    if let Some(t) = u16_at(po + 4 + k * 2) {
                        params.push(type_pretty(&type_s(t)));
                    }
                }
            }
        }
        format!("{} {}({})", ret, string(name), params.join(", "))
    };
    let field_sig = |idx: usize| -> String {
        if idx >= field_n {
            return format!("<field {idx}>");
        }
        let b = field_off + idx * 8;
        let (Some(ty), Some(name)) = (u16_at(b + 2), u32_at(d, b + 4)) else { return "?".into() };
        format!("{} {}", type_pretty(&type_s(ty)), string(name))
    };
    let want = needle.to_lowercase();
    let mut out = String::new();
    let mut shown = 0;
    for i in 0..cls_n.min(200_000) {
        let b = cls_off + i * 32;
        let (Some(ci), Some(access), Some(data_off)) = (u32_at(d, b), u32_at(d, b + 4), u32_at(d, b + 24)) else { break };
        let cname = dotted(&type_s(ci as usize));
        if !cname.to_lowercase().contains(&want) {
            continue;
        }
        if shown >= max_classes {
            out += "… more classes match, narrow the name\n";
            break;
        }
        shown += 1;
        out += &format!("\n{} class {}\n", access_words(access), cname);
        if data_off == 0 {
            continue;
        }
        let mut p = data_off as usize;
        let (Some(sf), Some(inf), Some(dm), Some(vm)) = (uleb(d, &mut p), uleb(d, &mut p), uleb(d, &mut p), uleb(d, &mut p)) else { continue };
        for (count, is_method, label) in [(sf, false, "static field"), (inf, false, "field"), (dm, true, "direct"), (vm, true, "virtual")] {
            let mut idx = 0u32;
            for _ in 0..count.min(5000) {
                let (Some(diff), Some(acc)) = (uleb(d, &mut p), uleb(d, &mut p)) else { break };
                idx = idx.wrapping_add(diff);
                if is_method {
                    let _code = uleb(d, &mut p);
                    out += &format!("  {}{}   [{}]\n", member_access(acc), method_sig(idx as usize), label);
                } else {
                    out += &format!("  {}{}   [{}]\n", member_access(acc), field_sig(idx as usize), label);
                }
            }
        }
    }
    if shown == 0 {
        out = format!("no class name contains {needle:?}\n");
    }
    Ok(out)
}

fn render(label: &str, classes: &[Class], filter: Option<&str>, max: usize) -> String {
    let f = filter.map(|s| s.to_lowercase());
    let hits: Vec<&Class> = classes.iter().filter(|c| f.as_ref().map_or(true, |f| dotted(&c.name).to_lowercase().contains(f))).collect();
    let mut s = format!("{label}: {} classes{}\n", classes.len(), if f.is_some() { format!(", {} match", hits.len()) } else { String::new() });
    for c in hits.iter().take(max) {
        let kind = if c.access & 0x200 != 0 { "interface" } else if c.access & 0x4000 != 0 { "enum" } else { "class" };
        s += &format!(
            "  {} {}{}  [{} fields, {} methods]\n",
            kind,
            dotted(&c.name),
            c.superclass.as_ref().filter(|x| x.as_str() != "Ljava/lang/Object;").map(|x| format!(" extends {}", dotted(x))).unwrap_or_default(),
            c.fields,
            c.methods
        );
    }
    if hits.len() > max {
        s += &format!("  … +{} more (use --filter to narrow)\n", hits.len() - max);
    }
    s
}

pub fn report(file: &std::path::Path, filter: Option<&str>, max: usize, class: Option<&str>) -> Result<String, String> {
    let data = crate::util::read_file(file)?;
    if data.starts_with(b"PK") {
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(&data[..])).map_err(|e| e.to_string())?;
        let mut s = String::new();
        let names: Vec<String> = (0..z.len()).filter_map(|i| z.by_index(i).ok().map(|f| f.name().to_string())).filter(|n| n.ends_with(".dex") && !n.contains('/')).collect();
        if names.is_empty() {
            return Err("no classes.dex inside this archive".into());
        }
        for n in names {
            let mut buf = Vec::new();
            {
                use std::io::Read;
                let mut f = z.by_name(&n).map_err(|e| e.to_string())?;
                f.read_to_end(&mut buf).map_err(|e| e.to_string())?;
            }
            s += &match class {
                Some(c) => members(&buf, c, 6).map(|m| format!("{n}:\n{m}")).unwrap_or_else(|e| format!("{n}: {e}\n")),
                None => match parse_classes(&buf) {
                    Ok(c) => render(&n, &c, filter, max),
                    Err(e) => format!("{n}: {e}\n"),
                },
            };
        }
        Ok(s)
    } else {
        match class {
            Some(c) => members(&data, c, 6),
            None => Ok(render(&file.display().to_string(), &parse_classes(&data)?, filter, max)),
        }
    }
}

#[cfg(test)]
mod t {
    use super::*;

    /// Builds a tiny valid DEX with the given (class, super) descriptors.
    fn build(classes: &[(&str, Option<&str>)]) -> Vec<u8> {
        let mut strings: Vec<String> = Vec::new();
        let mut idx = |s: &str, v: &mut Vec<String>| -> u32 {
            if let Some(i) = v.iter().position(|x| x == s) {
                return i as u32;
            }
            v.push(s.to_string());
            (v.len() - 1) as u32
        };
        let mut types: Vec<u32> = Vec::new();
        let mut defs: Vec<(u32, u32)> = Vec::new();
        for (c, s) in classes {
            let ci = idx(c, &mut strings);
            types.push(ci);
            let ti = (types.len() - 1) as u32;
            let si = match s {
                Some(s) => {
                    let sidx = idx(s, &mut strings);
                    types.push(sidx);
                    (types.len() - 1) as u32
                }
                None => 0xFFFF_FFFF,
            };
            defs.push((ti, si));
        }
        let str_off = 0x70usize;
        let type_off = str_off + strings.len() * 4;
        let cls_off = type_off + types.len() * 4;
        let data_start = cls_off + defs.len() * 32;
        let mut data = Vec::new();
        let mut offs = Vec::new();
        for s in &strings {
            offs.push((data_start + data.len()) as u32);
            data.push(s.len() as u8);
            data.extend_from_slice(s.as_bytes());
            data.push(0);
        }
        let mut d = vec![0u8; 0x70];
        d[0..8].copy_from_slice(b"dex\n035\0");
        let put = |d: &mut Vec<u8>, off: usize, v: u32| d[off..off + 4].copy_from_slice(&v.to_le_bytes());
        put(&mut d, 0x38, strings.len() as u32);
        put(&mut d, 0x3C, str_off as u32);
        put(&mut d, 0x40, types.len() as u32);
        put(&mut d, 0x44, type_off as u32);
        put(&mut d, 0x60, defs.len() as u32);
        put(&mut d, 0x64, cls_off as u32);
        for o in &offs {
            d.extend_from_slice(&o.to_le_bytes());
        }
        for t in &types {
            d.extend_from_slice(&t.to_le_bytes());
        }
        for (ti, si) in &defs {
            let mut e = vec![0u8; 32];
            e[0..4].copy_from_slice(&ti.to_le_bytes());
            e[4..8].copy_from_slice(&1u32.to_le_bytes()); // public
            e[8..12].copy_from_slice(&si.to_le_bytes());
            d.extend_from_slice(&e);
        }
        d.extend_from_slice(&data);
        d
    }

    #[test]
    fn lists_classes() {
        let d = build(&[("Lcom/app/Main;", Some("Landroid/app/Activity;")), ("Lcom/app/Util;", None)]);
        let c = parse_classes(&d).unwrap();
        assert_eq!(c.len(), 2);
        assert_eq!(dotted(&c[0].name), "com.app.Main");
        assert_eq!(c[0].superclass.as_deref(), Some("Landroid/app/Activity;"));
        assert_eq!(c[1].superclass, None);
        let r = render("x.dex", &c, Some("util"), 10);
        assert!(r.contains("com.app.Util") && !r.contains("com.app.Main"), "{r}");
    }

    #[test]
    fn pretty_types() {
        assert_eq!(type_pretty("Ljava/lang/String;"), "String");
        assert_eq!(type_pretty("[[I"), "int[][]");
        assert_eq!(type_pretty("Lcom/app/Foo;"), "com.app.Foo");
        assert_eq!(type_pretty("V"), "void");
        assert_eq!(type_pretty("[Ljava/util/List;"), "java.util.List[]");
    }

    #[test]
    fn members_handles_classes_without_data() {
        let d = build(&[("Lcom/app/Main;", None)]);
        let m = members(&d, "main", 3).unwrap();
        assert!(m.contains("class com.app.Main"), "{m}");
        assert!(members(&d, "zzz", 3).unwrap().contains("no class"));
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse_classes(b"hello").is_err());
        assert!(parse_classes(&[0u8; 200]).is_err());
        assert_eq!(access_words(0x401), "public abstract");
    }
}
