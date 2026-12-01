//! Kryptx web decoder: tiny, dependency-free, runs in the browser as WebAssembly.
//! Raw C ABI (no wasm-bindgen): `alloc`, `dealloc`, `run`.

pub mod qr;

pub const OP_BASE64: u32 = 0;
pub const OP_HEX: u32 = 1;
pub const OP_UNESCAPE: u32 = 2;
pub const OP_XOR: u32 = 3;
pub const OP_ROT13: u32 = 4;

pub fn base64_decode(s: &str) -> Result<Vec<u8>, String> {
    let (mut out, mut acc, mut bits) = (Vec::new(), 0u32, 0u32);
    for c in s.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' | b' ' | b'\n' | b'\r' | b'\t' => continue,
            _ => return Err(format!("not base64: {:?}", c as char)),
        };
        acc = (acc << 6) | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Ok(out)
}

pub fn hex_decode(s: &str) -> Result<Vec<u8>, String> {
    let d: Vec<u8> = s.bytes().filter(|b| !b.is_ascii_whitespace() && *b != b',').collect();
    let d = if d.starts_with(b"0x") || d.starts_with(b"0X") { d[2..].to_vec() } else { d };
    if d.len() % 2 != 0 {
        return Err("odd number of hex digits".into());
    }
    d.chunks(2)
        .map(|p| u8::from_str_radix(std::str::from_utf8(p).unwrap_or("zz"), 16).map_err(|_| "not hex".to_string()))
        .collect()
}

/// Lua string escapes: \n \t \r \\ \" \' \xHH \ddd \z.
pub fn lua_unescape(s: &str) -> Vec<u8> {
    let b = s.as_bytes();
    let (mut o, mut i) = (Vec::new(), 0);
    while i < b.len() {
        if b[i] != b'\\' || i + 1 >= b.len() {
            o.push(b[i]);
            i += 1;
            continue;
        }
        i += 1;
        match b[i] {
            b'n' => { o.push(b'\n'); i += 1 }
            b't' => { o.push(b'\t'); i += 1 }
            b'r' => { o.push(b'\r'); i += 1 }
            b'a' => { o.push(7); i += 1 }
            b'z' => {
                i += 1;
                while i < b.len() && b[i].is_ascii_whitespace() { i += 1 }
            }
            b'x' if i + 2 < b.len() && b[i + 1].is_ascii_hexdigit() && b[i + 2].is_ascii_hexdigit() => {
                o.push(u8::from_str_radix(&s[i + 1..i + 3], 16).unwrap_or(0));
                i += 3;
            }
            b'0'..=b'9' => {
                let (mut n, mut k) = (0u32, 0);
                while k < 3 && i < b.len() && b[i].is_ascii_digit() {
                    n = n * 10 + (b[i] - b'0') as u32;
                    i += 1;
                    k += 1;
                }
                o.push((n & 255) as u8);
            }
            c => { o.push(c); i += 1 }
        }
    }
    o
}

/// Input: first line = key (text, or 0xHEX), rest = data (hex digits, else raw text).
pub fn xor_repeat(input: &str) -> Result<Vec<u8>, String> {
    let (k, d) = input.split_once('\n').ok_or("first line = key, then data")?;
    let key = if k.starts_with("0x") { hex_decode(k)? } else { k.as_bytes().to_vec() };
    if key.is_empty() {
        return Err("empty key".into());
    }
    let data = hex_decode(d).unwrap_or_else(|_| d.trim_end().as_bytes().to_vec());
    Ok(data.iter().enumerate().map(|(i, x)| x ^ key[i % key.len()]).collect())
}

pub fn rot13(s: &str) -> Vec<u8> {
    s.bytes()
        .map(|c| match c {
            b'a'..=b'z' => (c - b'a' + 13) % 26 + b'a',
            b'A'..=b'Z' => (c - b'A' + 13) % 26 + b'A',
            _ => c,
        })
        .collect()
}

