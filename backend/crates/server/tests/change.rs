mod common;
use common::*;
use es_api::admin::{ChangeOp, ChangeRequest};
use es_core::*;

fn add(project: &str) -> ChangeOp {
    ChangeOp::AddModrinth {
        project: project.into(),
        requirement: Requirement::Required,
        tags: vec![],
        comment: None,
    }
}

fn req(ops: Vec<ChangeOp>) -> ChangeRequest {
    ChangeRequest {
        ops,
        dry_run: false,
        publish: true,
    }
}

#[tokio::test]
async fn register_creates_empty_published_revision() {
    let env = setup().await;
    let code = register(&env, "survival").await;
    assert!(code.starts_with("endship://127.0.0.1:25590/survival?token=es_"));
    let s = env.app.summary("survival").await.unwrap();
    assert_eq!(s.published_revision, Some(1));
    assert_eq!(s.written_revision, None);
    assert_eq!(env.app.manifest("survival").await.unwrap().items.len(), 0);
}

#[tokio::test]
async fn add_installs_server_side_mods_and_fills_mod_ids() {
    let env = setup().await;
    register(&env, "s").await;
    let r = env
        .app
        .change("s", req(vec![add("https://modrinth.com/mod/alpha")]))
        .await
        .unwrap();
    assert_eq!(r.revision, Some(2));
    assert!(r.published);
    let added: Vec<_> = r
        .preview
        .added
        .iter()
        .map(|i| i.item_id.as_str().to_string())
        .collect();
    assert_eq!(
        added,
        vec!["modrinth:AAAA", "modrinth:BBBB", "modrinth:CCCC"]
    );
    assert_eq!(
        mods(&env.server_dir),
        vec!["AAAA-1.0.0.jar", "BBBB-2.0.0.jar"]
    );
    let m = env.app.manifest("s").await.unwrap();
    assert_eq!(m.revision, 2);
    let ids: Vec<_> = m
        .items
        .iter()
        .map(|i| i.mod_info.as_ref().unwrap().mod_id.clone().unwrap())
        .collect();
    assert_eq!(ids, vec!["alpha", "beta", "gamma"]);
}

#[tokio::test]
async fn dry_run_changes_nothing() {
    let env = setup().await;
    register(&env, "s").await;
    let r = env
        .app
        .change(
            "s",
            ChangeRequest {
                ops: vec![add("alpha")],
                dry_run: true,
                publish: true,
            },
        )
        .await
        .unwrap();
    assert_eq!(r.preview.added.len(), 3);
    assert_eq!(r.revision, None);
    assert!(mods(&env.server_dir).is_empty());
    let d = env.app.detail("s").await.unwrap();
    assert!(d.items.is_empty());
    assert_eq!(d.revisions.len(), 1);
}

#[tokio::test]
async fn remove_drops_unused_dependencies_but_keeps_hand_placed_files() {
    let env = setup().await;
    register(&env, "s").await;
    env.app
        .change("s", req(vec![add("alpha"), add("delta")]))
        .await
        .unwrap();
    std::fs::write(env.server_dir.join("mods/hand.jar"), b"mine").unwrap();
    let r = env
        .app
        .change(
            "s",
            req(vec![ChangeOp::Remove {
                item_id: ItemId::modrinth("AAAA"),
            }]),
        )
        .await
        .unwrap();
    assert_eq!(r.preview.removed.len(), 3);
    assert_eq!(mods(&env.server_dir), vec!["DDDD-4.0.0.jar", "hand.jar"]);
}

#[tokio::test]
async fn unmanaged_file_in_the_way_is_an_error() {
    let env = setup().await;
    register(&env, "s").await;
    std::fs::write(env.server_dir.join("mods/DDDD-4.0.0.jar"), b"different").unwrap();
    let e = env
        .app
        .change("s", req(vec![add("delta")]))
        .await
        .unwrap_err();
    assert_eq!(e.code, "unmanaged_file");
    assert_eq!(
        std::fs::read(env.server_dir.join("mods/DDDD-4.0.0.jar")).unwrap(),
        b"different"
    );
    assert_eq!(
        env.app.summary("s").await.unwrap().published_revision,
        Some(1)
    );
}

