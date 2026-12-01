mod common;
use common::*;
use es_client::gateway::GatewayError;
use es_client::paths::DataDir;
use es_client::{Client, Error, ProfileUpdate};
use es_core::ConnectionCode;

async fn client(t: &tempfile::TempDir) -> Client {
    unsafe { std::env::set_var("END_SHIP_TOKEN_STORE", "file") };
    Client::open(DataDir::resolve(Some(t.path().into())))
        .await
        .unwrap()
}

#[tokio::test]
async fn add_list_find_remove() {
    let g = FakeGateway::start().await;
    g.set_manifest(1, vec![]);
    let t = tempfile::tempdir().unwrap();
    let c = client(&t).await;
    let r = c.add_gateway(g.code(), None).await.unwrap();
    assert!(!r.plain_http_warning, "127.0.0.1 is local");
    assert!(r.token_fallback);
    assert_eq!(r.profile.name(), "みんなのサバイバル");
    assert_eq!(r.profile.server_address.as_deref(), Some("mc.example.com"));
    assert!(matches!(
        c.add_gateway(g.code(), None).await,
        Err(Error::AlreadyAdded)
    ));

    assert_eq!(c.profiles().await.unwrap().len(), 1);
    assert_eq!(c.find(None).await.unwrap().key, r.profile.key);
    assert_eq!(
        c.find(Some("みんなのサバイバル")).await.unwrap().key,
        r.profile.key
    );
    assert_eq!(c.find(Some("survival")).await.unwrap().key, r.profile.key);
    assert!(matches!(
        c.find(Some("nope")).await,
        Err(Error::ProfileNotFound(_))
    ));

    let gw = c.gateway(&r.profile).await.unwrap();
    assert_eq!(gw.manifest().await.unwrap().revision, 1);

    let inst = c.data().instance(&r.profile.instance_id);
    std::fs::create_dir_all(inst.join("minecraft")).unwrap();
    c.remove(&r.profile.key).await.unwrap();
    assert!(!inst.exists());
    assert!(c.profiles().await.unwrap().is_empty());
    assert!(matches!(c.find(None).await, Err(Error::NoProfiles)));
}

#[tokio::test]
async fn too_old_client_is_rejected() {
    let g = FakeGateway::start().await;
    g.state.lock().unwrap().min_client_version = "99.0.0".into();
    let t = tempfile::tempdir().unwrap();
    let c = client(&t).await;
    assert!(matches!(
        c.add_gateway(g.code(), None).await,
        Err(Error::Gateway(
            es_client::gateway::GatewayError::TooOld { .. }
        ))
    ));
}

#[tokio::test]
async fn wrong_token_is_rejected_and_set_updates() {
    let g = FakeGateway::start().await;
    let t = tempfile::tempdir().unwrap();
    let c = client(&t).await;
    let bad = ConnectionCode {
        token: "es_bad".into(),
        ..g.code()
    };
    assert!(matches!(
        c.add_gateway(bad, None).await,
        Err(Error::Gateway(
            es_client::gateway::GatewayError::Unauthorized
        ))
    ));
    let r = c
        .add_gateway(g.code(), Some("自分の名前".into()))
        .await
        .unwrap();
    assert_eq!(r.profile.name(), "自分の名前");
    c.update_profile(
        &r.profile.key,
        ProfileUpdate {
            name: Some("別名".into()),
            ..Default::default()
        },
        true,
    )
    .await
    .unwrap();
    assert_eq!(c.find(Some("別名")).await.unwrap().key, r.profile.key);
}

#[tokio::test]
async fn unsafe_gateway_ids_are_rejected() {
    let t = tempfile::tempdir().unwrap();
    let c = client(&t).await;
    for id in ["..", "a\\b", "a/b", ""] {
        let code = ConnectionCode {
            base_url: "http://127.0.0.1:1".into(),
            gateway_id: id.into(),
            token: "es_x".into(),
        };
        assert!(
            matches!(c.add_gateway(code, None).await, Err(Error::InvalidCode(_))),
            "{id}"
        );
    }
}

#[tokio::test]
async fn name_prefers_custom_name() {
    let g = FakeGateway::start().await;
    let t = tempfile::tempdir().unwrap();
    let c = client(&t).await;
    let r = c
        .add_gateway(g.code(), Some("自分の名前".into()))
        .await
        .unwrap();
    assert_eq!(r.profile.custom_name.as_deref(), Some("自分の名前"));
    assert_eq!(r.profile.server_name, "みんなのサバイバル");
    assert_eq!(r.profile.name(), "自分の名前");
    c.remove(&r.profile.key).await.unwrap();
    let r = c.add_gateway(g.code(), Some("  ".into())).await.unwrap();
    assert_eq!(r.profile.custom_name, None);
    assert_eq!(r.profile.name(), "みんなのサバイバル");
}

