mod common;
use common::*;
use es_api::admin::{ChangeOp, ChangeRequest, ImportAs};

fn req(ops: Vec<ChangeOp>) -> ChangeRequest {
    ChangeRequest {
        ops,
        dry_run: false,
        publish: true,
    }
}

#[tokio::test]
async fn detect_and_import_unmanaged_files() {
    let env = setup().await;
    register(&env, "s").await;
    let m = env.server_dir.join("mods");
    // Modrinth の delta と同じ中身（名前は違う）、Modrinth に無いもの 2 つ
    std::fs::write(m.join("delta-old-name.jar"), fabric_jar("delta", "*")).unwrap();
    std::fs::write(m.join("tool.jar"), fabric_jar("tool", "*")).unwrap();
    std::fs::write(m.join("srv.jar"), fabric_jar("srv", "*")).unwrap();

    let u = env.app.untracked("s").await.unwrap();
    assert_eq!(u.files.len(), 3);
    let delta = u
        .files
        .iter()
        .find(|f| f.file == "delta-old-name.jar")
        .unwrap();
    assert_eq!(delta.modrinth.as_ref().unwrap().project_id, "DDDD");
    assert_eq!(delta.reason, "unmanaged");
    let tool = u.files.iter().find(|f| f.file == "tool.jar").unwrap();
    assert!(tool.modrinth.is_none());
    assert_eq!(tool.meta.as_ref().unwrap().mod_id, "tool");

    env.app
        .change(
            "s",
            req(vec![
                ChangeOp::Import {
                    file: "delta-old-name.jar".into(),
                    r#as: ImportAs::Modrinth,
                },
                ChangeOp::Import {
                    file: "tool.jar".into(),
                    r#as: ImportAs::Custom,
                },
                ChangeOp::Import {
                    file: "srv.jar".into(),
                    r#as: ImportAs::ServerOnly,
                },
            ]),
        )
        .await
        .unwrap();
    assert_eq!(
        mods(&env.server_dir),
        vec!["DDDD-4.0.0.jar", "srv.jar", "tool.jar"]
    );
    let manifest = env.app.manifest("s").await.unwrap();
    let titles: Vec<_> = manifest.items.iter().map(|i| i.title.as_str()).collect();
    assert_eq!(titles.len(), 2, "{titles:?}");
    assert!(env.app.untracked("s").await.unwrap().files.is_empty());
}

#[tokio::test]
async fn ignored_files_are_not_listed_again() {
    let env = setup().await;
    register(&env, "s").await;
    std::fs::write(env.server_dir.join("mods/x.jar"), fabric_jar("x", "*")).unwrap();
    let u = env.app.untracked("s").await.unwrap();
    env.app.ignore("s", &u.files[0].sha512).await.unwrap();
    assert!(env.app.untracked("s").await.unwrap().files.is_empty());
    assert!(
        env.server_dir.join("mods/x.jar").exists(),
        "ignoring never deletes"
    );
}

#[tokio::test]
async fn modified_and_missing_gateway_files_are_reported() {
    let env = setup().await;
    register(&env, "s").await;
    env.app
        .change(
            "s",
            req(vec![es_api::admin::ChangeOp::AddModrinth {
                project: "alpha".into(),
                requirement: es_core::Requirement::Required,
                tags: vec![],
                comment: None,
            }]),
        )
        .await
        .unwrap();
    std::fs::write(
        env.server_dir.join("mods/AAAA-1.0.0.jar"),
        b"replaced by hand",
    )
    .unwrap();
    std::fs::remove_file(env.server_dir.join("mods/BBBB-2.0.0.jar")).unwrap();
    let u = env.app.untracked("s").await.unwrap();
    let reasons: Vec<_> = u
        .files
        .iter()
        .map(|f| (f.file.as_str(), f.reason.as_str()))
        .collect();
    assert!(
        reasons.contains(&("AAAA-1.0.0.jar", "modified")),
        "{reasons:?}"
    );
    assert!(
        reasons.contains(&("BBBB-2.0.0.jar", "missing")),
        "{reasons:?}"
    );
}

#[tokio::test]
async fn server_only_import_stays_server_only_after_rollback_and_another_change() {
    let env = setup().await;
    register(&env, "s").await;
    std::fs::write(
        env.server_dir.join("mods/anticheat.jar"),
        fabric_jar("anticheat", "*"),
    )
    .unwrap();
    let r = env
        .app
        .change(
            "s",
            req(vec![ChangeOp::Import {
                file: "anticheat.jar".into(),
                r#as: ImportAs::ServerOnly,
            }]),
        )
        .await
        .unwrap();
    let rev = r.revision.unwrap();
    let id = env.app.detail("s").await.unwrap().items[0].item_id.clone();
    env.app
        .change("s", req(vec![ChangeOp::Remove { item_id: id }]))
        .await
        .unwrap();
    env.app
        .change("s", req(vec![ChangeOp::Rollback { revision: rev }]))
        .await
        .unwrap();
    env.app
        .change(
            "s",
            req(vec![ChangeOp::AddModrinth {
                project: "delta".into(),
                requirement: es_core::Requirement::Required,
                tags: vec![],
                comment: None,
            }]),
        )
        .await
        .unwrap();
    let m = env.app.manifest("s").await.unwrap();
    assert!(
        m.items.iter().all(|i| i.title != "anticheat"),
        "server-only mod leaked to clients"
    );
}

#[tokio::test]
async fn a_hand_modified_gateway_file_can_be_restored() {
    let env = setup().await;
    register(&env, "s").await;
    env.app
        .change(
            "s",
            req(vec![ChangeOp::AddModrinth {
                project: "delta".into(),
                requirement: es_core::Requirement::Required,
                tags: vec![],
                comment: None,
            }]),
        )
        .await
        .unwrap();
    std::fs::write(env.server_dir.join("mods/DDDD-4.0.0.jar"), b"edited").unwrap();
    env.app.restore("s", "DDDD-4.0.0.jar").await.unwrap();
    assert_eq!(
        std::fs::read(env.server_dir.join("mods/DDDD-4.0.0.jar")).unwrap(),
        fabric_jar("delta", "*")
    );
    assert!(env.app.untracked("s").await.unwrap().files.is_empty());
    // 管理外のファイルは戻せない
    std::fs::write(env.server_dir.join("mods/hand.jar"), b"x").unwrap();
    assert_eq!(
        env.app.restore("s", "hand.jar").await.unwrap_err().code,
        "not_managed"
    );
}

#[tokio::test]
async fn non_jar_files_are_not_listed() {
    let env = setup().await;
    register(&env, "s").await;
    std::fs::write(env.server_dir.join("mods/x.jar.disabled"), b"x").unwrap();
    assert!(env.app.untracked("s").await.unwrap().files.is_empty());
}
