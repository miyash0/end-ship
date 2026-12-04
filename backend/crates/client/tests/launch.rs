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
async fn status_refreshes_server_name_and_address() {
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
    {
        let mut s = g.state.lock().unwrap();
        s.display_name = Some("新しい名前".into());
        s.server_address = Some(Some("new.example.com".into()));
    }
    c.status(&key).await.unwrap();
    let p = c.find(Some(&key)).await.unwrap();
    assert_eq!(p.server_name, "新しい名前");
    assert_eq!(p.server_address.as_deref(), Some("new.example.com"));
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
    c.apply(&prepared, &|_| {}).await.unwrap();
    let p = c.find(Some(&key)).await.unwrap();
    assert_eq!(p.custom_name.as_deref(), Some("自分の名前"));
}

#[tokio::test]
async fn prepare_refreshes_server_address_without_sync() {
    let (g, _t, c, key) = setup().await;
    let r = Recorder::default();
    c.launch(&key, LaunchOptions::default(), &r, &|_| {})
        .await
        .unwrap();
    {
        let mut s = g.state.lock().unwrap();
        s.server_address = Some(Some("new.example.com".into()));
        s.display_name = Some("新しい名前".into());
    }
    let p = c.find(Some(&key)).await.unwrap();
    let prepared = c.prepare(&p, &r).await.unwrap();
    assert!(prepared.plan.download.is_empty());
    assert_eq!(
        prepared.profile.server_address.as_deref(),
        Some("new.example.com")
    );
    let p = c.find(Some(&key)).await.unwrap();
    assert_eq!(p.server_address.as_deref(), Some("new.example.com"));
    assert_eq!(p.server_name, "新しい名前");
    c.start(&p, &r).await.unwrap();
    assert_eq!(
        r.launched.lock().unwrap()[1].1.as_deref(),
        Some("new.example.com")
    );
}

#[tokio::test]
async fn prepare_clears_removed_server_address() {
    let (g, _t, c, key) = setup().await;
    g.state.lock().unwrap().server_address = Some(None);
    let p = c.find(Some(&key)).await.unwrap();
    c.prepare(&p, &Recorder::default()).await.unwrap();
    assert_eq!(c.find(Some(&key)).await.unwrap().server_address, None);
}

#[tokio::test]
async fn unreachable_gateway_keeps_recorded_address() {
    let (g, _t, c, key) = setup().await;
    let r = Recorder::default();
    c.launch(&key, LaunchOptions::default(), &r, &|_| {})
        .await
        .unwrap();
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    c.update_profile(&key, url(&format!("http://127.0.0.1:{port}")), false)
        .await
        .unwrap();
    g.state.lock().unwrap().server_address = Some(Some("new.example.com".into()));
    let out = c
        .launch(&key, LaunchOptions::default(), &r, &|_| {})
        .await
        .unwrap();
    assert!(out.offline_fallback);
    let p = c.find(Some(&key)).await.unwrap();
    assert_eq!(p.server_address.as_deref(), Some("mc.example.com"));
    assert_eq!(
        r.launched.lock().unwrap()[1].1.as_deref(),
        Some("mc.example.com")
    );
}

#[tokio::test]
async fn apply_keeps_newer_server_address() {
    let (g, _t, c, key) = setup().await;
    let r = Recorder::default();
    let p = c.find(Some(&key)).await.unwrap();
    let prepared = c.prepare(&p, &r).await.unwrap();
    g.state.lock().unwrap().server_address = Some(Some("new.example.com".into()));
    c.status(&key).await.unwrap();
    c.apply(&prepared, &|_| {}).await.unwrap();
    let p = c.find(Some(&key)).await.unwrap();
    assert_eq!(p.server_address.as_deref(), Some("new.example.com"));
}

#[tokio::test]
async fn add_records_the_recommended_java_arguments() {
    let g = FakeGateway::start().await;
    g.set_manifest(1, vec![]);
    g.state.lock().unwrap().jvm_args = Some("-Xmx4G".into());
    let t = tempfile::tempdir().unwrap();
    unsafe { std::env::set_var("END_SHIP_TOKEN_STORE", "file") };
    let c = Client::open(DataDir::resolve(Some(t.path().into())))
        .await
        .unwrap();
    let p = c.add_gateway(g.code(), None).await.unwrap().profile;
    assert_eq!(p.jvm_args_recommended.as_deref(), Some("-Xmx4G"));
    assert_eq!(p.jvm_args_override, None);
}

#[tokio::test]
async fn prepare_reports_a_changed_recommendation_once() {
    let (g, _t, c, key) = setup().await;
    let r = Recorder::default();
    let p = c.find(Some(&key)).await.unwrap();
    assert!(c.prepare(&p, &r).await.unwrap().jvm_args_change.is_none());

    g.state.lock().unwrap().jvm_args = Some("-Xmx4G -A".into());
    c.status(&key).await.unwrap();
    let p = c.find(Some(&key)).await.unwrap();
    let ch = c.prepare(&p, &r).await.unwrap().jvm_args_change.unwrap();
    assert_eq!((ch.from.as_str(), ch.to.as_str()), ("", "-Xmx4G -A"));
    let p = c.find(Some(&key)).await.unwrap();
    assert_eq!(p.jvm_args_recommended.as_deref(), Some("-Xmx4G -A"));
    assert!(c.prepare(&p, &r).await.unwrap().jvm_args_change.is_none());

    g.state.lock().unwrap().jvm_args = None;
    let p = c.find(Some(&key)).await.unwrap();
    let ch = c.prepare(&p, &r).await.unwrap().jvm_args_change.unwrap();
    assert_eq!((ch.from.as_str(), ch.to.as_str()), ("-Xmx4G -A", ""));
    assert_eq!(c.find(Some(&key)).await.unwrap().jvm_args_recommended, None);
}

