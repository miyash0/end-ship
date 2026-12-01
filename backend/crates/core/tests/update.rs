use es_core::newer_release;

#[test]
fn newer_release_compares_numerically() {
    assert_eq!(newer_release("0.1.0", "v0.2.0").as_deref(), Some("0.2.0"));
    assert_eq!(newer_release("0.1.9", "v0.1.10").as_deref(), Some("0.1.10"));
    assert_eq!(newer_release("0.2.0", "v0.2.0"), None);
    assert_eq!(newer_release("0.3.0", "v0.2.0"), None);
    assert_eq!(newer_release("0.1.0", "nightly"), None);
}

#[test]
fn newer_release_follows_semver_for_pre_releases() {
    // 正式版はそのプレリリースより新しい
    assert_eq!(
        newer_release("0.1.0-beta.1", "v0.1.0").as_deref(),
        Some("0.1.0")
    );
    assert_eq!(
        newer_release("0.1.0-beta.1", "v0.1.0-beta.2").as_deref(),
        Some("0.1.0-beta.2")
    );
    assert_eq!(newer_release("0.1.0", "v0.1.0-beta.2"), None);
    assert_eq!(newer_release("0.1.2", "v0.1.0-beta.1"), None);
}
