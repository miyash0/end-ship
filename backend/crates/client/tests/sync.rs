mod common;
use std::collections::BTreeMap;
use std::path::Path;

use common::*;
use es_client::db::Choice;
use es_client::gateway::GatewayClient;
use es_client::state::State;
use es_client::sync::{self, Progress};
use es_core::*;

fn files(dir: &Path) -> Vec<String> {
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

async fn run(
    g: &FakeGateway,
    inst: &Path,
    choices: &BTreeMap<ItemId, Choice>,
) -> Result<State, es_client::Error> {
    let gw = GatewayClient::new(&g.base, "survival", TOKEN);
    let m = gw.manifest().await.unwrap();
    let sel = sync::selected(&m, choices);
    let kept = sync::kept(&m, choices);
    let state = State::load(inst).unwrap();
    let plan = sync::plan(&m, &sel, &kept, &state, inst)?;
    sync::apply(
        &plan,
        &m,
        &sel,
        &kept,
        &gw,
        inst,
        &Default::default(),
        &|_p: Progress| {},
    )
    .await
}

fn manifest(g: &FakeGateway, rev: u64) {
    let a = g.mod_item("A", "a.jar", b"A1", Requirement::Required, &["B"]);
    let b = g.mod_item("B", "b.jar", b"B1", Requirement::Required, &[]);
    let x = g.mod_item("X", "x.jar", b"X1", Requirement::Optional, &["Y"]);
    let y = g.mod_item("Y", "y.jar", b"Y1", Requirement::Optional, &[]);
    g.set_manifest(rev, vec![a, b, x, y]);
}

#[tokio::test]
async fn first_sync_installs_required_only() {
    let g = FakeGateway::start().await;
    manifest(&g, 2);
    let t = tempfile::tempdir().unwrap();
    let st = run(&g, t.path(), &BTreeMap::new()).await.unwrap();
    assert_eq!(st.revision, 2);
    assert_eq!(
        files(&t.path().join("minecraft/mods")),
        vec!["a.jar", "b.jar"]
    );
    assert_eq!(
        files(&t.path().join(".end-ship/managed")),
        vec!["a.jar", "b.jar"]
    );
    assert_eq!(State::load(t.path()).unwrap(), st);
}

#[tokio::test]
async fn optional_with_dependencies_and_removal() {
    let g = FakeGateway::start().await;
    manifest(&g, 2);
    let t = tempfile::tempdir().unwrap();
    let mut ch = BTreeMap::new();
    ch.insert(ItemId::modrinth("X"), Choice::On);
    run(&g, t.path(), &ch).await.unwrap();
    assert_eq!(
        files(&t.path().join("minecraft/mods")),
        vec!["a.jar", "b.jar", "x.jar", "y.jar"]
    );
    ch.insert(ItemId::modrinth("X"), Choice::Off);
    run(&g, t.path(), &ch).await.unwrap();
    assert_eq!(
        files(&t.path().join("minecraft/mods")),
        vec!["a.jar", "b.jar"]
    );
    assert_eq!(
        files(&t.path().join(".end-ship/managed")),
        vec!["a.jar", "b.jar"]
    );
}

#[tokio::test]
async fn hand_placed_jars_move_to_user_and_stay_in_mods() {
    let g = FakeGateway::start().await;
    manifest(&g, 2);
    let t = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(t.path().join("minecraft/mods")).unwrap();
    std::fs::write(t.path().join("minecraft/mods/mine.jar"), b"mine").unwrap();
    run(&g, t.path(), &BTreeMap::new()).await.unwrap();
    std::fs::write(t.path().join("minecraft/mods/later.jar"), b"later").unwrap();
    let st = run(&g, t.path(), &BTreeMap::new()).await.unwrap();
    assert_eq!(
        files(&t.path().join(".end-ship/user")),
        vec!["later.jar", "mine.jar"]
    );
    assert_eq!(
        files(&t.path().join("minecraft/mods")),
        vec!["a.jar", "b.jar", "later.jar", "mine.jar"]
    );
    assert!(st.user["mine.jar"].enabled);
    assert_eq!(
        std::fs::read(t.path().join("minecraft/mods/mine.jar")).unwrap(),
        b"mine"
    );
}

#[tokio::test]
async fn unsafe_path_changes_nothing() {
    let g = FakeGateway::start().await;
    let mut a = g.mod_item("A", "a.jar", b"A1", Requirement::Required, &[]);
    a.path = "mods/../../evil.jar".into();
    g.set_manifest(2, vec![a]);
    let t = tempfile::tempdir().unwrap();
    assert!(matches!(
        run(&g, t.path(), &BTreeMap::new()).await,
        Err(es_client::Error::InvalidManifest(_))
    ));
    assert!(!t.path().join(".end-ship/state.json").exists());
    assert!(!t.path().parent().unwrap().join("evil.jar").exists());
}

#[tokio::test]
async fn failed_download_keeps_previous_state() {
    let g = FakeGateway::start().await;
    manifest(&g, 2);
    let t = tempfile::tempdir().unwrap();
    let before = run(&g, t.path(), &BTreeMap::new()).await.unwrap();
    // 新しい版の a.jar を、ハッシュと合わない中身で配る
    let a2 = g.mod_item("A", "a2.jar", b"A2", Requirement::Required, &["B"]);
    let b = g.mod_item("B", "b.jar", b"B1", Requirement::Required, &[]);
    g.state
        .lock()
        .unwrap()
        .blobs
        .insert("a2.jar".into(), b"tampered".to_vec());
    g.set_manifest(3, vec![a2, b]);
    assert!(run(&g, t.path(), &BTreeMap::new()).await.is_err());
    assert_eq!(State::load(t.path()).unwrap(), before);
    assert_eq!(
        files(&t.path().join(".end-ship/managed")),
        vec!["a.jar", "b.jar"]
    );
    assert_eq!(
        files(&t.path().join("minecraft/mods")),
        vec!["a.jar", "b.jar"]
    );
}

#[tokio::test]
async fn second_sync_downloads_only_changes() {
    let g = FakeGateway::start().await;
    manifest(&g, 2);
    let t = tempfile::tempdir().unwrap();
    run(&g, t.path(), &BTreeMap::new()).await.unwrap();
    let a2 = g.mod_item("A", "a2.jar", b"A2", Requirement::Required, &["B"]);
    let b = g.mod_item("B", "b.jar", b"B1", Requirement::Required, &[]);
    let c = g.mod_item("C", "c.jar", b"C1", Requirement::Required, &[]);
    g.set_manifest(3, vec![a2, b, c]);
    let gw = GatewayClient::new(&g.base, "survival", TOKEN);
    let m = gw.manifest().await.unwrap();
    let sel = sync::selected(&m, &BTreeMap::new());
    let st = State::load(t.path()).unwrap();
    let plan = sync::plan(&m, &sel, &Default::default(), &st, t.path()).unwrap();
    let dl: Vec<_> = plan
        .download
        .iter()
        .map(|i| i.file_name().to_string())
        .collect();
    assert_eq!(dl, vec!["a2.jar", "c.jar"]);
    assert_eq!(
        (
            plan.changes.added,
            plan.changes.updated,
            plan.changes.removed
        ),
        (1, 1, 0)
    );
    assert_eq!(plan.download_bytes, 4);
    sync::apply(
        &plan,
        &m,
        &sel,
        &Default::default(),
        &gw,
        t.path(),
        &Default::default(),
        &|_| {},
    )
    .await
    .unwrap();
    assert_eq!(
        files(&t.path().join("minecraft/mods")),
        vec!["a2.jar", "b.jar", "c.jar"]
    );
}

#[tokio::test]
async fn managed_files_left_in_mods_are_not_taken_as_user_mods() {
    let g = FakeGateway::start().await;
    manifest(&g, 2);
    let t = tempfile::tempdir().unwrap();
    let mut st = run(&g, t.path(), &BTreeMap::new()).await.unwrap();
    // mods/ を組み立てたあと、記録する前に落ちた状態
    st.mods_dir.clear();
    st.save(t.path()).unwrap();
    run(&g, t.path(), &BTreeMap::new()).await.unwrap();
    assert!(files(&t.path().join(".end-ship/user")).is_empty());
    assert_eq!(
        files(&t.path().join("minecraft/mods")),
        vec!["a.jar", "b.jar"]
    );
}

fn choose(pairs: &[(&str, Choice)]) -> BTreeMap<ItemId, Choice> {
    pairs
        .iter()
        .map(|(id, c)| (ItemId::modrinth(id), *c))
        .collect()
}

#[tokio::test]
async fn kept_files_stay_but_are_not_linked() {
    let g = FakeGateway::start().await;
    manifest(&g, 2);
    let t = tempfile::tempdir().unwrap();
    run(&g, t.path(), &choose(&[("X", Choice::On)]))
        .await
        .unwrap();
    let st = run(&g, t.path(), &choose(&[("X", Choice::Kept)]))
        .await
        .unwrap();
    assert_eq!(
        files(&t.path().join("minecraft/mods")),
        vec!["a.jar", "b.jar"]
    );
    assert_eq!(
        files(&t.path().join(".end-ship/managed")),
        vec!["a.jar", "b.jar", "x.jar", "y.jar"]
    );
    let kept: Vec<_> = st.kept.keys().cloned().collect();
    assert_eq!(kept, vec![ItemId::modrinth("X"), ItemId::modrinth("Y")]);
    // 残したものはダウンロードしない
    let gw = GatewayClient::new(&g.base, "survival", TOKEN);
    let m = gw.manifest().await.unwrap();
    let ch = choose(&[("X", Choice::Kept)]);
    let plan = sync::plan(
        &m,
        &sync::selected(&m, &ch),
        &sync::kept(&m, &ch),
        &st,
        t.path(),
    )
    .unwrap();
    assert!(plan.download.is_empty() && plan.delete.is_empty());
}

#[tokio::test]
async fn kept_file_is_removed_when_updated_or_dropped() {
    let g = FakeGateway::start().await;
    manifest(&g, 2);
    let t = tempfile::tempdir().unwrap();
    run(&g, t.path(), &choose(&[("X", Choice::On)]))
        .await
        .unwrap();
    let kept = choose(&[("X", Choice::Kept)]);
    run(&g, t.path(), &kept).await.unwrap();
    // X を新しい版にする: 古い版のファイルは消え、新しい版は取らない
    let a = g.mod_item("A", "a.jar", b"A1", Requirement::Required, &["B"]);
    let b = g.mod_item("B", "b.jar", b"B1", Requirement::Required, &[]);
    let x2 = g.mod_item("X", "x2.jar", b"X2", Requirement::Optional, &["Y"]);
    let y = g.mod_item("Y", "y.jar", b"Y1", Requirement::Optional, &[]);
    g.set_manifest(3, vec![a.clone(), b.clone(), x2, y]);
    let st = run(&g, t.path(), &kept).await.unwrap();
    assert_eq!(
        files(&t.path().join(".end-ship/managed")),
        vec!["a.jar", "b.jar", "y.jar"]
    );
    assert!(!st.kept.contains_key(&ItemId::modrinth("X")));
    // X を構成から外す: 依存先 Y も使われなくなるので消える
    g.set_manifest(4, vec![a, b]);
    let st = run(&g, t.path(), &kept).await.unwrap();
    assert_eq!(
        files(&t.path().join(".end-ship/managed")),
        vec!["a.jar", "b.jar"]
    );
    assert!(st.kept.is_empty());
}

#[tokio::test]
async fn shared_dependency_stays_linked() {
    let g = FakeGateway::start().await;
    let a = g.mod_item("A", "a.jar", b"A1", Requirement::Optional, &["D"]);
    let b = g.mod_item("B", "b.jar", b"B1", Requirement::Optional, &["D"]);
    let d = g.mod_item("D", "d.jar", b"D1", Requirement::Optional, &[]);
    g.set_manifest(1, vec![a, b, d]);
    let t = tempfile::tempdir().unwrap();
    run(
        &g,
        t.path(),
        &choose(&[("A", Choice::On), ("B", Choice::On)]),
    )
    .await
    .unwrap();
    let st = run(
        &g,
        t.path(),
        &choose(&[("A", Choice::Kept), ("B", Choice::On)]),
    )
    .await
    .unwrap();
    assert_eq!(
        files(&t.path().join("minecraft/mods")),
        vec!["b.jar", "d.jar"]
    );
    assert!(st.managed.contains_key(&ItemId::modrinth("D")));
    assert!(st.kept.contains_key(&ItemId::modrinth("A")));
    assert!(!st.kept.contains_key(&ItemId::modrinth("D")));
}
