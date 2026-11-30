use std::cmp::Ordering;

pub const CURRENT: &str = env!("CARGO_PKG_VERSION");

/// `1.2.10` > `1.2.9`。数字以外は区切りとして扱う。
pub fn cmp(a: &str, b: &str) -> Ordering {
    let parts = |s: &str| -> Vec<u64> {
        s.split(|c: char| !c.is_ascii_digit())
            .filter(|p| !p.is_empty())
            .map(|p| p.parse().unwrap_or(0))
            .collect()
    };
    parts(a).cmp(&parts(b))
}
