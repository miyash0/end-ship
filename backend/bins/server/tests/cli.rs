#[test]
fn version_prints_name_and_version() {
    assert_cmd::Command::cargo_bin("end-ship-gateway")
        .unwrap()
        .arg("version")
        .assert()
        .success()
        .stdout("end-ship-gateway 0.1.0\n");
}
