mod common;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use common::*;
use es_client::db::Choice;
use es_client::gateway::GatewayClient;
use es_client::mods::{self, Applied, ModState};
use es_client::paths::DataDir;
use es_client::prism::LaunchBackend;
use es_client::state::State;
use es_client::sync;
use es_client::{Client, Error};
use es_core::*;

struct NotRunning;
impl LaunchBackend for NotRunning {
    fn launch(&self, _: &str, _: Option<&str>) -> es_client::error::Result<()> {
        Ok(())
    }
    fn is_running(&self, _: &Path) -> bool {
        false
    }
}

fn dep(mut i: Item) -> Item {
    i.reason = InstallReason::Dependency;
    i
}

/// 必須 A（依存 B）、任意 X（依存 Y）
fn items(g: &FakeGateway, x: &[u8]) -> Vec<Item> {
    vec![
        g.mod_item("A", "a.jar", b"A1", Requirement::Required, &["B"]),
        dep(g.mod_item("B", "b.jar", b"B1", Requirement::Required, &[])),
        g.mod_item("X", "x.jar", x, Requirement::Optional, &["Y"]),
        dep(g.mod_item("Y", "y.jar", b"Y1", Requirement::Optional, &[])),
    ]
}

async fn setup() -> (FakeGateway, tempfile::TempDir, Client, String) {
    let g = FakeGateway::start().await;
    g.set_manifest(1, items(&g, b"X1"));
    let t = tempfile::tempdir().unwrap();
    unsafe { std::env::set_var("END_SHIP_TOKEN_STORE", "file") };
    let c = Client::open(DataDir::resolve(Some(t.path().into())))
        .await
        .unwrap();
    let key = c.add_gateway(g.code(), None).await.unwrap().profile.key;
    (g, t, c, key)
}

async fn sync_now(c: &Client, key: &str) {
    let p = c.find(Some(key)).await.unwrap();
    let prep = c.prepare(&p, &NotRunning).await.unwrap();
    c.apply(&prep, &|_| {}).await.unwrap();
}

async fn inst(c: &Client, key: &str) -> PathBuf {
    let p = c.find(Some(key)).await.unwrap();
    c.data().instance(&p.instance_id)
}

