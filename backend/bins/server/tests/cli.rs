#[test]
fn version_prints_name_and_version() {
    assert_cmd::Command::cargo_bin("end-ship-gateway")
        .unwrap()
        .arg("version")
        .assert()
        .success()
        .stdout(format!("end-ship-gateway {}\n", env!("CARGO_PKG_VERSION")));
}

#[tokio::test(flavor = "multi_thread")]
async fn version_reports_a_newer_release_and_never_fails_offline() {
    use axum::routing::get;
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/latest", l.local_addr().unwrap());
    let app = axum::Router::new().route(
        "/latest",
        get(|| async {
            axum::Json(
                serde_json::json!({"tag_name": "v9.9.9", "html_url": "https://example.invalid/r"}),
            )
        }),
    );
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    let out = std::process::Command::new(assert_cmd::cargo::cargo_bin("end-ship-gateway"))
        .arg("version")
        .env("END_SHIP_RELEASES_API", &url)
        .output()
        .unwrap();
    assert!(out.status.success());
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(
        s.starts_with(&format!("end-ship-gateway {}\n", env!("CARGO_PKG_VERSION")))
            && s.contains("9.9.9"),
        "{s}"
    );
    let out = std::process::Command::new(assert_cmd::cargo::cargo_bin("end-ship-gateway"))
        .arg("version")
        .env("END_SHIP_RELEASES_API", "http://127.0.0.1:9/x")
        .output()
        .unwrap();
    assert!(out.status.success());
}

fn gateway(data: &std::path::Path, lang: &str, args: &[&str]) -> std::process::Output {
    std::process::Command::new(assert_cmd::cargo::cargo_bin("end-ship-gateway"))
        .arg("--data-dir")
        .arg(data)
        .args(args)
        .env("LC_ALL", lang)
        .env_remove("LC_MESSAGES")
        .env_remove("LANG")
        .output()
        .unwrap()
}

#[test]
fn locale_is_saved_in_config_without_a_running_gateway() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    let o = gateway(d, "en_US.UTF-8", &["locale"]);
    assert_eq!(
        String::from_utf8_lossy(&o.stdout),
        "Language: auto (using en)\n"
    );
    // Gateway が止まっていても設定ファイルに書く
    let o = gateway(d, "en_US.UTF-8", &["locale", "ja"]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let config = std::fs::read_to_string(d.join("config.toml")).unwrap();
    assert!(config.contains("locale = \"ja\""), "{config}");
    let help = gateway(d, "en_US.UTF-8", &["--help"]);
    assert!(String::from_utf8_lossy(&help.stdout).contains("使い方:"));
    // config set でも変えられる
    let o = gateway(d, "ja_JP.UTF-8", &["config", "set", "locale", "en"]);
    assert!(o.status.success());
    let help = gateway(d, "ja_JP.UTF-8", &["--help"]);
    assert!(String::from_utf8_lossy(&help.stdout).contains("Usage:"));
}

#[test]
fn version_flag_prints_the_version() {
    let t = tempfile::tempdir().unwrap();
    let o = gateway(t.path(), "en_US.UTF-8", &["-V"]);
    assert_eq!(
        String::from_utf8_lossy(&o.stdout),
        format!("end-ship-gateway {}\n", env!("CARGO_PKG_VERSION"))
    );
}
