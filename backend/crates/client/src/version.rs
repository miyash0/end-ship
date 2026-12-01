use std::cmp::Ordering;

pub const CURRENT: &str = env!("CARGO_PKG_VERSION");

/// SemVer の順序で比べる（`1.2.10` > `1.2.9`、`0.2.0` > `0.2.0-beta.1`）。
/// どちらかが SemVer でなければ Equal（古いと決めつけて接続を断らない）
pub fn cmp(a: &str, b: &str) -> Ordering {
    es_core::compare_versions(a, b).unwrap_or(Ordering::Equal)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pre_releases_are_older_than_the_release() {
        assert_eq!(cmp("0.2.0", "0.2.0-beta.1"), Ordering::Greater);
        assert_eq!(cmp("1.2.10", "1.2.9"), Ordering::Greater);
        assert_eq!(cmp("0.1.0", "0.1.2"), Ordering::Less);
        assert_eq!(cmp("garbage", "0.1.2"), Ordering::Equal);
    }
}