#[tokio::test]
async fn jvm_args_override_is_saved_and_survives_a_sync() {
    let (g, _t, c, key) = setup().await;
    c.set_jvm_args_override(&key, Some("-Xmx6G")).await.unwrap();
    g.state.lock().unwrap().jvm_args = Some("-Xmx4G".into());
    let p = c.find(Some(&key)).await.unwrap();
    c.prepare(&p, &Recorder::default()).await.unwrap();
    let p = c.find(Some(&key)).await.unwrap();
    assert_eq!(p.jvm_args_override.as_deref(), Some("-Xmx6G"));
    assert_eq!(p.effective_jvm_args(), "-Xmx6G");
    c.set_jvm_args_override(&key, None).await.unwrap();
    assert_eq!(
        c.find(Some(&key)).await.unwrap().effective_jvm_args(),
        "-Xmx4G"
    );
}

fn cfg(c: &Client, key: &str) -> std::collections::BTreeMap<String, String> {
    let p = futures_lite_block(c.find(Some(key)));
    let inst = c.data().instance(&p.instance_id);
    std::fs::read_to_string(inst.join("instance.cfg"))
        .unwrap()
        .lines()
        .filter_map(|l| l.split_once('='))
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

fn futures_lite_block<T>(f: impl std::future::Future<Output = es_client::error::Result<T>>) -> T {
    tokio::task::block_in_place(|| tokio::runtime::Handle::current().block_on(f)).unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn sync_writes_the_recommendation_and_the_override_wins() {
    let (g, _t, c, key) = setup().await;
    g.state.lock().unwrap().jvm_args = Some("-Xms1G -Xmx4G -XX:+UseG1GC".into());
    let r = Recorder::default();
    let p = c.find(Some(&key)).await.unwrap();
    let prepared = c.prepare(&p, &r).await.unwrap();
    c.apply(&prepared, &|_| {}).await.unwrap();
    let v = cfg(&c, &key);
    assert_eq!(v["JvmArgs"], "-Xms1G -Xmx4G -XX:+UseG1GC");
    assert_eq!(v["MaxMemAlloc"], "4096");

    c.set_jvm_args_override(&key, Some("-Xmx6G")).await.unwrap();
    c.sync_instance_config(&key).await.unwrap();
    let v = cfg(&c, &key);
    assert_eq!(v["JvmArgs"], "-Xmx6G");
    assert!(!v.contains_key("MinMemAlloc"));

    c.set_jvm_args_override(&key, Some("")).await.unwrap();
    c.sync_instance_config(&key).await.unwrap();
    assert!(!cfg(&c, &key).contains_key("JvmArgs"));
    assert!(!cfg(&c, &key).contains_key("OverrideJavaArgs"));
}

#[tokio::test(flavor = "multi_thread")]
async fn start_does_not_touch_the_jvm_keys_and_unsynced_writes_nothing() {
    let (g, _t, c, key) = setup().await;
    g.state.lock().unwrap().jvm_args = Some("-Xmx4G".into());
    c.set_jvm_args_override(&key, Some("-A")).await.unwrap();
    c.sync_instance_config(&key).await.unwrap();
    let p = c.find(Some(&key)).await.unwrap();
    assert!(
        !c.data()
            .instance(&p.instance_id)
            .join("instance.cfg")
            .exists()
    );

    let r = Recorder::default();
    c.launch(&key, LaunchOptions::default(), &r, &|_| {})
        .await
        .unwrap();
    assert_eq!(cfg(&c, &key)["JvmArgs"], "-A");
    c.set_jvm_args_override(&key, Some("-B")).await.unwrap();
    let p = c.find(Some(&key)).await.unwrap();
    c.start(&p, &r).await.unwrap();
    assert_eq!(cfg(&c, &key)["JvmArgs"], "-A");
}

#[tokio::test(flavor = "multi_thread")]
async fn saving_with_the_gateway_gone_uses_the_stored_recommendation() {
    let (g, _t, c, key) = setup().await;
    g.state.lock().unwrap().jvm_args = Some("-Xmx4G".into());
    c.launch(
        &key,
        LaunchOptions::default(),
        &Recorder::default(),
        &|_| {},
    )
    .await
    .unwrap();
    c.set_jvm_args_override(&key, Some("-A")).await.unwrap();
    c.sync_instance_config(&key).await.unwrap();
    assert_eq!(cfg(&c, &key)["JvmArgs"], "-A");
    drop(g);
    c.set_jvm_args_override(&key, None).await.unwrap();
    c.sync_instance_config(&key).await.unwrap();
    assert_eq!(cfg(&c, &key)["JvmArgs"], "-Xmx4G");
}