#[tokio::test]
async fn identical_unmanaged_file_is_adopted() {
    let env = setup().await;
    register(&env, "s").await;
    std::fs::write(
        env.server_dir.join("mods/DDDD-4.0.0.jar"),
        fabric_jar("delta", "*"),
    )
    .unwrap();
    env.app.change("s", req(vec![add("delta")])).await.unwrap();
    env.app
        .change(
            "s",
            req(vec![ChangeOp::Remove {
                item_id: ItemId::modrinth("DDDD"),
            }]),
        )
        .await
        .unwrap();
    assert!(mods(&env.server_dir).is_empty());
}

#[tokio::test]
async fn write_only_then_publish_or_discard() {
    let env = setup().await;
    register(&env, "s").await;
    let r = env
        .app
        .change(
            "s",
            ChangeRequest {
                ops: vec![add("delta")],
                dry_run: false,
                publish: false,
            },
        )
        .await
        .unwrap();
    assert_eq!(r.revision, Some(2));
    assert!(!r.published);
    let s = env.app.summary("s").await.unwrap();
    assert_eq!(
        (s.published_revision, s.written_revision),
        (Some(1), Some(2))
    );
    assert_eq!(env.app.manifest("s").await.unwrap().revision, 1);
    assert_eq!(mods(&env.server_dir), vec!["DDDD-4.0.0.jar"]);
    let p = env.app.pending("s").await.unwrap();
    assert_eq!(p.from_revision, Some(1));
    assert_eq!(p.added.len(), 1);
    let r = env
        .app
        .change(
            "s",
            ChangeRequest {
                ops: vec![add("alpha")],
                dry_run: false,
                publish: false,
            },
        )
        .await
        .unwrap();
    assert_eq!(r.revision, Some(3));
    assert_eq!(r.preview.from_revision, Some(2));
    env.app.discard("s").await.unwrap();
    assert!(mods(&env.server_dir).is_empty());
    assert_eq!(env.app.summary("s").await.unwrap().written_revision, None);
    assert!(env.app.pending("s").await.unwrap().is_empty());
    env.app
        .change(
            "s",
            ChangeRequest {
                ops: vec![add("delta")],
                dry_run: false,
                publish: false,
            },
        )
        .await
        .unwrap();
    env.app.publish("s").await.unwrap();
    assert_eq!(env.app.manifest("s").await.unwrap().revision, 4);
    assert_eq!(
        env.app.publish("s").await.unwrap_err().code,
        "nothing_to_publish"
    );
}

#[tokio::test]
async fn removing_a_dependency_is_not_allowed() {
    let env = setup().await;
    register(&env, "s").await;
    env.app.change("s", req(vec![add("alpha")])).await.unwrap();
    let e = env
        .app
        .change(
            "s",
            req(vec![ChangeOp::Remove {
                item_id: ItemId::modrinth("BBBB"),
            }]),
        )
        .await
        .unwrap_err();
    assert_eq!(e.code, "not_explicit");
    let e = env
        .app
        .change("s", req(vec![add("alpha")]))
        .await
        .unwrap_err();
    assert_eq!(e.code, "already_added");
}

#[tokio::test]
async fn rollback_restores_old_configuration_as_new_revision() {
    let env = setup().await;
    register(&env, "s").await;
    env.app.change("s", req(vec![add("delta")])).await.unwrap(); // 2
    env.app.change("s", req(vec![add("alpha")])).await.unwrap(); // 3
    let r = env
        .app
        .change("s", req(vec![ChangeOp::Rollback { revision: 2 }]))
        .await
        .unwrap();
    assert_eq!(r.revision, Some(4));
    assert_eq!(mods(&env.server_dir), vec!["DDDD-4.0.0.jar"]);
    let d = env.app.detail("s").await.unwrap();
    assert_eq!(d.items.len(), 1);
    env.app
        .change(
            "s",
            req(vec![ChangeOp::Remove {
                item_id: ItemId::modrinth("DDDD"),
            }]),
        )
        .await
        .unwrap();
}

