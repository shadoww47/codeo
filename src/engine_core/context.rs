//! Token estimates and conversation trimming (mirrors the Python trim so both give the same result).
use super::json::J;

pub fn count_tokens(text: &str) -> usize {
    // ~4 characters per token for English and code, a little denser for punctuation-heavy code
    let chars = text.chars().count();
    let punct = text.chars().filter(|c| "{}[]();,.=<>/\\\"'`:".contains(*c)).count();
    (chars + punct / 2).div_ceil(4)
}

fn clip(s: &str, n: usize) -> String {
    let c: Vec<char> = s.chars().collect();
    if c.len() <= n { return s.to_string(); }
    format!("{} ...[trimmed {} chars to save context]", c[..n].iter().collect::<String>(), c.len() - n)
}

pub fn trim(msgs: &[J], budget: usize, keep_recent: usize, old_result: usize, old_action: usize) -> (Vec<J>, usize, usize) {
    let len_of = |m: &J| match m.get("content") { Some(J::Str(s)) => s.chars().count(), Some(J::Null) | None => 0, Some(o) => o.dump().chars().count() };
    let total: usize = msgs.iter().map(len_of).sum();
    if total <= budget || msgs.len() <= keep_recent + 2 { return (msgs.to_vec(), total, total); }
    let cut = msgs.len() - keep_recent;
    let mut out = vec![];
    for (i, m) in msgs.iter().enumerate() {
        let mut m = m.clone();
        if i >= 2 && i < cut {
            if let Some(J::Str(c)) = m.get("content").cloned() {
                let role = m.str("role");
                let new = if role == "user" && c.starts_with("Result:") { Some(clip(&c, old_result)) }
                    else if role == "assistant" && c.chars().count() > old_action { Some(clip(&c, old_action)) } else { None };
                if let (Some(n), J::Obj(v)) = (new, &mut m) { for (k, x) in v.iter_mut() { if k == "content" { *x = J::Str(n.clone()); } } }
            }
        }
        out.push(m);
    }
    let after: usize = out.iter().map(len_of).sum();
    (out, total, after)
}
