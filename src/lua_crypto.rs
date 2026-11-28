//! Lua encryption / decryption (std only).
//!
//! Decrypt: single-byte XOR brute force, repeating-key XOR with known-plaintext
//! key recovery, RC4, Base64 / hex layers, with automatic layered peeling.
//! Encrypt: XOR+Base64 or RC4+Base64 wrapped in a self-decrypting Lua 5.1-5.4 loader.

use crate::util::*;

#[derive(Debug, Clone)]
pub struct Candidate {
    pub method: String,
    pub key: String,
    pub score: u32,
    pub data: Vec<u8>,
}

pub fn xor_repeat(data: &[u8], key: &[u8]) -> Vec<u8> {
    if key.is_empty() {
        return data.to_vec();
    }
    data.iter().enumerate().map(|(i, b)| b ^ key[i % key.len()]).collect()
}

pub fn rc4(data: &[u8], key: &[u8]) -> Vec<u8> {
    if key.is_empty() {
        return data.to_vec();
    }
    let mut s: [u8; 256] = core::array::from_fn(|i| i as u8);
    let mut j = 0u8;
    for i in 0..256 {
        j = j.wrapping_add(s[i]).wrapping_add(key[i % key.len()]);
        s.swap(i, j as usize);
    }
    let (mut i, mut j) = (0u8, 0u8);
    data.iter()
        .map(|b| {
            i = i.wrapping_add(1);
            j = j.wrapping_add(s[i as usize]);
            s.swap(i as usize, j as usize);
            b ^ s[s[i as usize].wrapping_add(s[j as usize]) as usize]
        })
        .collect()
}

fn looks_lua(d: &[u8]) -> bool {
    d.starts_with(b"\x1bLua") || d.starts_with(b"\x1bLJ") || (printable_ratio(d) > 0.9 && lua_score(d) >= 4)
}

/// Try every single-byte XOR key, return the best few.
pub fn xor1_bruteforce(data: &[u8]) -> Vec<Candidate> {
    let mut v: Vec<Candidate> = (1..=255u8)
        .map(|k| {
            let d: Vec<u8> = data.iter().map(|b| b ^ k).collect();
            Candidate { method: "xor-1byte".into(), key: format!("0x{k:02X}"), score: lua_score(&d) + (printable_ratio(&d) * 20.0) as u32, data: d }
        })
        .filter(|c| looks_lua(&c.data))
        .collect();
    v.sort_by(|a, b| b.score.cmp(&a.score));
    v.truncate(3);
    v
}

/// Recover a repeating XOR key (len 2..=32) using a known-plaintext crib.
/// Lua source nearly always starts with one of these tokens.
pub fn xor_crib_recover(data: &[u8]) -> Vec<Candidate> {
    let cribs: [&[u8]; 8] = [b"local ", b"--", b"function", b"return ", b"print(", b"if ", b"for ", b"require"];
    let mut out = Vec::new();
    for crib in cribs {
        if data.len() < crib.len() {
            continue;
        }
        let head: Vec<u8> = data.iter().zip(crib).map(|(a, b)| a ^ b).collect();
        for klen in 2..=32usize.min(crib.len().max(2) * 4) {
            // Only usable when the crib covers a full key period.
            if klen > head.len() {
                continue;
            }
            let key = &head[..klen];
            let d = xor_repeat(data, key);
            if looks_lua(&d) {
                out.push(Candidate {
                    method: "xor-repeating(crib)".into(),
                    key: String::from_utf8_lossy(key).chars().map(|c| if c.is_ascii_graphic() { c } else { '.' }).collect::<String>() + &format!(" [hex {}]", hex(key)),
                    score: lua_score(&d) + (printable_ratio(&d) * 20.0) as u32,
                    data: d,
                });
                break;
            }
        }
    }
    out.sort_by(|a, b| b.score.cmp(&a.score));
    out.dedup_by(|a, b| a.data == b.data);
    out.truncate(3);
    out
}