fn names(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .map(|r| {
            r.flatten()
                .map(|e| e.file_name().into_string().unwrap())
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

fn x() -> ItemId {
    ItemId::modrinth("X")
}

#[tokio::test]
async fn disable_and_enable_apply_now_without_download() {
    let (g, _t, c, key) = setup().await;
    c.set_optional(&key, &x(), Choice::On).await.unwrap();
    sync_now(&c, &key).await;
    let i = inst(&c, &key).await;
    let hits = g.state.lock().unwrap().cdn_hits;
    assert_eq!(
        c.set_optional(&key, &x(), Choice::Kept).await.unwrap(),
        Applied::Now
    );
    assert_eq!(names(&i.join("minecraft/mods")), vec!["a.jar", "b.jar"]);
    assert_eq!(
        c.set_optional(&key, &x(), Choice::On).await.unwrap(),
        Applied::Now
    );
    assert_eq!(
        names(&i.join("minecraft/mods")),
        vec!["a.jar", "b.jar", "x.jar", "y.jar"]
    );
    assert_eq!(g.state.lock().unwrap().cdn_hits, hits);
}

#[tokio::test]
async fn install_is_reserved() {
    let (_g, _t, c, key) = setup().await;
    sync_now(&c, &key).await;
    assert_eq!(
        c.set_optional(&key, &x(), Choice::On).await.unwrap(),
        Applied::Reserved
    );
    let i = inst(&c, &key).await;
    assert_eq!(names(&i.join("minecraft/mods")), vec!["a.jar", "b.jar"]);
    c.recheck(&key).await.unwrap();
    sync_now(&c, &key).await;
    assert_eq!(
        names(&i.join("minecraft/mods")),
        vec!["a.jar", "b.jar", "x.jar", "y.jar"]
    );
}

#[tokio::test]
async fn enable_after_update_is_reserved() {
    let (g, _t, c, key) = setup().await;
    c.set_optional(&key, &x(), Choice::On).await.unwrap();
    sync_now(&c, &key).await;
    c.set_optional(&key, &x(), Choice::Kept).await.unwrap();
    g.set_manifest(2, items(&g, b"X2"));
    sync_now(&c, &key).await;
    let i = inst(&c, &key).await;
    assert!(!names(&i.join(".end-ship/managed")).contains(&"x.jar".to_string()));
    assert_eq!(
        c.set_optional(&key, &x(), Choice::On).await.unwrap(),
        Applied::Reserved
    );
}

#[tokio::test]
async fn remove_deletes_the_file_now() {
    let (_g, _t, c, key) = setup().await;
    c.set_optional(&key, &x(), Choice::On).await.unwrap();
    sync_now(&c, &key).await;
    c.set_optional(&key, &x(), Choice::Kept).await.unwrap();
    assert_eq!(
        c.set_optional(&key, &x(), Choice::Off).await.unwrap(),
        Applied::Now
    );
    let i = inst(&c, &key).await;
    assert_eq!(names(&i.join(".end-ship/managed")), vec!["a.jar", "b.jar"]);
    assert!(State::load(&i).unwrap().kept.is_empty());
}

#[tokio::test]
async fn toggling_while_running_changes_nothing() {
    let (_g, _t, c, key) = setup().await;
    c.set_optional(&key, &x(), Choice::On).await.unwrap();
    sync_now(&c, &key).await;
    let game = es_client::state::game_dir(&inst(&c, &key).await);
    let mut child = std::process::Command::new("sleep")
        .arg("30")
        .current_dir(&game)
        .spawn()
        .unwrap();
    let r = c.set_optional(&key, &x(), Choice::Kept).await;
    child.kill().unwrap();
    let _ = child.wait();
    assert!(matches!(r, Err(Error::GameRunning)));
    assert_eq!(c.choices(&key).await.unwrap().get(&x()), Some(&Choice::On));
}

#[tokio::test]
async fn never_synced_only_records() {
    let (_g, _t, c, key) = setup().await;
    assert_eq!(
        c.set_optional(&key, &x(), Choice::On).await.unwrap(),
        Applied::Recorded
    );
    let n = mods::counts(None, None, &State::default(), &BTreeMap::new());
    assert!(n.required.is_none() && n.optional.is_none());
}

#[tokio::test]
async fn user_mod_disable_applies_now() {
    let (_g, t, c, key) = setup().await;
    sync_now(&c, &key).await;
    let src = t.path().join("ok.jar");
    std::fs::write(&src, fabric_jar("ok", "*", &[])).unwrap();
    c.add_user_mod(&key, &src).await.unwrap();
    let i = inst(&c, &key).await;
    assert!(i.join("minecraft/mods/ok.jar").exists());
    c.set_user_mod_disabled(&key, "ok.jar", true).await.unwrap();
    assert!(!i.join("minecraft/mods/ok.jar").exists());
    c.set_user_mod_disabled(&key, "ok.jar", false)
        .await
        .unwrap();
    assert!(i.join("minecraft/mods/ok.jar").exists());
}

#[tokio::test]
async fn counts_and_stale_flags() {
    let (g, _t, c, key) = setup().await;
    sync_now(&c, &key).await;
    let i = inst(&c, &key).await;
    let saved = sync::load_manifest(&i).unwrap().unwrap();
    let st = State::load(&i).unwrap();
    let none = BTreeMap::new();
    let n = mods::counts(Some(&saved), Some(&saved), &st, &none);
    let r = n.required.unwrap();
    assert_eq!((r.local, r.explicit, r.deps), (2, 1, 1));
    let o = n.optional.unwrap();
    assert_eq!((o.local, o.explicit, o.deps), (0, 1, 1));
    assert!(!n.required_stale && !n.optional_stale);
    let mut latest_items = items(&g, b"X1");
    latest_items[0] = g.mod_item("A", "a.jar", b"A2", Requirement::Required, &["B"]);
    g.set_manifest(2, latest_items);
    let gw = GatewayClient::new(&g.base, "survival", TOKEN);
    let latest = gw.manifest().await.unwrap();
    let n = mods::counts(Some(&saved), Some(&latest), &st, &none);
    assert!(n.required_stale && !n.optional_stale);
    let on: BTreeMap<_, _> = [(x(), Choice::On)].into();
    let n = mods::counts(Some(&saved), Some(&saved), &st, &on);
    assert!(n.optional_stale);
    assert_eq!(n.optional.unwrap().local, 1);
}

#[tokio::test]
async fn inspector_shows_versions_and_dependencies() {
    let (_g, _t, c, key) = setup().await;
    c.set_optional(&key, &x(), Choice::On).await.unwrap();
    sync_now(&c, &key).await;
    let v = c.inspector(&key).await.unwrap();
    assert!(v.live);
    let xv = v.optional.iter().find(|m| m.title == "X").unwrap();
    assert!(!xv.dependency);
    assert_eq!(xv.title, "X");
    assert_eq!(xv.version.as_deref(), Some("1.0"));
    assert_eq!(xv.depends_on, vec!["Y".to_string()]);
    assert_eq!(xv.state, ModState::On);
    let b = v.required.iter().find(|m| m.title == "B").unwrap();
    assert!(b.dependency);
    assert_eq!(b.used_by, vec!["A".to_string()]);
    c.set_optional(&key, &x(), Choice::Kept).await.unwrap();
    let v = c.inspector(&key).await.unwrap();
    let xv = v.optional.iter().find(|m| m.title == "X").unwrap();
    assert_eq!(xv.state, ModState::Kept);
    assert_eq!(v.kept_bytes, 4, "x.jar and y.jar are 2 bytes each");
}

#[tokio::test]
async fn enabling_a_kept_mod_is_not_blocked_by_another_reservation() {
    let (g, _t, c, key) = setup().await;
    let mut it = items(&g, b"X1");
    it.push(g.mod_item("J", "j.jar", b"J1", Requirement::Optional, &[]));
    g.set_manifest(1, it);
    c.set_optional(&key, &x(), Choice::On).await.unwrap();
    sync_now(&c, &key).await;
    c.set_optional(&key, &x(), Choice::Kept).await.unwrap();
    let j = ItemId::modrinth("J");
    assert_eq!(
        c.set_optional(&key, &j, Choice::On).await.unwrap(),
        Applied::Reserved
    );
    assert_eq!(
        c.set_optional(&key, &x(), Choice::On).await.unwrap(),
        Applied::Now
    );
    let i = inst(&c, &key).await;
    assert!(i.join("minecraft/mods/x.jar").exists());
}

#[tokio::test]
async fn kept_files_are_not_downloaded_again_at_sync() {
    let (g, _t, c, key) = setup().await;
    c.set_optional(&key, &x(), Choice::On).await.unwrap();
    sync_now(&c, &key).await;
    c.set_optional(&key, &x(), Choice::Kept).await.unwrap();
    let hits = g.state.lock().unwrap().cdn_hits;
    // 起動の流れの選択などで、その場で反映せずに有効を記録した場合
    c.set_choice(&key, &x(), Choice::On).await.unwrap();
    sync_now(&c, &key).await;
    assert_eq!(g.state.lock().unwrap().cdn_hits, hits);
    let i = inst(&c, &key).await;
    assert!(i.join("minecraft/mods/x.jar").exists());
}

#[tokio::test]
async fn disabling_a_never_downloaded_mod_means_not_installed() {
    let (_g, _t, c, key) = setup().await;
    sync_now(&c, &key).await;
    c.set_optional(&key, &x(), Choice::On).await.unwrap();
    c.set_optional(&key, &x(), Choice::Kept).await.unwrap();
    assert_eq!(c.choices(&key).await.unwrap().get(&x()), Some(&Choice::Off));
    let v = c.inspector(&key).await.unwrap();
    assert_eq!(v.optional[0].state, ModState::Off);
}

#[tokio::test]
async fn a_missing_required_file_is_not_silently_dropped() {
    let (_g, _t, c, key) = setup().await;
    sync_now(&c, &key).await;
    let i = inst(&c, &key).await;
    std::fs::remove_file(i.join(".end-ship/managed/a.jar")).unwrap();
    assert!(c.recheck(&key).await.is_err());
}

#[tokio::test]
async fn user_count_before_first_sync_respects_disabled_by_user() {
    let (_g, t, c, key) = setup().await;
    let src = t.path().join("ok.jar");
    std::fs::write(&src, fabric_jar("ok", "*", &[])).unwrap();
    c.add_user_mod(&key, &src).await.unwrap();
    c.set_user_mod_disabled(&key, "ok.jar", true).await.unwrap();
    let n = c.mod_counts(&key).await.unwrap();
    assert_eq!((n.user_enabled, n.user_total), (0, 1));
}

#[tokio::test]
async fn optional_tab_lists_dependencies_too() {
    let (_g, _t, c, key) = setup().await;
    c.set_optional(&key, &x(), Choice::On).await.unwrap();
    sync_now(&c, &key).await;
    let v = c.inspector(&key).await.unwrap();
    let titles: Vec<_> = v.optional.iter().map(|m| m.title.as_str()).collect();
    assert_eq!(titles, vec!["X", "Y"]);
    let y = &v.optional[1];
    assert!(y.dependency);
    assert_eq!(y.state, ModState::On);
    assert_eq!(y.used_by, vec!["X".to_string()]);
    c.set_optional(&key, &x(), Choice::Kept).await.unwrap();
    let v = c.inspector(&key).await.unwrap();
    assert_eq!(v.optional[1].state, ModState::Kept);
    c.set_optional(&key, &x(), Choice::Off).await.unwrap();
    let v = c.inspector(&key).await.unwrap();
    assert_eq!(v.optional[1].state, ModState::Off);
}

#[tokio::test]
async fn new_optional_marks_only_items_added_since_the_last_sync() {
    let (g, _t, c, key) = setup().await;
    sync_now(&c, &key).await;
    let p = c.find(Some(&key)).await.unwrap();
    let inst = c.data().instance(&p.instance_id);
    let saved = sync::load_manifest(&inst).unwrap();
    let gw = c.gateway(&p).await.unwrap();

    assert!(mods::new_optional(saved.as_ref(), &gw.manifest().await.unwrap()).is_empty());

    let mut more = items(&g, b"X1");
    more.push(g.mod_item("Z", "z.jar", b"Z1", Requirement::Optional, &[]));
    more.push(dep(g.mod_item(
        "W",
        "w.jar",
        b"W1",
        Requirement::Optional,
        &[],
    )));
    g.set_manifest(2, more);
    let latest = gw.manifest().await.unwrap();
    let fresh = mods::new_optional(saved.as_ref(), &latest);
    assert_eq!(fresh.len(), 1);
    assert!(fresh.iter().all(|id| id.0.contains('Z')));

    assert!(mods::new_optional(None, &latest).is_empty());
}
