mod common;
use std::path::Path;
use std::sync::Mutex;

use common::*;
use es_client::launch::LaunchOptions;
use es_client::paths::DataDir;
use es_client::prism::LaunchBackend;
use es_client::{Client, Error, ProfileUpdate};

fn url(u: &str) -> ProfileUpdate {
    ProfileUpdate {
        base_url: Some(u.into()),
        ..Default::default()
    }
}
use es_core::Requirement;

#[derive(Default)]
struct Recorder {
    launched: Mutex<Vec<(String, Option<String>)>>,
    running: bool,
}

impl LaunchBackend for Recorder {
    fn launch(&self, id: &str, server: Option<&str>) -> es_client::error::Result<()> {
        self.launched
            .lock()
            .unwrap()
            .push((id.into(), server.map(Into::into)));
        Ok(())
    }
    fn is_running(&self, _: &Path) -> bool {
        self.running
    }
}

async fn setup() -> (FakeGateway, tempfile::TempDir, Client, String) {
    let g = FakeGateway::start().await;
    let a = g.mod_item("A", "a.jar", b"A1", Requirement::Required, &[]);
    g.set_manifest(2, vec![a]);
    let t = tempfile::tempdir().unwrap();
    unsafe { std::env::set_var("END_SHIP_TOKEN_STORE", "file") };
    let c = Client::open(DataDir::resolve(Some(t.path().into())))
        .await
        .unwrap();
    let key = c.add_gateway(g.code(), None).await.unwrap().profile.key;
    (g, t, c, key)
}

#[tokio::test]
async fn launch_syncs_then_starts() {
    let (_g, _t, c, key) = setup().await;
    let r = Recorder::default();
    c.launch(&key, LaunchOptions::default(), &r, &|_| {})
        .await
        .unwrap();
    let p = c.find(None).await.unwrap();
    let inst = c.data().instance(&p.instance_id);
    assert!(inst.join("minecraft/mods/a.jar").exists());
    assert!(inst.join("mmc-pack.json").exists());
    assert_eq!(
        r.launched.lock().unwrap()[0],
        (p.instance_id.clone(), Some("mc.example.com".into()))
    );
    let st = c.status(&key).await.unwrap();
    assert_eq!(st.local_revision, 2);
}

