mod common;
use common::*;
use es_api::admin::{ChangeOp, ChangeRequest};
use es_core::*;

fn req(ops: Vec<ChangeOp>) -> ChangeRequest {
    ChangeRequest {
        ops,
        dry_run: false,
        publish: true,
    }
}

fn add_file(sha: &str, path: &str) -> ChangeOp {
    ChangeOp::AddFile {
        sha512: sha.into(),
        path: path.into(),
        policy: SyncPolicy::Once,
        requirement: Requirement::Required,
    }
}

#[tokio::test]
async fn files_are_distributed_but_not_written_to_the_server() {
    let env = setup().await;
    register(&env, "s").await;
    let up = env
        .app
        .upload_file("xaerominimap.txt", b"minimapSize:2\n".to_vec())
        .await
        .unwrap();
    env.app
        .change(
            "s",
            req(vec![add_file(&up.sha512, "config/xaerominimap.txt")]),
        )
        .await
        .unwrap();
    assert!(mods(&env.server_dir).is_empty());
    assert!(!env.server_dir.join("config/xaerominimap.txt").exists());
    let m = env.app.manifest("s").await.unwrap();
    let i = &m.items[0];
    assert_eq!(i.kind, ItemKind::File);
    assert_eq!(i.path, "config/xaerominimap.txt");
    assert_eq!(i.file.as_ref().unwrap().policy, SyncPolicy::Once);
    assert!(i.mod_info.is_none());

    let e = env
        .app
        .change("s", req(vec![add_file(&up.sha512, "config/../../x")]))
        .await
        .unwrap_err();
    assert_eq!(e.code, "invalid_path");
    let e = env
        .app
        .change("s", req(vec![add_file(&up.sha512, "mods/x.jar")]))
        .await
        .unwrap_err();
    assert_eq!(e.code, "invalid_path");

    env.app
        .change(
            "s",
            req(vec![ChangeOp::Remove {
                item_id: i.item_id.clone(),
            }]),
        )
        .await
        .unwrap();
    assert!(env.app.manifest("s").await.unwrap().items.is_empty());
}

#[tokio::test]
async fn adding_a_file_at_an_existing_path_replaces_it_and_keeps_the_item() {
    let env = setup().await;
    register(&env, "s").await;
    let a = env
        .app
        .upload_file("a.txt", b"v1\n".to_vec())
        .await
        .unwrap();
    env.app
        .change("s", req(vec![add_file(&a.sha512, "config/a.txt")]))
        .await
        .unwrap();
    let id = env.app.manifest("s").await.unwrap().items[0]
        .item_id
        .clone();
    let b = env
        .app
        .upload_file("a.txt", b"v2\n".to_vec())
        .await
        .unwrap();
    let r = env
        .app
        .change("s", req(vec![add_file(&b.sha512, "config/a.txt")]))
        .await
        .unwrap();
    assert_eq!(r.preview.updated.len(), 1);
    let m = env.app.manifest("s").await.unwrap();
    assert_eq!(m.items.len(), 1);
    assert_eq!(m.items[0].item_id, id);
    assert_eq!(m.items[0].hashes.sha512, b.sha512);
    // フォルダとファイルが重なるパスは登録できない
    let e = env
        .app
        .change("s", req(vec![add_file(&b.sha512, "config/a.txt/b")]))
        .await
        .unwrap_err();
    assert_eq!(e.code, "invalid_path");
}
