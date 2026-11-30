//! Line diff (std only): used by the Compare page to show original vs deobfuscated output.

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Op {
    Same,
    Add,
    Del,
}

/// Line-based diff. Common head/tail are trimmed first; the middle uses an LCS table
/// (falls back to "all removed + all added" when the middle is too large).
pub fn diff_lines(a: &str, b: &str) -> Vec<(Op, String)> {
    let x: Vec<&str> = a.lines().collect();
    let y: Vec<&str> = b.lines().collect();
    let mut head = 0;
    while head < x.len() && head < y.len() && x[head] == y[head] {
        head += 1;
    }
    let mut tail = 0;
    while tail < x.len() - head && tail < y.len() - head && x[x.len() - 1 - tail] == y[y.len() - 1 - tail] {
        tail += 1;
    }
    let (mx, my) = (&x[head..x.len() - tail], &y[head..y.len() - tail]);
    let mut out: Vec<(Op, String)> = x[..head].iter().map(|l| (Op::Same, l.to_string())).collect();
    let (n, m) = (mx.len(), my.len());
    if n * m <= 4_000_000 {
        // lcs[i][j] = LCS length of mx[i..] and my[j..]
        let mut lcs = vec![0u32; (n + 1) * (m + 1)];
        let w = m + 1;
        for i in (0..n).rev() {
            for j in (0..m).rev() {
                lcs[i * w + j] = if mx[i] == my[j] { lcs[(i + 1) * w + j + 1] + 1 } else { lcs[(i + 1) * w + j].max(lcs[i * w + j + 1]) };
            }
        }
        let (mut i, mut j) = (0, 0);
        while i < n && j < m {
            if mx[i] == my[j] {
                out.push((Op::Same, mx[i].to_string()));
                i += 1;
                j += 1;
            } else if lcs[(i + 1) * w + j] >= lcs[i * w + j + 1] {
                out.push((Op::Del, mx[i].to_string()));
                i += 1;
            } else {
                out.push((Op::Add, my[j].to_string()));
                j += 1;
            }
        }
        out.extend(mx[i..].iter().map(|l| (Op::Del, l.to_string())));
        out.extend(my[j..].iter().map(|l| (Op::Add, l.to_string())));
    } else {
        out.extend(mx.iter().map(|l| (Op::Del, l.to_string())));
        out.extend(my.iter().map(|l| (Op::Add, l.to_string())));
    }
    out.extend(x[x.len() - tail..].iter().map(|l| (Op::Same, l.to_string())));
    out
}

/// (added, removed) line counts.
pub fn counts(ops: &[(Op, String)]) -> (usize, usize) {
    (ops.iter().filter(|o| o.0 == Op::Add).count(), ops.iter().filter(|o| o.0 == Op::Del).count())
}

/// Rows to display: changed lines with `ctx` lines of context; `None` rows are "N unchanged lines" gaps.
pub fn hunks(ops: &[(Op, String)], ctx: usize) -> Vec<(Option<Op>, String)> {
    let mut keep = vec![false; ops.len()];
    for (i, o) in ops.iter().enumerate() {
        if o.0 != Op::Same {
            for k in i.saturating_sub(ctx)..(i + ctx + 1).min(ops.len()) {
                keep[k] = true;
            }
        }
    }
    let mut out = Vec::new();
    let mut skipped = 0;
    for (i, o) in ops.iter().enumerate() {
        if keep[i] {
            if skipped > 0 {
                out.push((None, format!("… {skipped} unchanged lines")));
                skipped = 0;
            }
            out.push((Some(o.0), o.1.clone()));
        } else {
            skipped += 1;
        }
    }
    if skipped > 0 {
        out.push((None, format!("… {skipped} unchanged lines")));
    }
    out
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn basic() {
        let d = diff_lines("a\nb\nc\nd", "a\nB\nc\nd\ne");
        assert_eq!(counts(&d), (2, 1));
        assert_eq!(d[0], (Op::Same, "a".into()));
        assert!(d.contains(&(Op::Del, "b".into())) && d.contains(&(Op::Add, "B".into())) && d.contains(&(Op::Add, "e".into())));
    }
    #[test]
    fn identical_and_empty() {
        assert_eq!(counts(&diff_lines("x\ny", "x\ny")), (0, 0));
        assert_eq!(counts(&diff_lines("", "a\nb")), (2, 0));
        assert_eq!(counts(&diff_lines("a\nb", "")), (0, 2));
    }
    #[test]
    fn hunks_collapse() {
        let a: String = (0..50).map(|i| format!("l{i}\n")).collect();
        let b = a.replace("l25", "X");
        let h = hunks(&diff_lines(&a, &b), 2);
        assert!(h.iter().any(|r| r.0.is_none() && r.1.contains("unchanged")));
        assert_eq!(h.iter().filter(|r| r.0 == Some(Op::Add)).count(), 1);
    }
}