pub fn run_op(op: u32, input: &str) -> Result<Vec<u8>, String> {
    match op {
        OP_BASE64 => base64_decode(input),
        OP_HEX => hex_decode(input),
        OP_UNESCAPE => Ok(lua_unescape(input)),
        OP_XOR => xor_repeat(input),
        OP_ROT13 => Ok(rot13(input)),
        _ => Err("unknown operation".into()),
    }
}

// ---------- C ABI for JavaScript ----------

#[no_mangle]
pub extern "C" fn alloc(n: usize) -> *mut u8 {
    Box::leak(vec![0u8; n].into_boxed_slice()).as_mut_ptr()
}

/// # Safety
/// `p`/`n` must come from `alloc` or `run` (size = returned length + 5).
#[no_mangle]
pub unsafe extern "C" fn dealloc(p: *mut u8, n: usize) {
    drop(Box::from_raw(std::ptr::slice_from_raw_parts_mut(p, n)));
}

/// Returns a buffer: [ok u8][len u32 LE][bytes]. Free with dealloc(ptr, len + 5).
///
/// # Safety
/// `p`/`n` must describe a buffer from `alloc`.
#[no_mangle]
pub unsafe extern "C" fn run(op: u32, p: *const u8, n: usize) -> *mut u8 {
    let s = String::from_utf8_lossy(std::slice::from_raw_parts(p, n)).into_owned();
    let (ok, bytes) = match run_op(op, &s) {
        Ok(v) => (1u8, v),
        Err(e) => (0u8, e.into_bytes()),
    };
    let mut out = Vec::with_capacity(bytes.len() + 5);
    out.push(ok);
    out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(&bytes);
    Box::leak(out.into_boxed_slice()).as_mut_ptr()
}

/// QR code for the text: returns [size u8][size*size bytes 0/1]; size 0 = too long.
///
/// # Safety
/// `p`/`n` must describe a buffer from `alloc`.
#[no_mangle]
pub unsafe extern "C" fn qr_code(p: *const u8, n: usize) -> *mut u8 {
    let s = String::from_utf8_lossy(std::slice::from_raw_parts(p, n)).into_owned();
    let out: Vec<u8> = match qr::encode(&s) {
        Some((size, m)) => std::iter::once(size as u8).chain(m.iter().map(|b| *b as u8)).collect(),
        None => vec![0],
    };
    Box::leak(out.into_boxed_slice()).as_mut_ptr()
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn b64() {
        assert_eq!(base64_decode("SGVsbG8=").unwrap(), b"Hello");
        assert_eq!(base64_decode("SGVsbG8gd29ybGQ").unwrap(), b"Hello world");
        assert!(base64_decode("a$b").is_err());
    }
    #[test]
    fn hex() {
        assert_eq!(hex_decode("48 65 6c,6C 6f").unwrap(), b"Hello");
        assert_eq!(hex_decode("0x4142").unwrap(), b"AB");
        assert!(hex_decode("abc").is_err());
    }
    #[test]
    fn unesc() {
        assert_eq!(lua_unescape("\\72\\101\\x6c\\x6Co\\n\\z   !"), b"Hello\n!");
        assert_eq!(lua_unescape("a\\\\b\\"), b"a\\b\\");
    }
    #[test]
    fn xor() {
        assert_eq!(xor_repeat("K\n0a").unwrap(), vec![0x0a ^ b'K']);
        assert_eq!(xor_repeat("0x0102\n0303").unwrap(), vec![2, 1]);
        assert!(xor_repeat("nokey").is_err());
    }
    #[test]
    fn abi() {
        unsafe {
            let inp = b"SGk=";
            let p = alloc(inp.len());
            std::ptr::copy_nonoverlapping(inp.as_ptr(), p, inp.len());
            let r = run(OP_BASE64, p, inp.len());
            assert_eq!(*r, 1);
            let len = u32::from_le_bytes([*r.add(1), *r.add(2), *r.add(3), *r.add(4)]) as usize;
            assert_eq!(std::slice::from_raw_parts(r.add(5), len), b"Hi");
            dealloc(r, len + 5);
            dealloc(p, inp.len());
        }
    }
    #[test]
    fn rot() {
        assert_eq!(rot13("Hello"), b"Uryyb");
    }
}
