//! 差分ツール（file-sync 4.4）: 自分の版と Gateway の新しい版を、変更箇所ごとに選ぶ
use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use similar::{DiffOp, TextDiff};

/// 変更箇所を作ったのは誰か（base と比べて決める）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum By {
    Gateway,
    Me,
    Both,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    Mine,
    Theirs,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Hunk {
    /// 自分の版での行番号（1 から）
    pub line: usize,
    pub mine: Vec<String>,
    pub theirs: Vec<String>,
    pub by: By,
}

const TEXT_EXT: [&str; 12] = [
    "toml",
    "json",
    "json5",
    "properties",
    "cfg",
    "txt",
    "snbt",
    "yml",
    "yaml",
    "ini",
    "conf",
    "mcmeta",
];

pub fn is_text(path: &str, content: &[u8]) -> bool {
    let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    TEXT_EXT.contains(&ext.as_str()) && std::str::from_utf8(content).is_ok()
}

fn lines(s: &str) -> Vec<&str> {
    s.split_inclusive('\n').collect()
}

fn strip(l: &str) -> String {
    l.trim_end_matches('\n').trim_end_matches('\r').to_string()
}

/// 変更のまとまり（Equal を挟まない連続した変更）
fn groups(mine: &str, theirs: &str) -> Vec<(std::ops::Range<usize>, std::ops::Range<usize>)> {
    let d = TextDiff::from_lines(mine, theirs);
    let mut out: Vec<(std::ops::Range<usize>, std::ops::Range<usize>)> = Vec::new();
    let mut cur: Option<(std::ops::Range<usize>, std::ops::Range<usize>)> = None;
    for op in d.ops() {
        match op {
            DiffOp::Equal { .. } => {
                if let Some(c) = cur.take() {
                    out.push(c);
                }
            }
            _ => {
                let (o, n) = (op.old_range(), op.new_range());
                cur = Some(match cur.take() {
                    Some((a, b)) => (a.start..o.end, b.start..n.end),
                    None => (o, n),
                });
            }
        }
    }
    if let Some(c) = cur {
        out.push(c);
    }
    out
}

/// `from` から見て `to` 側で変わった行（to の行番号）と、変わった位置（from の行番号）
fn changed(from: &str, to: &str) -> (BTreeSet<usize>, BTreeSet<usize>) {
    let mut in_to = BTreeSet::new();
    let mut in_from = BTreeSet::new();
    for (o, n) in groups(from, to) {
        in_to.extend(n.clone());
        in_from.extend(o.clone());
        // 挿入だけのときも位置が分かるように前後を記録する
        in_from.insert(o.start);
        in_to.insert(n.start);
    }
    (in_to, in_from)
}

pub fn hunks(base: Option<&str>, mine: &str, theirs: &str) -> Vec<Hunk> {
    let (m, t) = (lines(mine), lines(theirs));
    let (mine_changed, theirs_changed) = match base {
        Some(b) => (changed(b, mine).0, changed(b, theirs).0),
        None => (BTreeSet::new(), BTreeSet::new()),
    };
    groups(mine, theirs)
        .into_iter()
        .map(|(o, n)| {
            let by = match base {
                None => By::Both,
                Some(_) => {
                    let me = o.clone().any(|i| mine_changed.contains(&i))
                        || (o.is_empty() && mine_changed.contains(&o.start));
                    let gw = n.clone().any(|i| theirs_changed.contains(&i))
                        || (n.is_empty() && theirs_changed.contains(&n.start));
                    match (me, gw) {
                        (true, false) => By::Me,
                        (false, true) => By::Gateway,
                        _ => By::Both,
                    }
                }
            };
            Hunk {
                line: o.start + 1,
                mine: m[o.clone()].iter().map(|l| strip(l)).collect(),
                theirs: t[n.clone()].iter().map(|l| strip(l)).collect(),
                by,
            }
        })
        .collect()
}

/// 変更箇所ごとの選択で、新しい内容を作る（選択が足りなければ自分の版を使う）
pub fn merge(mine: &str, theirs: &str, choices: &[Side]) -> String {
    let (m, t) = (lines(mine), lines(theirs));
    let mut out = String::new();
    let mut pos = 0;
    for (k, (o, n)) in groups(mine, theirs).into_iter().enumerate() {
        out.extend(m[pos..o.start].iter().copied());
        match choices.get(k).copied().unwrap_or(Side::Mine) {
            Side::Mine => out.extend(m[o.clone()].iter().copied()),
            Side::Theirs => out.extend(t[n].iter().copied()),
        }
        pos = o.end;
    }
    out.extend(m[pos..].iter().copied());
    out
}
