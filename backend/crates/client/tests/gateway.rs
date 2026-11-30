mod common;
use common::*;
use es_client::gateway::{GatewayClient, GatewayError, is_plain_remote};
use es_core::{Hashes, Requirement};

fn client(g: &FakeGateway, token: &str) -> GatewayClient {
    GatewayClient::new(&g.base, "survival", token)
}

#[tokio::test]
async fn info_profile_manifest() {
    let g = FakeGateway::start().await;
    let item = g.mod_item("A", "a.jar", b"aaa", Requirement::Required, &[]);
    g.set_manifest(3, vec![item]);
    let c = client(&g, TOKEN);
    assert_eq!(c.info().await.unwrap().api_version, 1);
    assert_eq!(
        c.profile().await.unwrap().display_name,
        "みんなのサバイバル"
    );
    assert_eq!(c.manifest().await.unwrap().revision, 3);
}

#[tokio::test]
async fn errors_are_classified() {
    let g = FakeGateway::start().await;
    g.set_manifest(1, vec![]);
    assert!(matches!(
        client(&g, "es_bad").manifest().await,
        Err(GatewayError::Unauthorized)
    ));
    g.state.lock().unwrap().disabled = Some("メンテナンス中".into());
    assert!(
        matches!(client(&g, TOKEN).manifest().await, Err(GatewayError::Disabled(m)) if m == "メンテナンス中")
    );
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let dead = GatewayClient::new(&format!("http://127.0.0.1:{port}"), "survival", TOKEN);
    assert!(matches!(
        dead.info().await,
        Err(GatewayError::Unreachable(_))
    ));
}

#[tokio::test]
async fn download_verifies_hash_and_keeps_token_off_cdn() {
    let g = FakeGateway::start().await;
    let item = g.mod_item("A", "a.jar", b"content", Requirement::Required, &[]);
    let c = client(&g, TOKEN);
    let t = tempfile::tempdir().unwrap();
    let dest = t.path().join("a.jar");
    let url = match &item.download {
        es_core::Download::Url(u) => u.clone(),
        _ => unreachable!(),
    };
    c.download(&url, &item.hashes, &dest).await.unwrap();
    assert_eq!(std::fs::read(&dest).unwrap(), b"content");
    assert!(!g.state.lock().unwrap().cdn_auth_seen);

    let bad = t.path().join("b.jar");
    let e = c
        .download(&url, &Hashes::of(b"other"), &bad)
        .await
        .unwrap_err();
    assert!(matches!(e, GatewayError::Hash(_)));
    assert!(!bad.exists());
    assert_eq!(
        std::fs::read_dir(t.path()).unwrap().count(),
        1,
        "no temp files left"
    );

    // Gateway が配るファイルには token を付ける
    g.state
        .lock()
        .unwrap()
        .blobs
        .insert(Hashes::of(b"gw").sha512, b"gw".to_vec());
    let gw_url = format!(
        "{}/api/v1/gateways/survival/files/{}",
        g.base,
        Hashes::of(b"gw").sha512
    );
    c.download(&gw_url, &Hashes::of(b"gw"), &t.path().join("c"))
        .await
        .unwrap();
}

#[test]
fn plain_http_detection() {
    assert!(!is_plain_remote("http://localhost:25590"));
    assert!(!is_plain_remote("http://127.0.0.1:25590/x"));
    assert!(!is_plain_remote("http://[::1]:1"));
    assert!(!is_plain_remote("https://mc.example.com"));
    assert!(is_plain_remote("http://100.64.0.1:25590"));
    assert!(is_plain_remote("http://mc.example.com"));
}

#[tokio::test]
async fn gateway_file_urls_are_rebased_onto_the_profile_url() {
    let g = FakeGateway::start().await;
    let body = b"custom".to_vec();
    let h = Hashes::of(&body);
    g.state
        .lock()
        .unwrap()
        .blobs
        .insert(h.sha512.clone(), body.clone());
    let c = client(&g, TOKEN);
    let t = tempfile::tempdir().unwrap();
    // 公開 URL が未設定の Gateway は、待ち受けアドレス（0.0.0.0 など）で URL を作る
    let url = format!(
        "http://0.0.0.0:1/api/v1/gateways/survival/files/{}",
        h.sha512
    );
    c.download(&url, &h, &t.path().join("c.jar")).await.unwrap();
    assert_eq!(std::fs::read(t.path().join("c.jar")).unwrap(), body);
}
