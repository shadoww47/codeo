//! Minimal QR Code encoder: byte mode, error correction L, versions 1-6 (up to 134 bytes).
//! Std-only so it compiles to WebAssembly with no dependencies.

const TOTAL: [usize; 6] = [26, 44, 70, 100, 134, 172];
const EC: [usize; 6] = [7, 10, 15, 20, 26, 18];
const BLOCKS: [usize; 6] = [1, 1, 1, 1, 1, 2];
const ALIGN: [usize; 6] = [0, 18, 22, 26, 30, 34];

fn rs_generator(n: usize) -> Vec<u8> {
    let mut g = vec![1u8];
    let mut root = 1u8;
    for _ in 0..n {
        let mut next = vec![0u8; g.len() + 1];
        for (i, &c) in g.iter().enumerate() {
            next[i] ^= c;
            next[i + 1] ^= gmul(c, root);
        }
        g = next;
        root = gmul(root, 2);
    }
    g
}

fn gmul(a: u8, b: u8) -> u8 {
    let (mut r, mut a, mut b) = (0u16, a as u16, b);
    while b > 0 {
        if b & 1 == 1 {
            r ^= a;
        }
        a <<= 1;
        if a & 0x100 != 0 {
            a ^= 0x11D;
        }
        b >>= 1;
    }
    r as u8
}

fn rs_remainder(data: &[u8], n: usize) -> Vec<u8> {
    let g = rs_generator(n);
    let mut rem = vec![0u8; n];
    for &d in data {
        let f = d ^ rem[0];
        rem.remove(0);
        rem.push(0);
        for i in 0..n {
            rem[i] ^= gmul(g[i + 1], f);
        }
    }
    rem
}

struct Grid {
    n: usize,
    m: Vec<bool>,
    f: Vec<bool>, // function module?
}

impl Grid {
    fn set(&mut self, x: usize, y: usize, v: bool) {
        self.m[y * self.n + x] = v;
        self.f[y * self.n + x] = true;
    }
    fn get(&self, x: usize, y: usize) -> bool {
        self.m[y * self.n + x]
    }
}

fn finder(g: &mut Grid, cx: i32, cy: i32) {
    for dy in -4..=4i32 {
        for dx in -4..=4i32 {
            let (x, y) = (cx + dx, cy + dy);
            if x < 0 || y < 0 || x >= g.n as i32 || y >= g.n as i32 {
                continue;
            }
            let d = dx.abs().max(dy.abs());
            g.set(x as usize, y as usize, d != 2 && d != 4);
        }
    }
}

fn format_bits(mask: usize) -> u32 {
    let data = (1u32 << 3) | mask as u32; // ECC L = 01
    let mut rem = data;
    for _ in 0..10 {
        rem = (rem << 1) ^ ((rem >> 9) * 0x537);
    }
    ((data << 10) | rem) ^ 0x5412
}

fn draw_format(g: &mut Grid, mask: usize) {
    let b = format_bits(mask);
    let bit = |i: usize| (b >> i) & 1 == 1;
    let n = g.n;
    for i in 0..=5 {
        g.set(8, i, bit(i));
    }
    g.set(8, 7, bit(6));
    g.set(8, 8, bit(7));
    g.set(7, 8, bit(8));
    for i in 9..15 {
        g.set(14 - i, 8, bit(i));
    }
    for i in 0..8 {
        g.set(n - 1 - i, 8, bit(i));
    }
    for i in 8..15 {
        g.set(8, n - 15 + i, bit(i));
    }
    g.set(8, n - 8, true);
}

fn masked(x: usize, y: usize, mask: usize) -> bool {
    match mask {
        0 => (x + y) % 2 == 0,
        1 => y % 2 == 0,
        2 => x % 3 == 0,
        3 => (x + y) % 3 == 0,
        4 => (x / 3 + y / 2) % 2 == 0,
        5 => x * y % 2 + x * y % 3 == 0,
        6 => (x * y % 2 + x * y % 3) % 2 == 0,
        _ => ((x + y) % 2 + x * y % 3) % 2 == 0,
    }
}

fn penalty(g: &Grid) -> u32 {
    let n = g.n;
    let mut p = 0;
    for pass in 0..2 {
        for a in 0..n {
            let line: Vec<bool> = (0..n).map(|b| if pass == 0 { g.get(b, a) } else { g.get(a, b) }).collect();
            let mut run = 1;
            for i in 1..n {
                if line[i] == line[i - 1] {
                    run += 1;
                    if run == 5 {
                        p += 3;
                    } else if run > 5 {
                        p += 1;
                    }
                } else {
                    run = 1;
                }
            }
            let pat = [true, false, true, true, true, false, true];
            for i in 0..n.saturating_sub(6) {
                if line[i..i + 7] == pat {
                    let before = i >= 4 && line[i - 4..i].iter().all(|v| !*v);
                    let after = i + 11 <= n && line[i + 7..i + 11].iter().all(|v| !*v);
                    if before || after {
                        p += 40;
                    }
                }
            }
        }
    }
    for y in 0..n - 1 {
        for x in 0..n - 1 {
            let c = g.get(x, y);
            if c == g.get(x + 1, y) && c == g.get(x, y + 1) && c == g.get(x + 1, y + 1) {
                p += 3;
            }
        }
    }
    let dark = g.m.iter().filter(|v| **v).count() as i64;
    let total = (n * n) as i64;
    let k = ((dark * 20 - total * 10).abs() + total - 1) / total - 1;
    p + (k.max(0) as u32) * 10
}