#[tokio::test]
async fn find_order() {
    let g = FakeGateway::start().await;
    let g2 = FakeGateway::start().await;
    g2.state.lock().unwrap().display_name = Some("建築".into());
    let t = tempfile::tempdir().unwrap();
    let c = client(&t).await;
    // A の自分で付けた名前は、B のサーバの表示名と同じ
    let a = c
        .add_gateway(g.code(), Some("建築".into()))
        .await
        .unwrap()
        .profile;
    let b = c.add_gateway(g2.code(), None).await.unwrap().profile;
    assert_eq!(b.server_name, "建築");
    assert_eq!(c.find(Some("建築")).await.unwrap().key, a.key);
    assert_eq!(c.find(Some("みんなのサバイバル")).await.unwrap().key, a.key);
    assert!(matches!(
        c.find(Some("survival")).await,
        Err(Error::Ambiguous(_))
    ));
    assert_eq!(c.find(Some(&b.key)).await.unwrap().key, b.key);
}

fn dead_url() -> String {
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    format!("http://127.0.0.1:{port}")
}

async fn added(g: &FakeGateway, t: &tempfile::TempDir) -> (Client, String) {
    g.set_manifest(1, vec![]);
    let c = client(t).await;
    let key = c.add_gateway(g.code(), None).await.unwrap().profile.key;
    (c, key)
}

/// 同じ偽の Gateway を、別の書き方の URL で指す（URL が変わったものとして確かめさせる）
fn alias(g: &FakeGateway) -> String {
    g.base.replace("127.0.0.1", "localhost")
}

fn url(u: &str) -> ProfileUpdate {
    ProfileUpdate {
        base_url: Some(u.into()),
        ..Default::default()
    }
}

/// 保存済みの URL と token で Gateway に認証が通るか
async fn works(c: &Client, key: &str) -> bool {
    let p = c.find(Some(key)).await.unwrap();
    c.gateway(&p).await.unwrap().profile().await.is_ok()
}

#[tokio::test]
async fn update_url_verifies_and_saves() {
    let g = FakeGateway::start().await;
    let g2 = FakeGateway::start().await;
    g2.set_manifest(5, vec![]);
    let t = tempfile::tempdir().unwrap();
    let (c, key) = added(&g, &t).await;
    let r = c
        .update_profile(&key, url(&format!("{}/", g2.base)), true)
        .await
        .unwrap();
    assert_eq!(r.profile.base_url, g2.base);
    assert!(!r.plain_http_warning);
    let p = c.find(Some(&key)).await.unwrap();
    assert_eq!(p.base_url, g2.base);
    assert_eq!(
        c.gateway(&p)
            .await
            .unwrap()
            .manifest()
            .await
            .unwrap()
            .revision,
        5
    );
}

#[tokio::test]
async fn update_rejects_unreachable_unless_unverified() {
    let g = FakeGateway::start().await;
    let t = tempfile::tempdir().unwrap();
    let (c, key) = added(&g, &t).await;
    let dead = dead_url();
    assert!(matches!(
        c.update_profile(&key, url(&dead), true).await,
        Err(Error::Gateway(GatewayError::Unreachable(_)))
    ));
    assert_eq!(c.find(Some(&key)).await.unwrap().base_url, g.base);
    c.update_profile(&key, url(&dead), false).await.unwrap();
    assert_eq!(c.find(Some(&key)).await.unwrap().base_url, dead);
    // token は元のまま。URL を戻せばそのまま使える
    c.update_profile(&key, url(&g.base), false).await.unwrap();
    assert!(works(&c, &key).await);
}

#[tokio::test]
async fn update_rejects_wrong_token_and_keeps_old() {
    let g = FakeGateway::start().await;
    let t = tempfile::tempdir().unwrap();
    let (c, key) = added(&g, &t).await;
    let bad = ProfileUpdate {
        token: Some("es_bad".into()),
        ..Default::default()
    };
    assert!(matches!(
        c.update_profile(&key, bad, true).await,
        Err(Error::Gateway(GatewayError::Unauthorized))
    ));
    assert!(works(&c, &key).await);
    // 空白だけの token は「変えない」
    let blank = ProfileUpdate {
        token: Some("  ".into()),
        ..Default::default()
    };
    c.update_profile(&key, blank, false).await.unwrap();
    assert!(works(&c, &key).await);
}

#[tokio::test]
async fn update_rejects_other_gateway_id() {
    let g = FakeGateway::start().await;
    let t = tempfile::tempdir().unwrap();
    let (c, key) = added(&g, &t).await;
    g.state.lock().unwrap().profile_gateway_id = Some("other".into());
    match c.update_profile(&key, url(&alias(&g)), true).await {
        Err(Error::GatewayIdMismatch { expected, got }) => {
            assert_eq!(expected, "survival");
            assert_eq!(got, "other");
        }
        other => panic!("unexpected {:?}", other.map(|r| r.profile)),
    }
}

#[tokio::test]
async fn update_rejects_too_old() {
    let g = FakeGateway::start().await;
    let t = tempfile::tempdir().unwrap();
    let (c, key) = added(&g, &t).await;
    g.state.lock().unwrap().min_client_version = "99.0.0".into();
    assert!(matches!(
        c.update_profile(&key, url(&alias(&g)), true).await,
        Err(Error::Gateway(GatewayError::TooOld { .. }))
    ));
}

