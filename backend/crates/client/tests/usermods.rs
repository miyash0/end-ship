mod common;
use common::*;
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

async fn setup() -> (FakeGateway, tempfile::TempDir, Client, String) {
    let g = FakeGateway::start().await;
    // A の mod_id は "a"
    let a = g.mod_item(
        "A",
        "a.jar",
        &fabric_jar("a", "*", &[]),
        Requirement::Required,
        &[],
    );
    g.set_manifest(2, vec![a]);
    let t = tempfile::tempdir().unwrap();
    unsafe { std::env::set_var("END_SHIP_TOKEN_STORE", "file") };
    let c = Client::open(DataDir::resolve(Some(t.path().into())))
        .await
        .unwrap();
    let key = c.add_gateway(g.code(), None).await.unwrap().profile.key;
    (g, t, c, key)
}

fn state_of(mods: &[es_client::UserMod], file: &str) -> UserModState {
    mods.iter()
        .find(|m| m.file_name == file)
        .unwrap_or_else(|| panic!("{file}"))
        .state
        .clone()
}

#[tokio::test]
async fn user_mods_are_checked_and_can_be_forced() {
    let (_g, t, c, key) = setup().await;
    let src = t.path().join("src");
    std::fs::create_dir_all(&src).unwrap();
    for (file, jar) in [
        ("dup.jar", fabric_jar("a", "*", &[])),
        ("server.jar", fabric_jar("srv", "server", &[])),
        ("needs.jar", fabric_jar("needs", "*", &["zzz"])),
        ("withdep.jar", fabric_jar("withdep", "*", &["a"])),
        ("ok.jar", fabric_jar("ok", "*", &[])),
    ] {
        std::fs::write(src.join(file), jar).unwrap();
        c.add_user_mod(&key, &src.join(file)).await.unwrap();
    }
    let p = c.find(None).await.unwrap();
    let prep = c.prepare(&p, &NotRunning).await.unwrap();
    c.apply(&prep, &|_| {}).await.unwrap();

    let mods = c.user_mods(&key).await.unwrap();
    assert_eq!(state_of(&mods, "ok.jar"), UserModState::Enabled);
    assert_eq!(
        state_of(&mods, "withdep.jar"),
        UserModState::Enabled,
        "depends on a managed mod"
    );
    assert_eq!(
        state_of(&mods, "dup.jar"),
        UserModState::Disabled("duplicate_mod_id".into())
    );
    assert_eq!(
        state_of(&mods, "server.jar"),
        UserModState::Disabled("server_only".into())
    );
    assert_eq!(
        state_of(&mods, "needs.jar"),
        UserModState::Disabled("missing_dependency".into())
    );
    let inst = c.data().instance(&p.instance_id);
    let mut in_mods: Vec<String> = std::fs::read_dir(inst.join("minecraft/mods"))
        .unwrap()
        .flatten()
        .map(|e| e.file_name().into_string().unwrap())
        .collect();
    in_mods.sort();
    assert_eq!(in_mods, vec!["a.jar", "ok.jar", "withdep.jar"]);

    // それでも使う
    c.force_user_mod(&key, "dup.jar", true).await.unwrap();
    assert_eq!(
        state_of(&c.user_mods(&key).await.unwrap(), "dup.jar"),
        UserModState::Forced("duplicate_mod_id".into())
    );
    assert!(inst.join("minecraft/mods/dup.jar").exists());

    // ファイルを差し替えると、承知の選択は外れる
    std::fs::write(
        inst.join(".end-ship/user/dup.jar"),
        fabric_jar("a", "*", &["x"]),
    )
    .unwrap();
    c.recheck(&key).await.unwrap();
    assert!(matches!(
        state_of(&c.user_mods(&key).await.unwrap(), "dup.jar"),
        UserModState::Disabled(_)
    ));
    assert!(!inst.join("minecraft/mods/dup.jar").exists());

    c.remove_user_mod(&key, "ok.jar").await.unwrap();
    assert!(!inst.join(".end-ship/user/ok.jar").exists());
    assert!(!inst.join("minecraft/mods/ok.jar").exists());
}

#[tokio::test]
async fn user_mods_added_before_the_first_sync_are_listed_and_duplicates_flagged() {
    let (_g, t, c, key) = setup().await;
    let src = t.path().join("src");
    std::fs::create_dir_all(&src).unwrap();
    std::fs::write(src.join("map.jar"), fabric_jar("map", "*", &[])).unwrap();
    std::fs::write(src.join("map2.jar"), fabric_jar("map", "*", &[])).unwrap();
    c.add_user_mod(&key, &src.join("map.jar")).await.unwrap();
    assert_eq!(
        c.user_mods(&key).await.unwrap().len(),
        1,
        "listed before any sync"
    );
    c.add_user_mod(&key, &src.join("map2.jar")).await.unwrap();
    let p = c.find(None).await.unwrap();
    let prep = c.prepare(&p, &NotRunning).await.unwrap();
    c.apply(&prep, &|_| {}).await.unwrap();
    let mods = c.user_mods(&key).await.unwrap();
    let enabled = mods
        .iter()
        .filter(|m| m.state == UserModState::Enabled)
        .count();
    assert_eq!(
        enabled, 1,
        "two user mods with the same mod id: only one is used"
    );
    // 記録に無い名前は消せない
    assert!(c.remove_user_mod(&key, "../../x").await.is_err());
}

#[tokio::test]
async fn disabled_by_user_wins_over_override() {
    let (_g, t, c, key) = setup().await;
    let src = t.path().join("dup.jar");
    std::fs::write(&src, fabric_jar("a", "*", &[])).unwrap();
    c.add_user_mod(&key, &src).await.unwrap();
    let p = c.find(None).await.unwrap();
    let prep = c.prepare(&p, &NotRunning).await.unwrap();
    c.apply(&prep, &|_| {}).await.unwrap();
    c.force_user_mod(&key, "dup.jar", true).await.unwrap();
    let inst = c.data().instance(&p.instance_id);
    assert!(inst.join("minecraft/mods/dup.jar").exists());
    let mut st = es_client::state::State::load(&inst).unwrap();
    st.user.get_mut("dup.jar").unwrap().disabled_by_user = true;
    st.save(&inst).unwrap();
    c.recheck(&key).await.unwrap();
    let st = es_client::state::State::load(&inst).unwrap();
    assert!(!st.user["dup.jar"].enabled);
    assert!(!inst.join("minecraft/mods/dup.jar").exists());
}