#[tokio::test]
async fn disabled_gateway_does_not_launch_even_offline_fallback() {
    let (g, _t, c, key) = setup().await;
    let r = Recorder::default();
    c.launch(&key, LaunchOptions::default(), &r, &|_| {})
        .await
        .unwrap();
    g.state.lock().unwrap().disabled = Some("メンテナンス".into());
    let e = c
        .launch(&key, LaunchOptions::default(), &r, &|_| {})
        .await
        .unwrap_err();
    assert!(
        matches!(e, Error::Gateway(es_client::gateway::GatewayError::Disabled(m)) if m == "メンテナンス")
    );
    assert_eq!(r.launched.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn unreachable_gateway_launches_last_synced_state() {
    let (g, _t, c, key) = setup().await;
    let r = Recorder::default();
    // 一度も同期していなければ起動できない
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    c.update_profile(&key, url(&format!("http://127.0.0.1:{port}")), false)
        .await
        .unwrap();
    assert!(matches!(
        c.launch(&key, LaunchOptions::default(), &r, &|_| {}).await,
        Err(Error::NeverSynced)
    ));
    c.update_profile(&key, url(&g.base), false).await.unwrap();
    c.launch(&key, LaunchOptions::default(), &r, &|_| {})
        .await
        .unwrap();
    c.update_profile(&key, url(&format!("http://127.0.0.1:{port}")), false)
        .await
        .unwrap();
    let out = c
        .launch(&key, LaunchOptions::default(), &r, &|_| {})
        .await
        .unwrap();
    assert!(out.offline_fallback);
    assert_eq!(r.launched.lock().unwrap().len(), 2);
}

#[tokio::test]
async fn offline_does_not_contact_gateway() {
    let (g, _t, c, key) = setup().await;
    let r = Recorder::default();
    c.launch(&key, LaunchOptions::default(), &r, &|_| {})
        .await
        .unwrap();
    let calls = g.state.lock().unwrap().manifest_calls;
    c.launch(
        &key,
        LaunchOptions {
            offline: true,
            no_sync: false,
        },
        &r,
        &|_| {},
    )
    .await
    .unwrap();
    assert_eq!(g.state.lock().unwrap().manifest_calls, calls);
    assert_eq!(r.launched.lock().unwrap().len(), 2);
}

#[tokio::test]
async fn running_game_blocks_sync_and_launch() {
    let (g, _t, c, key) = setup().await;
    let r = Recorder {
        running: true,
        ..Default::default()
    };
    assert!(matches!(
        c.launch(&key, LaunchOptions::default(), &r, &|_| {}).await,
        Err(Error::GameRunning)
    ));
    assert!(r.launched.lock().unwrap().is_empty());
    assert_eq!(g.state.lock().unwrap().manifest_calls, 0);
}

#[tokio::test]
async fn offline_launch_is_refused_after_the_gateway_said_disabled() {
    let (g, _t, c, key) = setup().await;
    let r = Recorder::default();
    c.launch(&key, LaunchOptions::default(), &r, &|_| {})
        .await
        .unwrap();
    g.state.lock().unwrap().disabled = Some("停止中".into());
    assert!(
        c.launch(&key, LaunchOptions::default(), &r, &|_| {})
            .await
            .is_err()
    );
    let e = c
        .launch(
            &key,
            LaunchOptions {
                offline: true,
                no_sync: false,
            },
            &r,
            &|_| {},
        )
        .await
        .unwrap_err();
    assert!(
        matches!(e, Error::Gateway(es_client::gateway::GatewayError::Disabled(m)) if m == "停止中")
    );
    assert_eq!(r.launched.lock().unwrap().len(), 1);
    // 有効に戻れば、また起動できる
    g.state.lock().unwrap().disabled = None;
    c.launch(&key, LaunchOptions::default(), &r, &|_| {})
        .await
        .unwrap();
    c.launch(
        &key,
        LaunchOptions {
            offline: true,
            no_sync: false,
        },
        &r,
        &|_| {},
    )
    .await
    .unwrap();
}

#[tokio::test]
async fn status_refreshes_server_name_only() {
    let g = FakeGateway::start().await;
    g.set_manifest(1, vec![]);
    let t = tempfile::tempdir().unwrap();
    unsafe { std::env::set_var("END_SHIP_TOKEN_STORE", "file") };
    let c = Client::open(DataDir::resolve(Some(t.path().into())))
        .await
        .unwrap();
    let key = c
        .add_gateway(g.code(), Some("自分の名前".into()))
        .await
        .unwrap()
        .profile
        .key;
    g.state.lock().unwrap().display_name = Some("新しい名前".into());
    c.status(&key).await.unwrap();
    let p = c.find(Some(&key)).await.unwrap();
    assert_eq!(p.server_name, "新しい名前");
    assert_eq!(p.custom_name.as_deref(), Some("自分の名前"));
    assert_eq!(p.name(), "自分の名前");
}

#[tokio::test]
async fn edits_during_a_sync_are_kept() {
    let (g, _t, c, key) = setup().await;
    let p = c.find(Some(&key)).await.unwrap();
    let r = Recorder::default();
    let prepared = c.prepare(&p, &r).await.unwrap();
    // 同期の途中で、利用者が設定画面から名前と接続先を変える
    let edit = ProfileUpdate {
        base_url: Some(format!("{}/", g.base)),
        name: Some("自分の名前".into()),
        ..Default::default()
    };
    c.update_profile(&key, edit, false).await.unwrap();
    g.state.lock().unwrap().display_name = Some("新しい名前".into());
    let prepared = es_client::launch::Prepared {
        remote: c.gateway(&p).await.unwrap().profile().await.unwrap(),
        ..prepared
    };
    c.apply(&prepared, &|_| {}).await.unwrap();
    let p = c.find(Some(&key)).await.unwrap();
    assert_eq!(p.custom_name.as_deref(), Some("自分の名前"));
    assert_eq!(p.server_name, "新しい名前");
}