#[tokio::test]
async fn update_accepts_disabled_gateway() {
    let g = FakeGateway::start().await;
    let g2 = FakeGateway::start().await;
    g2.state.lock().unwrap().disabled = Some("作業中".into());
    let t = tempfile::tempdir().unwrap();
    let (c, key) = added(&g, &t).await;
    c.update_profile(&key, url(&g2.base), true).await.unwrap();
    assert_eq!(c.find(Some(&key)).await.unwrap().base_url, g2.base);
}

#[tokio::test]
async fn update_rejects_non_http_url() {
    let g = FakeGateway::start().await;
    let t = tempfile::tempdir().unwrap();
    let (c, key) = added(&g, &t).await;
    for u in [
        "ftp://x",
        "mc.example.com",
        "https://",
        "https://h/x?y=1",
        "https://h#a",
        "http://fe80::1",
    ] {
        assert!(
            matches!(
                c.update_profile(&key, url(u), false).await,
                Err(Error::InvalidUrl(_))
            ),
            "{u}"
        );
    }
    assert_eq!(c.find(Some(&key)).await.unwrap().base_url, g.base);
}

#[tokio::test]
async fn update_name_blank_clears_custom_name() {
    let g = FakeGateway::start().await;
    g.set_manifest(1, vec![]);
    let t = tempfile::tempdir().unwrap();
    let c = client(&t).await;
    let key = c
        .add_gateway(g.code(), Some("自分の名前".into()))
        .await
        .unwrap()
        .profile
        .key;
    let blank = ProfileUpdate {
        name: Some("  ".into()),
        ..Default::default()
    };
    let r = c.update_profile(&key, blank, false).await.unwrap();
    assert_eq!(r.profile.custom_name, None);
    assert_eq!(r.profile.name(), "みんなのサバイバル");
}

#[tokio::test]
async fn plain_http_warning_on_remote_http() {
    let g = FakeGateway::start().await;
    let t = tempfile::tempdir().unwrap();
    let (c, key) = added(&g, &t).await;
    let r = c
        .update_profile(&key, url("http://example.com"), false)
        .await
        .unwrap();
    assert!(r.plain_http_warning);
}

#[tokio::test]
async fn verified_update_refreshes_server_name() {
    let g = FakeGateway::start().await;
    let t = tempfile::tempdir().unwrap();
    let (c, key) = added(&g, &t).await;
    g.state.lock().unwrap().display_name = Some("改名後".into());
    let r = c.update_profile(&key, url(&alias(&g)), true).await.unwrap();
    assert_eq!(r.profile.server_name, "改名後");
}

#[tokio::test]
async fn rename_alone_does_not_need_the_gateway() {
    let g = FakeGateway::start().await;
    let t = tempfile::tempdir().unwrap();
    let (c, key) = added(&g, &t).await;
    c.update_profile(&key, url(&dead_url()), false)
        .await
        .unwrap();
    let rename = ProfileUpdate {
        name: Some("自分の名前".into()),
        ..Default::default()
    };
    let r = c.update_profile(&key, rename, true).await.unwrap();
    assert_eq!(r.profile.name(), "自分の名前");
}

#[tokio::test]
async fn unchanged_url_with_a_new_name_does_not_need_the_gateway() {
    let g = FakeGateway::start().await;
    let t = tempfile::tempdir().unwrap();
    let (c, key) = added(&g, &t).await;
    let dead = dead_url();
    c.update_profile(&key, url(&dead), false).await.unwrap();
    // GUI は URL も一緒に送る。URL が変わっていなければ確かめない
    let u = ProfileUpdate {
        base_url: Some(format!("{dead}/")),
        name: Some("自分の名前".into()),
        ..Default::default()
    };
    let r = c.update_profile(&key, u, true).await.unwrap();
    assert_eq!(r.profile.name(), "自分の名前");
}

#[tokio::test]
async fn url_change_onto_another_profile_is_rejected() {
    let g = FakeGateway::start().await;
    let g2 = FakeGateway::start().await;
    g2.set_manifest(1, vec![]);
    let t = tempfile::tempdir().unwrap();
    let (c, key) = added(&g, &t).await;
    c.add_gateway(g2.code(), None).await.unwrap();
    assert!(matches!(
        c.update_profile(&key, url(&g2.base), false).await,
        Err(Error::AlreadyAdded)
    ));
    assert_eq!(c.find(Some(&key)).await.unwrap().base_url, g.base);
}

#[tokio::test]
async fn plain_http_warning_only_when_the_url_changes() {
    let g = FakeGateway::start().await;
    let t = tempfile::tempdir().unwrap();
    let (c, key) = added(&g, &t).await;
    let r = c
        .update_profile(&key, url("http://example.com"), false)
        .await
        .unwrap();
    assert!(r.plain_http_warning);
    let u = ProfileUpdate {
        base_url: Some("http://example.com".into()),
        name: Some("自分の名前".into()),
        ..Default::default()
    };
    let r = c.update_profile(&key, u, false).await.unwrap();
    assert!(!r.plain_http_warning);
}
