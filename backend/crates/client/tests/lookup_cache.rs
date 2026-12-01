//! ユーザ MOD の照合結果のキャッシュ。Modrinth の URL はプロセス全体の環境変数で決まるので、
//! ほかのテストと取り合わないよう、このファイルの場面は 1 つのテストにまとめる
mod common;
use std::time::{Duration, Instant};

use common::*;
use es_client::launch::LaunchOptions;
use es_client::paths::DataDir;
use es_client::prism::LaunchBackend;
use es_client::{Client, UserModState};
use es_core::Requirement;

struct NotRunning;
impl LaunchBackend for NotRunning {
    fn launch(&self, _: &str, _: Option<&str>) -> es_client::error::Result<()> {
        Ok(())
    }
    fn is_running(&self, _: &std::path::Path) -> bool {
        false
    }
}

async fn open(dir: &std::path::Path, modrinth: &str) -> Client {
    unsafe {
        std::env::set_var("END_SHIP_TOKEN_STORE", "file");
        std::env::set_var("END_SHIP_MODRINTH_URL", modrinth);
    }
    Client::open(DataDir::resolve(Some(dir.into())))
        .await
        .unwrap()
}

fn state_of(mods: &[es_client::UserMod], file: &str) -> UserModState {
    mods.iter()
        .find(|m| m.file_name == file)
        .unwrap()
        .state
        .clone()
}

#[tokio::test]
async fn user_mod_lookups_are_cached() {
    let g = FakeGateway::start().await;
    let a = g.mod_item("A", "a.jar", b"A1", Requirement::Required, &[]);
    g.set_manifest(1, vec![a]);
    // Modrinth では dup.jar が Gateway の A と同じプロジェクトの版
    let dup = fabric_jar("dupmod", "*", &[]);
    let mut fm = es_modrinth::fake::FakeModrinth::new();
    fm.add_version(
        es_modrinth::fake::version("A-v1", "A", "1.0", &["fabric"], &["1.21.1"]),
        dup.clone(),
    );
    let modrinth = fm.start().await;

    let t = tempfile::tempdir().unwrap();
    let data = t.path().join("data");
    let c = open(&data, &modrinth.base_url()).await;
    let key = c.add_gateway(g.code(), None).await.unwrap().profile.key;
    c.launch(&key, LaunchOptions::default(), &NotRunning, &|_| {})
        .await
        .unwrap();
    assert_eq!(modrinth.version_files_calls(), 0, "no user mods, no lookup");

    let src = t.path().join("src");
    std::fs::create_dir_all(&src).unwrap();
    std::fs::write(src.join("dup.jar"), &dup).unwrap();
    std::fs::write(src.join("unknown.jar"), fabric_jar("unknownmod", "*", &[])).unwrap();
    c.add_user_mod(&key, &src.join("dup.jar")).await.unwrap();
    assert_eq!(modrinth.version_files_calls(), 1);
    c.add_user_mod(&key, &src.join("unknown.jar"))
        .await
        .unwrap();
    assert_eq!(
        modrinth.version_files_calls(),
        2,
        "only the new jar is looked up"
    );
    c.recheck(&key).await.unwrap();
    assert_eq!(
        modrinth.version_files_calls(),
        2,
        "known and unknown jars are both remembered"
    );
    assert_eq!(
        state_of(&c.user_mods(&key).await.unwrap(), "dup.jar"),
        UserModState::Disabled("duplicate_mod_id".into())
    );

    let p = c.find(Some(&key)).await.unwrap();
    let cache = c
        .data()
        .instance(&p.instance_id)
        .join(".end-ship/modrinth-lookup.json");
    let read = || -> serde_json::Value {
        serde_json::from_str(&std::fs::read_to_string(&cache).unwrap()).unwrap()
    };

    // 7 日より前に照合した結果は、まとめて問い合わせ直す
    let mut v = read();
    for e in v.as_object_mut().unwrap().values_mut() {
        e["checked_at"] = serde_json::json!(0);
    }
    std::fs::write(&cache, v.to_string()).unwrap();
    c.recheck(&key).await.unwrap();
    assert_eq!(
        modrinth.version_files_calls(),
        3,
        "stale entries are looked up again"
    );
    for e in read().as_object().unwrap().values() {
        assert!(e["checked_at"].as_u64().unwrap() > 0, "{e}");
    }

    // 壊れたキャッシュは空として扱い、照合し直して書き直す
    std::fs::write(&cache, "{").unwrap();
    c.recheck(&key).await.unwrap();
    assert_eq!(modrinth.version_files_calls(), 4);
    assert_eq!(read().as_object().unwrap().len(), 2);
    assert_eq!(
        state_of(&c.user_mods(&key).await.unwrap(), "dup.jar"),
        UserModState::Disabled("duplicate_mod_id".into())
    );

    // 応答しない Modrinth（接続は受けるが返事をしない）でも待たされず、判定も変わらない
    let silent = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let c = open(&data, &format!("http://{}", silent.local_addr().unwrap())).await;
    let started = Instant::now();
    c.recheck(&key).await.unwrap();
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "{:?}",
        started.elapsed()
    );
    assert_eq!(
        state_of(&c.user_mods(&key).await.unwrap(), "dup.jar"),
        UserModState::Disabled("duplicate_mod_id".into())
    );

    // まだ照合していない jar を足したときに Modrinth が応答しなくても、待つのは最初の 1 回だけ
    std::fs::write(src.join("fresh.jar"), fabric_jar("freshmod", "*", &[])).unwrap();
    c.add_user_mod(&key, &src.join("fresh.jar")).await.unwrap();
    let started = Instant::now();
    c.recheck(&key).await.unwrap();
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "{:?}",
        started.elapsed()
    );
    c.remove_user_mod(&key, "fresh.jar").await.unwrap();

    // user/ から消した jar はキャッシュからも消える
    c.remove_user_mod(&key, "unknown.jar").await.unwrap();
    let text = std::fs::read_to_string(&cache).unwrap();
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(v.as_object().unwrap().len(), 1, "{text}");
}
