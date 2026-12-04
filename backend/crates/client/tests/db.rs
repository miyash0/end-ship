use es_client::db::{self, Choice, Db, ProfileRow};
use es_client::paths::DataDir;
use es_core::{ItemId, Loader, Target};

fn profile(key: &str) -> ProfileRow {
    ProfileRow {
        key: key.into(),
        base_url: "https://h".into(),
        gateway_id: "survival".into(),
        custom_name: None,
        server_name: "みんなのサバイバル".into(),
        target: Target {
            mc_version: "1.21.1".into(),
            loader: Loader::Fabric,
            loader_version: "0.16.5".into(),
        },
        server_address: Some("mc.example.com".into()),
        instance_id: format!("es-{key}"),
        created_at: 1,
        updated_at: 1,
        jvm_args_recommended: None,
        jvm_args_override: None,
    }
}

#[tokio::test]
async fn profiles_and_choices() {
    let d = Db::open_memory().unwrap();
    d.call(|c| db::profiles::insert(c, &profile("k1")))
        .await
        .unwrap();
    assert_eq!(
        d.call(|c| db::profiles::get(c, "k1")).await.unwrap(),
        Some(profile("k1"))
    );
    d.call(|c| db::choices::set(c, "k1", &ItemId::modrinth("A"), Choice::On))
        .await
        .unwrap();
    d.call(|c| db::choices::set(c, "k1", &ItemId::modrinth("B"), Choice::Off))
        .await
        .unwrap();
    let ch = d.call(|c| db::choices::list(c, "k1")).await.unwrap();
    assert_eq!(ch.get(&ItemId::modrinth("A")), Some(&Choice::On));
    assert_eq!(ch.get(&ItemId::modrinth("B")), Some(&Choice::Off));
    d.call(|c| db::choices::set(c, "k1", &ItemId::modrinth("B"), Choice::Kept))
        .await
        .unwrap();
    let ch = d.call(|c| db::choices::list(c, "k1")).await.unwrap();
    assert_eq!(ch.get(&ItemId::modrinth("B")), Some(&Choice::Kept));
    let mut p = profile("k1");
    p.custom_name = Some("改名".into());
    d.call(move |c| db::profiles::update(c, &p)).await.unwrap();
    assert_eq!(
        d.call(|c| db::profiles::list(c)).await.unwrap()[0].name(),
        "改名"
    );
    d.call(|c| db::profiles::delete(c, "k1")).await.unwrap();
    assert!(
        d.call(|c| db::choices::list(c, "k1"))
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(d.call(|c| db::profiles::get(c, "k1")).await.unwrap(), None);
}

#[tokio::test]
async fn settings() {
    let d = Db::open_memory().unwrap();
    assert_eq!(d.call(|c| db::settings::get(c, "x")).await.unwrap(), None);
    d.call(|c| db::settings::set(c, "x", "1")).await.unwrap();
    assert_eq!(
        d.call(|c| db::settings::get(c, "x"))
            .await
            .unwrap()
            .as_deref(),
        Some("1")
    );
}

#[test]
fn data_dir_layout() {
    let t = tempfile::tempdir().unwrap();
    let d = DataDir::resolve(Some(t.path().into()));
    d.ensure().unwrap();
    assert_eq!(d.db(), t.path().join("end-ship.db"));
    assert_eq!(d.instance("es-a"), t.path().join("prism/instances/es-a"));
    assert!(d.cache().is_dir() && d.logs().is_dir());
}

#[test]
fn v1_database_is_migrated() {
    let t = tempfile::tempdir().unwrap();
    let path = t.path().join("end-ship.db");
    {
        let c = rusqlite::Connection::open(&path).unwrap();
        c.execute_batch(
            "CREATE TABLE profiles (key TEXT PRIMARY KEY, base_url TEXT NOT NULL, gateway_id TEXT NOT NULL, display_name TEXT NOT NULL, target_json TEXT NOT NULL, server_address TEXT, instance_id TEXT NOT NULL UNIQUE, created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL);
             CREATE TABLE optional_choices (profile_key TEXT NOT NULL REFERENCES profiles(key) ON DELETE CASCADE, item_id TEXT NOT NULL, enabled INTEGER NOT NULL, PRIMARY KEY (profile_key, item_id));
             CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
             INSERT INTO profiles VALUES ('k1', 'https://h', 'survival', '古い名前', '{\"mc_version\":\"1.21.1\",\"loader\":\"fabric\",\"loader_version\":\"0.16.5\"}', NULL, 'es-k1', 1, 1);
             PRAGMA user_version = 1;",
        )
        .unwrap();
    }
    let rt = tokio::runtime::Runtime::new().unwrap();
    let d = Db::open(&path).unwrap();
    let p = rt
        .block_on(d.call(|c| db::profiles::get(c, "k1")))
        .unwrap()
        .unwrap();
    assert_eq!(p.server_name, "古い名前");
    assert_eq!(p.custom_name, None);
    assert_eq!(p.name(), "古い名前");
    let v: i64 = rt
        .block_on(d.call(|c| Ok(c.query_row("PRAGMA user_version", [], |r| r.get(0))?)))
        .unwrap();
    assert_eq!(v, 4);
}

#[test]
fn v2_choices_are_migrated() {
    let t = tempfile::tempdir().unwrap();
    let path = t.path().join("end-ship.db");
    {
        let d = Db::open(&path).unwrap();
        drop(d);
        let c = rusqlite::Connection::open(&path).unwrap();
        // V3 の前の形に戻す
        c.execute_batch(
            "INSERT INTO profiles (key, base_url, gateway_id, server_name, target_json, instance_id, created_at, updated_at) VALUES ('k1', 'https://h', 'survival', 'S', '{\"mc_version\":\"1.21.1\",\"loader\":\"fabric\",\"loader_version\":\"0.16.5\"}', 'es-k1', 1, 1);
             ALTER TABLE optional_choices DROP COLUMN keep;
             ALTER TABLE profiles DROP COLUMN jvm_args_recommended;
             ALTER TABLE profiles DROP COLUMN jvm_args_override;
             INSERT INTO optional_choices (profile_key, item_id, enabled) VALUES ('k1', 'modrinth:A', 1), ('k1', 'modrinth:B', 0);
             PRAGMA user_version = 2;",
        )
        .unwrap();
    }
    let rt = tokio::runtime::Runtime::new().unwrap();
    let d = Db::open(&path).unwrap();
    let ch = rt.block_on(d.call(|c| db::choices::list(c, "k1"))).unwrap();
    assert_eq!(ch.get(&ItemId::modrinth("A")), Some(&Choice::On));
    assert_eq!(ch.get(&ItemId::modrinth("B")), Some(&Choice::Off));
}

#[test]
fn v3_profiles_get_null_jvm_args() {
    let t = tempfile::tempdir().unwrap();
    let path = t.path().join("end-ship.db");
    {
        let d = Db::open(&path).unwrap();
        drop(d);
        let c = rusqlite::Connection::open(&path).unwrap();
        c.execute_batch(
            "INSERT INTO profiles (key, base_url, gateway_id, server_name, target_json, instance_id, created_at, updated_at) VALUES ('k1', 'https://h', 'survival', 'S', '{\"mc_version\":\"1.21.1\",\"loader\":\"fabric\",\"loader_version\":\"0.16.5\"}', 'es-k1', 1, 1);
             ALTER TABLE profiles DROP COLUMN jvm_args_recommended;
             ALTER TABLE profiles DROP COLUMN jvm_args_override;
             PRAGMA user_version = 3;",
        )
        .unwrap();
    }
    let rt = tokio::runtime::Runtime::new().unwrap();
    let d = Db::open(&path).unwrap();
    let p = rt
        .block_on(d.call(|c| db::profiles::get(c, "k1")))
        .unwrap()
        .unwrap();
    assert_eq!(p.jvm_args_recommended, None);
    assert_eq!(p.jvm_args_override, None);
}

#[test]
fn effective_jvm_args_prefers_the_override_even_when_empty() {
    let mut p = profile("k1");
    assert_eq!(p.effective_jvm_args(), "");
    p.jvm_args_recommended = Some("-Xmx4G".into());
    assert_eq!(p.effective_jvm_args(), "-Xmx4G");
    p.jvm_args_override = Some("-Xmx6G".into());
    assert_eq!(p.effective_jvm_args(), "-Xmx6G");
    p.jvm_args_override = Some(String::new());
    assert_eq!(p.effective_jvm_args(), "");
}

#[tokio::test]
async fn jvm_args_override_is_saved_and_cleared() {
    let d = Db::open_memory().unwrap();
    d.call(|c| db::profiles::insert(c, &profile("k1")))
        .await
        .unwrap();
    d.call(|c| db::profiles::set_jvm_args_override(c, "k1", Some("")))
        .await
        .unwrap();
    let p = d
        .call(|c| db::profiles::get(c, "k1"))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(p.jvm_args_override.as_deref(), Some(""));
    d.call(|c| db::profiles::set_jvm_args_override(c, "k1", None))
        .await
        .unwrap();
    let p = d
        .call(|c| db::profiles::get(c, "k1"))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(p.jvm_args_override, None);
}
