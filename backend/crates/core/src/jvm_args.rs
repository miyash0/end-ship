pub const MAX_LEN: usize = 1000;

pub fn tokens(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    for c in text.chars() {
        match quote {
            Some(q) => {
                cur.push(c);
                if c == q {
                    quote = None;
                }
            }
            None if c == '"' || c == '\'' => {
                cur.push(c);
                quote = Some(c);
            }
            None if c.is_whitespace() => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            None => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

pub fn normalize(text: &str) -> String {
    tokens(text).join(" ")
}

pub fn from_file(text: &str) -> Option<String> {
    let body: Vec<&str> = text
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .collect();
    let joined = normalize(&body.join("\n"));
    (!joined.is_empty()).then_some(joined)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Memory {
    pub min_mb: Option<u64>,
    pub max_mb: Option<u64>,
}

fn size_mb(s: &str) -> Option<u64> {
    let lower = s.to_ascii_lowercase();
    let (digits, unit) = match lower.chars().last()? {
        'k' | 'm' | 'g' => (&lower[..lower.len() - 1], lower.chars().last()),
        _ => (lower.as_str(), None),
    };
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let n: u64 = digits.parse().ok()?;
    Some(match unit {
        Some('k') => n / 1024,
        Some('m') => n,
        Some('g') => n.checked_mul(1024)?,
        _ => n / (1024 * 1024),
    })
}

pub fn memory(args: &str) -> Memory {
    let mut m = Memory::default();
    for t in tokens(args) {
        if let Some(v) = t.strip_prefix("-Xms").and_then(size_mb) {
            m.min_mb = Some(v);
        } else if let Some(v) = t.strip_prefix("-Xmx").and_then(size_mb) {
            m.max_mb = Some(v);
        }
    }
    m
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(tag = "kind", content = "token", rename_all = "snake_case")]
pub enum Edit {
    Same(String),
    Removed(String),
    Added(String),
}

pub fn diff(from: &str, to: &str) -> Vec<Edit> {
    let a = tokens(from);
    let b = tokens(to);
    let mut lcs = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            lcs[i][j] = if a[i] == b[j] {
                lcs[i + 1][j + 1] + 1
            } else {
                lcs[i + 1][j].max(lcs[i][j + 1])
            };
        }
    }
    let (mut i, mut j) = (0, 0);
    let mut out = Vec::new();
    while i < a.len() || j < b.len() {
        if i < a.len() && j < b.len() && a[i] == b[j] {
            out.push(Edit::Same(a[i].clone()));
            i += 1;
            j += 1;
        } else if i < a.len() && (j == b.len() || lcs[i + 1][j] >= lcs[i][j + 1]) {
            out.push(Edit::Removed(a[i].clone()));
            i += 1;
        } else {
            out.push(Edit::Added(b[j].clone()));
            j += 1;
        }
    }
    out
}