/// Returns (size, modules row-major) or None when the text is too long.
pub fn encode(text: &str) -> Option<(usize, Vec<bool>)> {
    let bytes = text.as_bytes();
    let ver = (0..6).find(|&v| TOTAL[v] - EC[v] * BLOCKS[v] >= bytes.len() + 2)?;
    let data_cw = TOTAL[ver] - EC[ver] * BLOCKS[ver];

    // bit stream
    let mut bits: Vec<bool> = Vec::new();
    let mut push = |v: u32, n: usize| {
        for i in (0..n).rev() {
            bits.push((v >> i) & 1 == 1);
        }
    };
    push(0b0100, 4);
    push(bytes.len() as u32, 8);
    for &b in bytes {
        push(b as u32, 8);
    }
    let cap = data_cw * 8;
    let t = (cap - bits.len()).min(4);
    for _ in 0..t {
        bits.push(false);
    }
    while bits.len() % 8 != 0 {
        bits.push(false);
    }
    let mut data: Vec<u8> = bits.chunks(8).map(|c| c.iter().fold(0u8, |a, b| (a << 1) | *b as u8)).collect();
    let mut pad = 0xECu8;
    while data.len() < data_cw {
        data.push(pad);
        pad = if pad == 0xEC { 0x11 } else { 0xEC };
    }

    // blocks + error correction, interleaved
    let per = data_cw / BLOCKS[ver];
    let blocks: Vec<&[u8]> = data.chunks(per).collect();
    let ecs: Vec<Vec<u8>> = blocks.iter().map(|b| rs_remainder(b, EC[ver])).collect();
    let mut codewords = Vec::new();
    for i in 0..per {
        for b in &blocks {
            codewords.push(b[i]);
        }
    }
    for i in 0..EC[ver] {
        for e in &ecs {
            codewords.push(e[i]);
        }
    }

    let n = 17 + 4 * (ver + 1);
    let mut g = Grid { n, m: vec![false; n * n], f: vec![false; n * n] };
    finder(&mut g, 3, 3);
    finder(&mut g, n as i32 - 4, 3);
    finder(&mut g, 3, n as i32 - 4);
    for i in 8..n - 8 {
        g.set(i, 6, i % 2 == 0);
        g.set(6, i, i % 2 == 0);
    }
    if ver > 0 {
        let c = ALIGN[ver] as i32;
        for dy in -2..=2i32 {
            for dx in -2..=2i32 {
                g.set((c + dx) as usize, (c + dy) as usize, dx.abs().max(dy.abs()) != 1);
            }
        }
    }
    draw_format(&mut g, 0);

    // place data bits (zigzag, right to left, skipping column 6)
    let mut bit_i = 0;
    let total_bits = codewords.len() * 8;
    let mut x = n as i32 - 1;
    let mut up = true;
    while x > 0 {
        if x == 6 {
            x -= 1;
        }
        for k in 0..n {
            let y = if up { n - 1 - k } else { k };
            for dx in 0..2 {
                let xx = (x - dx) as usize;
                if !g.f[y * n + xx] {
                    let v = bit_i < total_bits && (codewords[bit_i / 8] >> (7 - bit_i % 8)) & 1 == 1;
                    g.m[y * n + xx] = v;
                    bit_i += 1;
                }
            }
        }
        up = !up;
        x -= 2;
    }

    // choose best mask
    let mut best: Option<(u32, Grid)> = None;
    for mask in 0..8 {
        let mut t = Grid { n, m: g.m.clone(), f: g.f.clone() };
        for y in 0..n {
            for x in 0..n {
                if !g.f[y * n + x] && masked(x, y, mask) {
                    t.m[y * n + x] = !t.m[y * n + x];
                }
            }
        }
        draw_format(&mut t, mask);
        let p = penalty(&t);
        if best.as_ref().map_or(true, |(bp, _)| p < *bp) {
            best = Some((p, t));
        }
    }
    best.map(|(_, g)| (n, g.m))
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn sizes() {
        assert_eq!(encode("hi").unwrap().0, 21);
        assert_eq!(encode("https://github.com/reyanshraw/kryptx/releases/latest").unwrap().0, 29);
        assert!(encode(&"x".repeat(200)).is_none());
    }
    #[test]
    fn dump() {
        // writes the matrix as text for an external decoder check
        let (n, m) = encode("https://github.com/reyanshraw/kryptx/releases/latest").unwrap();
        let s: String = (0..n).map(|y| (0..n).map(|x| if m[y * n + x] { '1' } else { '0' }).collect::<String>() + "\n").collect();
        if let Ok(p) = std::env::var("KX_QR_OUT") {
            std::fs::write(p, s).unwrap();
        }
    }
}
