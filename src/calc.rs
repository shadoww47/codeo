//! Manual tools page (no AI): Base64, hex, XOR, RC4, string.char, URL decode, reverse, stats (std only).

use crate::{deobf, lua_crypto, util};

pub const OPS: &[(&str, &str)] = &[
    ("b64enc", "Base64 encode"),
    ("b64dec", "Base64 decode"),
    ("hexenc", "Hex encode"),
    ("hexdec", "Hex decode"),
    ("xor", "XOR with key"),
    ("rc4", "RC4 with key"),
    ("schar", "string.char / \\ddd decode"),
    ("urldec", "URL decode"),
    ("rev", "Reverse"),
    ("stats", "Length + entropy"),
];

fn show(b: &[u8]) -> String {
    if util::printable_ratio(b) > 0.9 {
        String::from_utf8_lossy(b).into_owned()
    } else {
        format!("(binary, {} bytes)\nhex: {}", b.len(), lua_crypto::hex(b))
    }
}

fn key_bytes(key: &str) -> Vec<u8> {
    match key.strip_prefix("0x") {
        Some(h) => lua_crypto::unhex(h).unwrap_or_default(),
        None => key.as_bytes().to_vec(),
    }
}

pub fn run(op: &str, input: &str, key: &str, hex_in: bool) -> String {
    let data: Vec<u8> = if hex_in {
        match lua_crypto::unhex(input) {
            Some(d) => d,
            None => return "! input is not valid hex".into(),
        }
    } else {
        input.as_bytes().to_vec()
    };
    match op {
        "b64enc" => util::b64_encode(&data),
        "b64dec" => match util::b64_decode(input.trim()) {
            Some(d) => show(&d),
            None => "! not valid Base64".into(),
        },
        "hexenc" => lua_crypto::hex(&data),
        "hexdec" => match lua_crypto::unhex(input) {
            Some(d) => show(&d),
            None => "! not valid hex".into(),
        },
        "xor" | "rc4" => {
            let k = key_bytes(key);
            if k.is_empty() {
                return "! enter a key (text or 0xHEX)".into();
            }
            show(&if op == "xor" { lua_crypto::xor_repeat(&data, &k) } else { lua_crypto::rc4(&data, &k) })
        }
        "schar" => {
            let t = input.trim();
            let wrapped = if t.contains("string.char") { t.to_string() } else { format!("string.char({t})") };
            let (a, _) = deobf::fold_string_char(&wrapped);
            let (b, _) = deobf::decode_escapes(&a);
            b
        }
        "urldec" => {
            let b = input.as_bytes();
            let mut out = Vec::new();
            let mut i = 0;
            while i < b.len() {
                if b[i] == b'%' && i + 2 < b.len() {
                    if let Some(v) = std::str::from_utf8(&b[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok()) {
                        out.push(v);
                        i += 3;
                        continue;
                    }
                }
                out.push(if b[i] == b'+' { b' ' } else { b[i] });
                i += 1;
            }
            show(&out)
        }
        "rev" => input.chars().rev().collect(),
        "stats" => format!("{} bytes · entropy {:.2} bits/byte · printable {:.0}%", data.len(), util::entropy(&data), util::printable_ratio(&data) * 100.0),
        _ => "! unknown operation".into(),
    }
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn ops() {
        assert_eq!(run("b64enc", "hello", "", false), "aGVsbG8=");
        assert_eq!(run("b64dec", "aGVsbG8=", "", false), "hello");
        assert_eq!(run("hexenc", "AB", "", false), "4142");
        assert_eq!(run("schar", "72,105", "", false), "\"Hi\"");
        assert_eq!(run("urldec", "a%20b+c", "", false), "a b c");
        let x = run("xor", "secret", "k", false);
        assert!(x.contains("hex:") || !x.is_empty());
        assert_eq!(run("xor", "4142", "0x01", true), "@C"); // 0x41^1=0x40 '@', 0x42^1=0x43 'C'
        assert!(run("xor", "a", "", false).starts_with('!'));
    }
}
