mod common;
use common::*;
use es_client::paths::DataDir;
use es_client::{Client, Error};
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
    c.set(&r.profile.key, None, Some("別名".into()))
        .await
        .unwrap();
    assert_eq!(c.find(Some("別名")).await.unwrap().key, r.profile.key);
    c.replace_token(&r.profile.key, "es_new").await.unwrap();
    let p = c.find(None).await.unwrap();
    assert!(matches!(
        c.gateway(&p).await.unwrap().profile().await,
        Err(es_client::gateway::GatewayError::Unauthorized)
    ));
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
