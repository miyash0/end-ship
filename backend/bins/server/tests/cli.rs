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
