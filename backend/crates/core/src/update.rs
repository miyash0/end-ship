/// GitHub Releases の最新のタグ（`v0.2.0`）が今の版より新しければ、その版を返す（v1-scope 3 章）
pub fn newer_release(current: &str, latest_tag: &str) -> Option<String> {
    let latest = latest_tag.trim().trim_start_matches('v');
    let parts = |s: &str| -> Option<Vec<u64>> {
        s.split(['.', '-'])
            .take(3)
            .map(|p| p.parse().ok())
            .collect()
    };
    let (l, c) = (parts(latest)?, parts(current)?);
    (l > c).then(|| latest.to_string())
}
