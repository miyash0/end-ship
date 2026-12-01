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

fn end_ship(data: &std::path::Path, lang: &str, args: &[&str]) -> std::process::Output {
    std::process::Command::new(assert_cmd::cargo::cargo_bin("end-ship"))
        .arg("--data-dir")
        .arg(data)
        .args(args)
        .env("LC_ALL", lang)
        .env_remove("LC_MESSAGES")
        .env_remove("LANG")
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .output()
        .unwrap()
}

fn stdout(o: &std::process::Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[test]
fn language_follows_the_environment_until_set() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    // auto: 環境の言語に従う。ヘルプも翻訳する
    assert!(stdout(&end_ship(d, "ja_JP.UTF-8", &["--help"])).contains("使い方:"));
    let en = stdout(&end_ship(d, "en_US.UTF-8", &["--help"]));
    assert!(en.contains("Usage:"), "{en}");
    assert!(stdout(&end_ship(d, "de_DE.UTF-8", &["locale"])).contains("Language: auto (using en)"));

    // 設定すると環境の言語より優先する
    let o = end_ship(d, "en_US.UTF-8", &["locale", "ja"]);
    assert!(o.status.success());
    assert!(
        stdout(&o).contains("言語を ja にしました。"),
        "{}",
        stdout(&o)
    );
    assert!(stdout(&end_ship(d, "en_US.UTF-8", &["--help"])).contains("使い方:"));
    let j = end_ship(d, "en_US.UTF-8", &["--json", "locale"]);
    let v: serde_json::Value = serde_json::from_slice(&j.stdout).unwrap();
    assert_eq!(v, serde_json::json!({ "locale": "ja", "language": "ja" }));

    // auto に戻す
    assert!(
        end_ship(d, "en_US.UTF-8", &["locale", "auto"])
            .status
            .success()
    );
    assert!(stdout(&end_ship(d, "en_US.UTF-8", &["--help"])).contains("Usage:"));
}

#[test]
fn unknown_locale_is_an_argument_error() {
    let t = tempfile::tempdir().unwrap();
    let o = end_ship(t.path(), "en_US.UTF-8", &["locale", "ja-JP"]);
    assert_eq!(o.status.code(), Some(2));
}

#[test]
fn version_flag_prints_the_version() {
    let t = tempfile::tempdir().unwrap();
    let o = end_ship(t.path(), "en_US.UTF-8", &["--version"]);
    assert_eq!(
        stdout(&o),
        format!("end-ship {}\n", env!("CARGO_PKG_VERSION"))
    );
}
