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

fn add(p: &str) -> ChangeOp {
    ChangeOp::AddModrinth {
        project: p.into(),
        requirement: Requirement::Required,
        tags: vec![],
        comment: None,
    }
}

fn newer(id: &str, project: &str, number: &str, jar_id: &str) -> (Version, Vec<u8>) {
    let mut v = es_modrinth::fake::version(id, project, number, &["fabric"], &["1.21.1"]);
    v.date_published = "2030-01-01T00:00:00Z".into();
    (v, fabric_jar(jar_id, "*"))
}

#[tokio::test]
async fn outdated_lists_newer_versions_and_update_applies_only_selected() {
    let env = setup().await;
    register(&env, "s").await;
    env.app
        .change("s", req(vec![add("alpha"), add("delta")]))
        .await
        .unwrap();
    let (v, j) = newer("d2", "DDDD", "5.0.0", "delta-five");
    env.fake.add_version(v, j);
    let (v, j) = newer("b2", "BBBB", "2.1.0", "beta-two");
    env.fake.add_version(v, j);

    let o = env.app.outdated("s").await.unwrap();
    let got: Vec<_> = o
        .iter()
        .map(|x| (x.title.as_str(), x.from.as_str(), x.to.as_str()))
        .collect();
    assert_eq!(
        got,
        vec![("beta", "2.0.0", "2.1.0"), ("delta", "4.0.0", "5.0.0")]
    );

    // 何か別の変更をしても、勝手には上がらない
    env.app
        .change(
            "s",
            req(vec![ChangeOp::Set {
                item_id: ItemId::modrinth("DDDD"),
                requirement: None,
                tags: Some(vec!["x".into()]),
                comment: None,
            }]),
        )
        .await
        .unwrap();
    assert!(mods(&env.server_dir).contains(&"DDDD-4.0.0.jar".to_string()));

    let r = env
        .app
        .change(
            "s",
            req(vec![ChangeOp::Update {
                item_ids: Some(vec![ItemId::modrinth("DDDD")]),
            }]),
        )
        .await
        .unwrap();
    assert_eq!(r.preview.updated.len(), 1);
    let m = mods(&env.server_dir);
    assert!(
        m.contains(&"DDDD-5.0.0.jar".to_string()) && m.contains(&"BBBB-2.0.0.jar".to_string()),
        "{m:?}"
    );

    env.app
        .change("s", req(vec![ChangeOp::Update { item_ids: None }]))
        .await
        .unwrap();
    assert!(mods(&env.server_dir).contains(&"BBBB-2.1.0.jar".to_string()));
    assert!(env.app.outdated("s").await.unwrap().is_empty());
}

#[tokio::test]
async fn updating_an_imported_pinned_mod_unpins_it() {
    let env = setup().await;
    register(&env, "s").await;
    std::fs::write(
        env.server_dir.join("mods/delta.jar"),
        fabric_jar("delta", "*"),
    )
    .unwrap();
    env.app
        .change(
            "s",
            req(vec![ChangeOp::Import {
                file: "delta.jar".into(),
                r#as: es_api::admin::ImportAs::Modrinth,
            }]),
        )
        .await
        .unwrap();
    let (v, j) = newer("d2", "DDDD", "5.0.0", "delta-five");
    env.fake.add_version(v, j);
    assert_eq!(env.app.outdated("s").await.unwrap().len(), 1);
    env.app
        .change("s", req(vec![ChangeOp::Update { item_ids: None }]))
        .await
        .unwrap();
    assert_eq!(mods(&env.server_dir), vec!["DDDD-5.0.0.jar"]);
}
