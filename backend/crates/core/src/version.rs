use std::cmp::Ordering;
use std::fmt;
use std::str::FromStr;

/// SemVer 2.0.0 のバージョン。先頭の `v` は読み飛ばす。ビルドメタデータ（`+…`）は比べない
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SemVer {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
    /// プレリリース（`-` 以降を `.` で分けたもの）。空なら正式版
    pub pre: Vec<Identifier>,
}

/// プレリリースの識別子。数字だけのものは数として比べ、文字を含むものより前に並ぶ
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Identifier {
    Numeric(u64),
    Alpha(String),
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("not a SemVer version: {0}")]
pub struct InvalidSemVer(pub String);

impl FromStr for SemVer {
    type Err = InvalidSemVer;

    fn from_str(s: &str) -> Result<SemVer, InvalidSemVer> {
        let bad = || InvalidSemVer(s.to_string());
        let t = s.trim();
        let t = t.strip_prefix('v').unwrap_or(t);
        let t = t.split_once('+').map_or(t, |(v, _)| v);
        let (core, pre) = match t.split_once('-') {
            Some((c, p)) => (c, Some(p)),
            None => (t, None),
        };
        let number = |p: &str| -> Result<u64, InvalidSemVer> {
            // 先頭の 0 は許さない（SemVer 2.0.0 の 2 章）
            if p.is_empty()
                || !p.bytes().all(|b| b.is_ascii_digit())
                || (p.len() > 1 && p.starts_with('0'))
            {
                return Err(bad());
            }
            p.parse().map_err(|_| bad())
        };
        let mut parts = core.split('.');
        let (Some(major), Some(minor), Some(patch), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err(bad());
        };
        let pre = match pre {
            None => Vec::new(),
            Some(p) => p
                .split('.')
                .map(|id| {
                    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
                    {
                        Err(bad())
                    } else if id.bytes().all(|b| b.is_ascii_digit()) {
                        number(id).map(Identifier::Numeric)
                    } else {
                        Ok(Identifier::Alpha(id.to_string()))
                    }
                })
                .collect::<Result<_, _>>()?,
        };
        Ok(SemVer {
            major: number(major)?,
            minor: number(minor)?,
            patch: number(patch)?,
            pre,
        })
    }
}

impl Ord for SemVer {
    /// `1.0.0-alpha` < `1.0.0-alpha.1` < `1.0.0-beta` < `1.0.0-beta.2` < `1.0.0-beta.11` < `1.0.0`
    fn cmp(&self, other: &SemVer) -> Ordering {
        (self.major, self.minor, self.patch)
            .cmp(&(other.major, other.minor, other.patch))
            .then_with(|| match (self.pre.is_empty(), other.pre.is_empty()) {
                (true, true) => Ordering::Equal,
                // プレリリースは正式版より前
                (true, false) => Ordering::Greater,
                (false, true) => Ordering::Less,
                // 識別子を順に比べ、すべて同じなら数の多いほうが後
                (false, false) => self.pre.cmp(&other.pre),
            })
    }
}

impl PartialOrd for SemVer {
    fn partial_cmp(&self, other: &SemVer) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for SemVer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)?;
        for (i, id) in self.pre.iter().enumerate() {
            f.write_str(if i == 0 { "-" } else { "." })?;
            match id {
                Identifier::Numeric(n) => write!(f, "{n}")?,
                Identifier::Alpha(s) => f.write_str(s)?,
            }
        }
        Ok(())
    }
}

/// 2 つのバージョンを SemVer の順序で比べる。どちらかが SemVer でなければ None
pub fn compare_versions(a: &str, b: &str) -> Option<Ordering> {
    Some(a.parse::<SemVer>().ok()?.cmp(&b.parse::<SemVer>().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &str) -> SemVer {
        s.parse().unwrap()
    }

    #[test]
    fn follows_semver_precedence() {
        // SemVer 2.0.0 の 11 章の例
        let ordered = [
            "1.0.0-alpha",
            "1.0.0-alpha.1",
            "1.0.0-alpha.beta",
            "1.0.0-beta",
            "1.0.0-beta.2",
            "1.0.0-beta.11",
            "1.0.0-rc.1",
            "1.0.0",
            "1.0.1",
            "1.1.0",
            "1.10.0",
            "2.0.0",
        ];
        for w in ordered.windows(2) {
            assert!(v(w[0]) < v(w[1]), "{} < {}", w[0], w[1]);
        }
    }

    #[test]
    fn ignores_the_v_prefix_and_build_metadata() {
        assert_eq!(compare_versions("v1.2.3", "1.2.3"), Some(Ordering::Equal));
        assert_eq!(
            compare_versions("1.2.3+abc", "1.2.3"),
            Some(Ordering::Equal)
        );
        assert_eq!(v("v0.1.0-beta.1+x").to_string(), "0.1.0-beta.1");
    }

    #[test]
    fn rejects_what_is_not_semver() {
        for s in [
            "",
            "1",
            "1.2",
            "1.2.3.4",
            "01.2.3",
            "1.2.x",
            "1.2.3-",
            "1.2.3-a..b",
            "1.2.3-01",
            "nightly",
        ] {
            assert!(s.parse::<SemVer>().is_err(), "{s}");
        }
        assert_eq!(compare_versions("nightly", "1.0.0"), None);
    }
}
