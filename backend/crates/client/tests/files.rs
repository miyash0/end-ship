mod common;
use std::collections::BTreeMap;
use std::path::Path;

use common::*;
use es_client::gateway::GatewayClient;
use es_client::state::State;
use es_client::sync;
use es_core::*;

async fn run(g: &FakeGateway, inst: &Path) -> Result<State, es_client::Error> {
    let gw = GatewayClient::new(&g.base, "survival", TOKEN);
    let m = gw.manifest().await.unwrap();
    let sel = sync::selected(&m, &BTreeMap::new());
    let st = State::load(inst).unwrap();
    let plan = sync::plan(&m, &sel, &Default::default(), &st, inst)?;
    sync::apply(
        &plan,
        &m,
        &sel,
        &Default::default(),
        &gw,
        inst,
        &Default::default(),
        &|_| {},
    )
    .await
}

fn read(inst: &Path, p: &str) -> Option<String> {
    std::fs::read_to_string(inst.join("minecraft").join(p)).ok()
}

fn write(inst: &Path, p: &str, s: &str) {
    std::fs::write(inst.join("minecraft").join(p), s).unwrap();
}

#[tokio::test]
async fn once_files_follow_the_decision_table() {
    let g = FakeGateway::start().await;
    let t = tempfile::tempdir().unwrap();
    let inst = t.path();
    let p = "config/a.txt";
    g.set_manifest(1, vec![g.file_item("a", p, b"v1\n", SyncPolicy::Once)]);
    run(&g, inst).await.unwrap();
    assert_eq!(read(inst, p).as_deref(), Some("v1\n"));
    assert!(inst.join(".end-ship/base/config/a.txt").exists());

    // サーバだけ変わった: 置き換える
    g.set_manifest(2, vec![g.file_item("a", p, b"v2\n", SyncPolicy::Once)]);
    run(&g, inst).await.unwrap();
    assert_eq!(read(inst, p).as_deref(), Some("v2\n"));

    // 自分だけ変えた: 何もしない
    write(inst, p, "mine\n");
    run(&g, inst).await.unwrap();
    assert_eq!(read(inst, p).as_deref(), Some("mine\n"));

    // 両方変わった: 衝突。自分のファイルはそのまま
    g.set_manifest(3, vec![g.file_item("a", p, b"v3\n", SyncPolicy::Once)]);
    let st = run(&g, inst).await.unwrap();
    assert_eq!(read(inst, p).as_deref(), Some("mine\n"));
    assert_eq!(st.conflicts.len(), 1);
    assert_eq!(st.conflicts[0].path, p);
    assert_eq!(
        std::fs::read_to_string(inst.join(".end-ship/incoming/config/a.txt")).unwrap(),
        "v3\n"
    );
}

#[tokio::test]
async fn deleted_once_files_are_not_put_back() {
    let g = FakeGateway::start().await;
    let t = tempfile::tempdir().unwrap();
    let inst = t.path();
    g.set_manifest(
        1,
        vec![g.file_item("a", "config/a.txt", b"v1\n", SyncPolicy::Once)],
    );
    run(&g, inst).await.unwrap();
    std::fs::remove_file(inst.join("minecraft/config/a.txt")).unwrap();
    g.set_manifest(
        2,
        vec![g.file_item("a", "config/a.txt", b"v2\n", SyncPolicy::Once)],
    );
    let st = run(&g, inst).await.unwrap();
    assert_eq!(read(inst, "config/a.txt"), None);
    assert!(st.files[&ItemId::custom("a")].deleted_by_user);
}

#[tokio::test]
async fn existing_different_file_on_first_sync_is_a_conflict() {
    let g = FakeGateway::start().await;
    let t = tempfile::tempdir().unwrap();
    let inst = t.path();
    std::fs::create_dir_all(inst.join("minecraft/config")).unwrap();
    write(inst, "config/a.txt", "already mine\n");
    g.set_manifest(
        1,
        vec![g.file_item("a", "config/a.txt", b"v1\n", SyncPolicy::Once)],
    );
    let st = run(&g, inst).await.unwrap();
    assert_eq!(
        read(inst, "config/a.txt").as_deref(),
        Some("already mine\n")
    );
    assert_eq!(st.conflicts.len(), 1);
}

#[tokio::test]
async fn always_files_are_overwritten_and_the_old_copy_is_kept() {
    let g = FakeGateway::start().await;
    let t = tempfile::tempdir().unwrap();
    let inst = t.path();
    g.set_manifest(
        1,
        vec![g.file_item(
            "a",
            "config/server.properties",
            b"x=1\n",
            SyncPolicy::Always,
        )],
    );
    run(&g, inst).await.unwrap();
    write(inst, "config/server.properties", "x=2\n");
    run(&g, inst).await.unwrap();
    assert_eq!(
        read(inst, "config/server.properties").as_deref(),
        Some("x=1\n")
    );
    assert_eq!(
        std::fs::read_to_string(inst.join(".end-ship/overwritten/config/server.properties"))
            .unwrap(),
        "x=2\n"
    );
}

#[tokio::test]
async fn unsafe_file_paths_are_rejected() {
    let g = FakeGateway::start().await;
    let t = tempfile::tempdir().unwrap();
    let mut i = g.file_item("a", "config/a.txt", b"x", SyncPolicy::Once);
    i.path = "config/../../evil.txt".into();
    g.set_manifest(1, vec![i]);
    assert!(matches!(
        run(&g, t.path()).await,
        Err(es_client::Error::InvalidManifest(_))
    ));
}

#[tokio::test]
async fn a_file_re_added_under_a_new_id_keeps_the_players_decisions() {
    let g = FakeGateway::start().await;
    let t = tempfile::tempdir().unwrap();
    let inst = t.path();
    g.set_manifest(
        1,
        vec![
            g.file_item("a", "config/a.txt", b"v1\n", SyncPolicy::Once),
            g.file_item("b", "config/b.txt", b"v1\n", SyncPolicy::Once),
        ],
    );
    run(&g, inst).await.unwrap();
    std::fs::remove_file(inst.join("minecraft/config/a.txt")).unwrap();
    run(&g, inst).await.unwrap();
    // 管理者が削除して登録し直した（新しい item_id）
    g.set_manifest(
        2,
        vec![
            g.file_item("a2", "config/a.txt", b"v2\n", SyncPolicy::Once),
            g.file_item("b2", "config/b.txt", b"v2\n", SyncPolicy::Once),
        ],
    );
    let st = run(&g, inst).await.unwrap();
    assert_eq!(
        read(inst, "config/a.txt"),
        None,
        "deleted file must not come back"
    );
    assert_eq!(
        read(inst, "config/b.txt").as_deref(),
        Some("v2\n"),
        "unchanged file is simply replaced"
    );
    assert!(st.conflicts.is_empty());
}

#[tokio::test]
async fn a_directory_at_the_target_does_not_stop_the_sync() {
    let g = FakeGateway::start().await;
    let t = tempfile::tempdir().unwrap();
    let inst = t.path();
    std::fs::create_dir_all(inst.join("minecraft/config/a.txt")).unwrap();
    g.set_manifest(
        1,
        vec![
            g.file_item("a", "config/a.txt", b"v1\n", SyncPolicy::Always),
            g.file_item("b", "config/b.txt", b"v1\n", SyncPolicy::Once),
        ],
    );
    let st = run(&g, inst).await.unwrap();
    assert_eq!(st.revision, 1);
    assert_eq!(read(inst, "config/b.txt").as_deref(), Some("v1\n"));
}