pub fn hex(d: &[u8]) -> String {
    d.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn unhex(s: &str) -> Option<Vec<u8>> {
    let c: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    if c.len() % 2 != 0 || c.is_empty() {
        return None;
    }
    (0..c.len()).step_by(2).map(|i| u8::from_str_radix(&c[i..i + 2], 16).ok()).collect()
}

/// Decrypt with a user supplied key (text or 0xHEX) using the named method.
pub fn decrypt_with_key(data: &[u8], method: &str, key: &str) -> Result<Vec<u8>, String> {
    let k: Vec<u8> = if let Some(h) = key.strip_prefix("0x") { unhex(h).ok_or("bad hex key")? } else { key.as_bytes().to_vec() };
    match method {
        "xor" => Ok(xor_repeat(data, &k)),
        "rc4" => Ok(rc4(data, &k)),
        "xor-b64" => Ok(xor_repeat(&b64_decode(String::from_utf8_lossy(data).trim()).ok_or("not base64")?, &k)),
        "rc4-b64" => Ok(rc4(&b64_decode(String::from_utf8_lossy(data).trim()).ok_or("not base64")?, &k)),
        _ => Err(format!("unknown method '{method}' (xor, rc4, xor-b64, rc4-b64)")),
    }
}

/// Automatic multi-layer peel: base64 / hex layers, then XOR brute force.
/// Returns the trail of steps and the final bytes.
pub fn auto_decrypt(data: &[u8]) -> (Vec<String>, Vec<u8>) {
    let mut cur = data.to_vec();
    let mut trail = Vec::new();
    for layer in 1..=8 {
        if looks_lua(&cur) {
            trail.push(format!("layer {layer}: plaintext Lua reached"));
            break;
        }
        let txt = String::from_utf8_lossy(&cur).trim().to_string();
        if txt.len() >= 16 && txt.bytes().all(|b| b.is_ascii_alphanumeric() || b"+/=_-\r\n".contains(&b)) {
            if let Some(d) = b64_decode(&txt) {
                if !d.is_empty() {
                    trail.push(format!("layer {layer}: base64 → {} bytes", d.len()));
                    cur = d;
                    continue;
                }
            }
        }
        if let Some(d) = unhex(&txt) {
            trail.push(format!("layer {layer}: hex → {} bytes", d.len()));
            cur = d;
            continue;
        }
        let mut c = xor1_bruteforce(&cur);
        c.extend(xor_crib_recover(&cur));
        c.sort_by(|a, b| b.score.cmp(&a.score));
        if let Some(best) = c.into_iter().next() {
            trail.push(format!("layer {layer}: {} key {}", best.method, best.key));
            cur = best.data;
            continue;
        }
        trail.push(format!("layer {layer}: no known scheme matched (try --method/--key or the AI tab)"));
        break;
    }
    (trail, cur)
}

// ---------------------------------------------------------------- encryption

/// Pure-Lua XOR that works on 5.1 (no bit ops), 5.2, 5.3, 5.4 and LuaJIT.
const LUA_XOR_FN: &str = "local function _x(a,b) local r,p=0,1 while a>0 or b>0 do local x,y=a%2,b%2 if x~=y then r=r+p end a=(a-x)/2 b=(b-y)/2 p=p*2 end return r end";
const LUA_B64_FN: &str = "local function _d(s) local t,o={},{} local c='ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/' for i=1,64 do t[c:byte(i)]=i-1 end local a,n=0,0 for i=1,#s do local v=t[s:byte(i)] if v then a=a*64+v n=n+6 if n>=8 then n=n-8 local d=2^n o[#o+1]=string.char(math.floor(a/d)%256) a=a%d end end end return table.concat(o) end";
const LUA_LOAD: &str = "local _l=loadstring or load";

fn lua_escape(s: &str) -> String {
    s.bytes().map(|b| format!("\\{b}")).collect()
}

/// Wrap `src` into a self-decrypting Lua script.
pub fn encrypt_lua(src: &[u8], method: &str, key: &str) -> Result<String, String> {
    if key.is_empty() {
        return Err("key must not be empty".into());
    }
    let kb = key.as_bytes();
    match method {
        "xor" => {
            let blob = b64_encode(&xor_repeat(src, kb));
            Ok(format!(
                "-- Encrypted with Kryptx v1.0 (xor+base64)\n{LUA_XOR_FN}\n{LUA_B64_FN}\n{LUA_LOAD}\nlocal k=\"{}\"\nlocal e=_d(\"{blob}\")\nlocal o={{}}\nfor i=1,#e do o[i]=string.char(_x(e:byte(i),k:byte((i-1)%#k+1))) end\nreturn _l(table.concat(o))()\n",
                lua_escape(key)
            ))
        }
        "rc4" => {
            let blob = b64_encode(&rc4(src, kb));
            Ok(format!(
                "-- Encrypted with Kryptx v1.0 (rc4+base64)\n{LUA_XOR_FN}\n{LUA_B64_FN}\n{LUA_LOAD}\nlocal function _r(d,k) local s={{}} for i=0,255 do s[i]=i end local j=0 for i=0,255 do j=(j+s[i]+k:byte(i%#k+1))%256 s[i],s[j]=s[j],s[i] end local i,o=0,{{}} j=0 for n=1,#d do i=(i+1)%256 j=(j+s[i])%256 s[i],s[j]=s[j],s[i] o[n]=string.char(_x(d:byte(n),s[(s[i]+s[j])%256])) end return table.concat(o) end\nreturn _l(_r(_d(\"{blob}\"),\"{}\"))()\n",
                lua_escape(key)
            ))
        }
        _ => Err(format!("unknown method '{method}' (xor, rc4)")),
    }
}

#[cfg(test)]
mod t {
    use super::*;
    const SRC: &[u8] = b"local x = 1\nfunction hi() print('hello') return x end\nreturn hi()\n";
    #[test]
    fn xor1() {
        let enc: Vec<u8> = SRC.iter().map(|b| b ^ 0x5A).collect();
        assert_eq!(xor1_bruteforce(&enc)[0].data, SRC);
    }
    #[test]
    fn crib() {
        let enc = xor_repeat(SRC, b"K3y!");
        assert_eq!(xor_crib_recover(&enc)[0].data, SRC);
    }
    #[test]
    fn rc4_sym() {
        assert_eq!(rc4(&rc4(SRC, b"secret"), b"secret"), SRC);
    }
    #[test]
    fn auto_layers() {
        let enc = b64_encode(&xor_repeat(SRC, &[0x37]));
        let (_, out) = auto_decrypt(enc.as_bytes());
        assert_eq!(out, SRC);
    }
    #[test]
    fn encrypt_emits_loader() {
        let s = encrypt_lua(SRC, "xor", "k").unwrap();
        assert!(s.contains("loadstring or load") && s.contains("_d(\""));
    }
}
