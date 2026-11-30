use es_client::db::{self, Db, ProfileRow};
use es_client::paths::DataDir;
use es_core::{ItemId, Loader, Target};

fn profile(key: &str) -> ProfileRow {
    ProfileRow {
        key: key.into(),
        base_url: "https://h".into(),
        gateway_id: "survival".into(),
        display_name: "みんなのサバイバル".into(),
        target: Target {
            mc_version: "1.21.1".into(),
            loader: Loader::Fabric,
            loader_version: "0.16.5".into(),
        },
        server_address: Some("mc.example.com".into()),
        instance_id: format!("es-{key}"),
        created_at: 1,
        updated_at: 1,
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
    d.call(|c| db::choices::set(c, "k1", &ItemId::modrinth("A"), true))
        .await
        .unwrap();
    d.call(|c| db::choices::set(c, "k1", &ItemId::modrinth("B"), false))
        .await
        .unwrap();
    let ch = d.call(|c| db::choices::list(c, "k1")).await.unwrap();
    assert_eq!(ch.get(&ItemId::modrinth("A")), Some(&true));
    assert_eq!(ch.get(&ItemId::modrinth("B")), Some(&false));
    let mut p = profile("k1");
    p.display_name = "改名".into();
    d.call(move |c| db::profiles::update(c, &p)).await.unwrap();
    assert_eq!(
        d.call(|c| db::profiles::list(c)).await.unwrap()[0].display_name,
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
