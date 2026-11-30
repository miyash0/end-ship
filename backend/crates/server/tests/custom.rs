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

fn add_custom(sha512: &str) -> ChangeOp {
    ChangeOp::AddCustom {
        sha512: sha512.into(),
        requirement: Requirement::Required,
        tags: vec![],
        comment: None,
        env: None,
    }
}

#[tokio::test]
async fn upload_and_add_a_custom_mod() {
    let env = setup().await;
    register(&env, "s").await;
    let jar = fabric_jar("mytool", "*");
    let up = env
        .app
        .upload("../../My Tool-1.0.jar", jar.clone())
        .await
        .unwrap();
    assert_eq!(
        up.file_name, "My Tool-1.0.jar",
        "path components are dropped"
    );
    assert_eq!(up.meta.as_ref().unwrap().mod_id, "mytool");
    assert_eq!(up.sha512, Hashes::of(&jar).sha512);
    assert!(env.app.data.stored_file(&up.sha512).exists());

    let r = env
        .app
        .change("s", req(vec![add_custom(&up.sha512)]))
        .await
        .unwrap();
    assert_eq!(r.preview.added.len(), 1);
    assert_eq!(mods(&env.server_dir), vec!["My Tool-1.0.jar"]);
    let m = env.app.manifest("s").await.unwrap();
    let item = &m.items[0];
    assert!(item.item_id.as_str().starts_with("custom:e_"));
    assert_eq!(
        item.mod_info.as_ref().unwrap().mod_id.as_deref(),
        Some("mytool")
    );
    assert!(
        matches!(&item.download, Download::Url(u) if u.ends_with(&format!("/api/v1/gateways/s/files/{}", up.sha512)))
    );

    // 同じものは二重に追加できない
    let e = env
        .app
        .change("s", req(vec![add_custom(&up.sha512)]))
        .await
        .unwrap_err();
    assert_eq!(e.code, "already_added");
    // 存在しないファイル
    let e = env
        .app
        .change("s", req(vec![add_custom(&"0".repeat(128))]))
        .await
        .unwrap_err();
    assert_eq!(e.code, "file_not_found");

    // 削除するとサーバからも消える
    env.app
        .change(
            "s",
            req(vec![ChangeOp::Remove {
                item_id: item.item_id.clone(),
            }]),
        )
        .await
        .unwrap();
    assert!(mods(&env.server_dir).is_empty());
}

#[tokio::test]
async fn server_only_custom_mod_is_not_distributed() {
    let env = setup().await;
    register(&env, "s").await;
    let up = env
        .app
        .upload("srv.jar", fabric_jar("srv", "*"))
        .await
        .unwrap();
    let op = ChangeOp::AddCustom {
        sha512: up.sha512.clone(),
        requirement: Requirement::Required,
        tags: vec![],
        comment: None,
        env: Some(es_core::Env {
            client: EnvSupport::Unsupported,
            server: EnvSupport::Required,
        }),
    };
    env.app.change("s", req(vec![op])).await.unwrap();
    assert_eq!(mods(&env.server_dir), vec!["srv.jar"]);
    assert!(env.app.manifest("s").await.unwrap().items.is_empty());
}

#[tokio::test]
async fn non_jar_uploads_are_rejected() {
    let env = setup().await;
    assert_eq!(
        env.app
            .upload("x.txt", b"hello".to_vec())
            .await
            .unwrap_err()
            .code,
        "invalid_file"
    );
    assert_eq!(
        env.app
            .upload("..", b"hello".to_vec())
            .await
            .unwrap_err()
            .code,
        "invalid_file"
    );
}
