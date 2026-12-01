//! Tiny hex editor helpers: parse hex text and patch bytes in place.

/// "48 65 6c 6c 6f", "0x48,0x65", "4865" -> bytes.
pub fn parse_hex(s: &str) -> Result<Vec<u8>, String> {
    let cleaned: String = s
        .split(|c: char| c.is_whitespace() || c == ',')
        .map(|t| t.trim_start_matches("0x").trim_start_matches("0X"))
        .collect();
    if cleaned.is_empty() {
        return Err("no hex digits".into());
    }
    if cleaned.len() % 2 != 0 {
        return Err("odd number of hex digits".into());
    }
    (0..cleaned.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&cleaned[i..i + 2], 16).map_err(|_| format!("not hex: {}", &cleaned[i..i + 2])))
        .collect()
}

/// Overwrite `patch` at `offset` (the file never grows).
pub fn patch(data: &mut [u8], offset: usize, patch: &[u8]) -> Result<(), String> {
    let end = offset.checked_add(patch.len()).ok_or("offset overflow")?;
    if end > data.len() {
        return Err(format!("patch ends at 0x{end:X} but the file is only 0x{:X} bytes", data.len()));
    }
    data[offset..end].copy_from_slice(patch);
    Ok(())
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn parse() {
        assert_eq!(parse_hex("48 65,0x6c 6C").unwrap(), b"Hell");
        assert_eq!(parse_hex("4865").unwrap(), b"He");
        assert!(parse_hex("abc").is_err());
        assert!(parse_hex("zz").is_err());
        assert!(parse_hex("").is_err());
    }
    #[test]
    fn patching() {
        let mut d = vec![0u8; 8];
        patch(&mut d, 2, &[1, 2]).unwrap();
        assert_eq!(d, [0, 0, 1, 2, 0, 0, 0, 0]);
        assert!(patch(&mut d, 7, &[1, 2]).is_err());
    }
}
