#[test]
fn version_runs_without_display() {
    assert_cmd::Command::cargo_bin("end-ship")
        .unwrap()
        .arg("version")
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .assert()
        .success()
        .stdout(format!("end-ship {}\n", env!("CARGO_PKG_VERSION")));
}