#[tokio::test]
async fn set_changes_attributes() {
    let env = setup().await;
    register(&env, "s").await;
    env.app.change("s", req(vec![add("delta")])).await.unwrap();
    env.app
        .change(
            "s",
            req(vec![ChangeOp::Set {
                item_id: ItemId::modrinth("DDDD"),
                requirement: Some(Requirement::Optional),
                tags: Some(vec!["map".into()]),
                comment: Some(Some("ミニマップ".into())),
            }]),
        )
        .await
        .unwrap();
    let m = env.app.manifest("s").await.unwrap();
    assert_eq!(m.items[0].requirement, Requirement::Optional);
    assert_eq!(m.items[0].tags, vec!["map"]);
    assert_eq!(m.items[0].comment.as_deref(), Some("ミニマップ"));
}

#[tokio::test]
async fn hash_mismatch_from_cdn_changes_nothing() {
    let mut f = modrinth();
    let mut bad = es_modrinth::fake::version("bad1", "DDDD", "9", &["fabric"], &["1.21.1"]);
    bad.date_published = "2030-01-01T00:00:00Z".into();
    f.add_version(bad, b"real".to_vec());
    let env = setup_with(f).await;
    register(&env, "s").await;
    // 偽サーバの jar を差し替えて、マニフェストのハッシュと合わなくする
    env.fake.replace_jar("bad1", b"tampered".to_vec());
    let e = env
        .app
        .change("s", req(vec![add("delta")]))
        .await
        .unwrap_err();
    assert_eq!(e.code, "download_failed");
    assert!(mods(&env.server_dir).is_empty());
}

#[tokio::test]
async fn attribute_only_change_is_not_empty() {
    let env = setup().await;
    register(&env, "s").await;
    env.app.change("s", req(vec![add("delta")])).await.unwrap();
    let op = ChangeOp::Set {
        item_id: ItemId::modrinth("DDDD"),
        requirement: Some(Requirement::Optional),
        tags: None,
        comment: None,
    };
    let r = env
        .app
        .change(
            "s",
            ChangeRequest {
                ops: vec![op],
                dry_run: true,
                publish: true,
            },
        )
        .await
        .unwrap();
    assert!(!r.preview.is_empty());
    assert_eq!(r.preview.modified.len(), 1);
}

#[tokio::test]
async fn failure_midway_leaves_no_new_files() {
    let env = setup().await;
    register(&env, "s").await;
    // B の jar のキャッシュを壊しておく（A を置いたあとで失敗する）
    let b = Hashes::of(&fabric_jar("beta", "*"));
    let cache = env.app.data.cached_jar(&b.sha512);
    std::fs::create_dir_all(cache.parent().unwrap()).unwrap();
    std::fs::write(&cache, b"corrupted").unwrap();
    let e = env
        .app
        .change("s", req(vec![add("alpha")]))
        .await
        .unwrap_err();
    assert_eq!(e.status, 500, "{e:?}");
    assert!(
        mods(&env.server_dir).is_empty(),
        "{:?}",
        mods(&env.server_dir)
    );
    assert_eq!(
        env.app.summary("s").await.unwrap().published_revision,
        Some(1)
    );
}

#[tokio::test]
async fn rollback_must_be_the_only_op() {
    let env = setup().await;
    register(&env, "s").await;
    let e = env
        .app
        .change(
            "s",
            req(vec![ChangeOp::Rollback { revision: 1 }, add("delta")]),
        )
        .await
        .unwrap_err();
    assert_eq!(e.code, "invalid_ops");
}
