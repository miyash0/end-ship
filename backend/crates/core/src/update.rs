use crate::SemVer;

/// GitHub Releases の最新のタグ（`v0.2.0`）が今の版より新しければ、その版を返す。
/// SemVer の順序で比べる（`0.1.0-beta.1` より `0.1.0` が新しい）
pub fn newer_release(current: &str, latest_tag: &str) -> Option<String> {
    let latest: SemVer = latest_tag.parse().ok()?;
    let current: SemVer = current.parse().ok()?;
    (latest > current).then(|| latest.to_string())
}
