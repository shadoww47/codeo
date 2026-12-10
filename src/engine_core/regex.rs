//! A small backtracking regex (std only): . [] [^] \d \w \s (and negations) ^ $ ( ) | * + ? {n,m} (lazy marks are accepted).
#[derive(Debug, Clone)]
enum Node {
    Char(char),
    Any,
    Class(Vec<(char, char)>, bool),
    Start,
    End,
    Group(Vec<Vec<Node>>),
    Repeat(Box<Node>, usize, usize),
}

pub struct Regex {
    alts: Vec<Vec<Node>>,
    icase: bool,
}

struct P<'a> { s: &'a [char], i: usize }

fn esc_class(c: char) -> Option<(Vec<(char, char)>, bool)> {
    let digits = vec![('0', '9')];
    let word = vec![('a', 'z'), ('A', 'Z'), ('0', '9'), ('_', '_')];
    let space = vec![(' ', ' '), ('\t', '\r')];
    match c {
        'd' => Some((digits, false)), 'D' => Some((digits, true)),
        'w' => Some((word, false)), 'W' => Some((word, true)),
        's' => Some((space, false)), 'S' => Some((space, true)),
        _ => None,
    }
}

impl<'a> P<'a> {
    fn alts(&mut self) -> Result<Vec<Vec<Node>>, String> {
        let mut out = vec![self.seq()?];
        while self.i < self.s.len() && self.s[self.i] == '|' { self.i += 1; out.push(self.seq()?); }
        Ok(out)
    }
    fn seq(&mut self) -> Result<Vec<Node>, String> {
        let mut v = vec![];
        while self.i < self.s.len() && self.s[self.i] != '|' && self.s[self.i] != ')' {
            let atom = self.atom()?;
            v.push(self.quant(atom)?);
        }
        Ok(v)
    }
    fn quant(&mut self, a: Node) -> Result<Node, String> {
        if self.i >= self.s.len() { return Ok(a); }
        let (lo, hi) = match self.s[self.i] {
            '*' => (0, usize::MAX), '+' => (1, usize::MAX), '?' => (0, 1),
            '{' => {
                let mut j = self.i + 1;
                let mut t = String::new();
                while j < self.s.len() && self.s[j] != '}' { t.push(self.s[j]); j += 1; }
                if j >= self.s.len() { return Ok(a); }
                let parts: Vec<&str> = t.split(',').collect();
                let lo = parts[0].trim().parse::<usize>();
                let (lo, hi) = match (lo, parts.len()) {
                    (Ok(l), 1) => (l, l),
                    (Ok(l), 2) => (l, if parts[1].trim().is_empty() { usize::MAX } else { parts[1].trim().parse().map_err(|_| "bad {}")? }),
                    _ => return Ok(a),
                };
                self.i = j;
                (lo, hi)
            }
            _ => return Ok(a),
        };
        self.i += 1;
        if self.i < self.s.len() && (self.s[self.i] == '?' || self.s[self.i] == '+') { self.i += 1; }
        Ok(Node::Repeat(Box::new(a), lo, hi))
    }
    fn atom(&mut self) -> Result<Node, String> {
        let c = self.s[self.i];
        self.i += 1;
        Ok(match c {
            '.' => Node::Any,
            '^' => Node::Start,
            '$' => Node::End,
            '(' => {
                if self.s.get(self.i) == Some(&'?') && self.s.get(self.i + 1) == Some(&':') { self.i += 2; }
                let g = self.alts()?;
                if self.s.get(self.i) != Some(&')') { return Err("missing )".into()); }
                self.i += 1;
                Node::Group(g)
            }
            '[' => {
                let mut neg = false;
                if self.s.get(self.i) == Some(&'^') { neg = true; self.i += 1; }
                let mut r = vec![];
                let mut first = true;
                loop {
                    let c = *self.s.get(self.i).ok_or("missing ]")?;
                    self.i += 1;
                    if c == ']' && !first { break; }
                    first = false;
                    let mut lo = c;
                    if c == '\\' {
                        let e = *self.s.get(self.i).ok_or("bad escape")?;
                        self.i += 1;
                        if let Some((cl, false)) = esc_class(e) { r.extend(cl); continue; }
                        lo = match e { 'n' => '\n', 't' => '\t', 'r' => '\r', x => x };
                    }
                    if self.s.get(self.i) == Some(&'-') && self.s.get(self.i + 1).map_or(false, |x| *x != ']') {
                        let hi = self.s[self.i + 1];
                        self.i += 2;
                        r.push((lo, hi));
                    } else { r.push((lo, lo)); }
                }
                Node::Class(r, neg)
            }
            '\\' => {
                let e = *self.s.get(self.i).ok_or("trailing backslash")?;
                self.i += 1;
                if let Some((cl, neg)) = esc_class(e) { Node::Class(cl, neg) }
                else { Node::Char(match e { 'n' => '\n', 't' => '\t', 'r' => '\r', x => x }) }
            }
            c => Node::Char(c),
        })
    }
}

fn lower(c: char) -> char { c.to_lowercase().next().unwrap_or(c) }

fn one(n: &Node, c: char, ic: bool) -> bool {
    match n {
        Node::Char(x) => if ic { lower(*x) == lower(c) } else { *x == c },
        Node::Any => c != '\n',
        Node::Class(r, neg) => {
            let hit = r.iter().any(|(a, b)| (*a <= c && c <= *b) || (ic && ((lower(c) >= lower(*a) && lower(c) <= lower(*b)) )));
            hit != *neg
        }
        _ => false,
    }
}

fn seq(ns: &[Node], t: &[char], pos: usize, ic: bool, k: &dyn Fn(usize) -> bool) -> bool {
    let Some(first) = ns.first() else { return k(pos) };
    let rest = &ns[1..];
    match first {
        Node::Start => pos == 0 && seq(rest, t, pos, ic, k),
        Node::End => pos == t.len() && seq(rest, t, pos, ic, k),
        Node::Group(alts) => alts.iter().any(|a| seq(a, t, pos, ic, &|p| seq(rest, t, p, ic, k))),
        Node::Repeat(n, lo, hi) => rep(n, *lo, *hi, 0, rest, t, pos, ic, k),
        n => pos < t.len() && one(n, t[pos], ic) && seq(rest, t, pos + 1, ic, k),
    }
}

#[allow(clippy::too_many_arguments)]
fn rep(n: &Node, lo: usize, hi: usize, count: usize, rest: &[Node], t: &[char], pos: usize, ic: bool, k: &dyn Fn(usize) -> bool) -> bool {
    if count < hi {
        let one_step = std::slice::from_ref(n);
        let more = seq(one_step, t, pos, ic, &|p| {
            if p == pos { return false; }
            rep(n, lo, hi, count + 1, rest, t, p, ic, k)
        });
        if more { return true; }
    }
    count >= lo && seq(rest, t, pos, ic, k)
}

impl Regex {
    pub fn new(pat: &str, icase: bool) -> Result<Regex, String> {
        let chars: Vec<char> = pat.chars().collect();
        let mut p = P { s: &chars, i: 0 };
        let alts = p.alts()?;
        if p.i < chars.len() { return Err("unbalanced )".into()); }
        Ok(Regex { alts, icase })
    }
    pub fn is_match(&self, text: &str) -> bool {
        let t: Vec<char> = text.chars().collect();
        (0..=t.len()).any(|st| self.alts.iter().any(|a| seq(a, &t, st, self.icase, &|_| true)))
    }
}
