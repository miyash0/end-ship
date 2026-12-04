//! 本物の Gateway と本物の End Ship を、偽の Modrinth でつなぐ
use std::io::Write;
use std::path::Path;
use std::sync::{Arc, Mutex};

use es_api::admin::{ChangeOp, ChangeRequest, RegisterRequest, UpdateGatewayRequest};
use es_client::gateway::GatewayError;
use es_client::prism::LaunchBackend;
use es_client::{Client, Error};
use es_core::*;
use es_modrinth::{FakeModrinth, ModrinthClient, fake};
use es_server::App;

fn jar(id: &str) -> Vec<u8> {
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut z = zip::ZipWriter::new(&mut buf);
        z.start_file("fabric.mod.json", zip::write::SimpleFileOptions::default())
            .unwrap();
        write!(z, r#"{{"schemaVersion":1,"id":"{id}","version":"1"}}"#).unwrap();
        z.finish().unwrap();
    }
    buf.into_inner()
}

fn modrinth() -> FakeModrinth {
    let mut f = FakeModrinth::new();
    let both = (EnvSupport::Required, EnvSupport::Required);
    for (id, slug, (c, s)) in [
        ("AAAA", "alpha", both),
        ("BBBB", "beta", both),
        (
            "SSSS",
            "serveronly",
            (EnvSupport::Unsupported, EnvSupport::Required),
        ),
        (
            "CCCC",
            "clientonly",
            (EnvSupport::Required, EnvSupport::Unsupported),
        ),
        ("DDDD", "delta", both),
    ] {
        f.add_project(fake::project(id, slug, c, s));
        let mut v = fake::version(&format!("{slug}-1"), id, "1.0", &["fabric"], &["1.21.1"]);
        if id == "AAAA" {
            v.dependencies = vec![Dependency {
                project_id: Some("BBBB".into()),
                version_id: None,
                dependency_type: DependencyType::Required,
            }];
        }
        f.add_version(v, jar(slug));
    }
    f
}

#[derive(Default)]
struct Recorder(Mutex<u32>);
impl LaunchBackend for Recorder {
    fn launch(&self, _: &str, _: Option<&str>) -> es_client::error::Result<()> {
        *self.0.lock().unwrap() += 1;
        Ok(())
    }
    fn is_running(&self, _: &Path) -> bool {
        false
    }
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

fn add(p: &str) -> ChangeOp {
    ChangeOp::AddModrinth {
        project: p.into(),
        requirement: Requirement::Required,
        tags: vec![],
        comment: None,
    }
}

async fn change(app: &App<ModrinthClient>, ops: Vec<ChangeOp>, publish: bool) {
    app.change(
        "survival",
        ChangeRequest {
            ops,
            dry_run: false,
            publish,
        },
    )
    .await
    .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn gateway_to_end_ship() {
    let fake = modrinth().start().await;
    let tmp = tempfile::tempdir().unwrap();
    let server_dir = tmp.path().join("server");
    std::fs::create_dir_all(server_dir.join("mods")).unwrap();

    // Gateway
    let app: Arc<App<ModrinthClient>> = App::new(
        es_server::paths::DataDir::at(&tmp.path().join("gw")),
        ModrinthClient::new(&fake.base_url()),
    )
    .unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let public = format!("http://{}", listener.local_addr().unwrap());
    app.set_config("public_url", &public).await.unwrap();
    let router = es_server::http::public_router(app.clone());
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let code = app
        .register(RegisterRequest {
            gateway_id: "survival".into(),
            dir: server_dir.to_string_lossy().into(),
            display_name: "みんなのサバイバル".into(),
            target: Some(Target {
                mc_version: "1.21.1".into(),
                loader: Loader::Fabric,
                loader_version: "0.16.5".into(),
            }),
            server_address: Some("mc.example.com".into()),
        })
        .await
        .unwrap()
        .connection_code;
    change(
        &app,
        vec![add("alpha"), add("serveronly"), add("clientonly")],
        true,
    )
    .await;
    assert_eq!(
        names(&server_dir.join("mods")),
        vec!["AAAA-1.0.jar", "BBBB-1.0.jar", "SSSS-1.0.jar"]
    );

    // End Ship
    unsafe { std::env::set_var("END_SHIP_TOKEN_STORE", "file") };
    // ユーザ MOD の照合は偽の Modrinth に向ける
    unsafe { std::env::set_var("END_SHIP_MODRINTH_URL", fake.base_url()) };
    let client = Client::open(es_client::paths::DataDir::resolve(Some(
        tmp.path().join("es"),
    )))
    .await
    .unwrap();
    let profile = client
        .add_gateway(ConnectionCode::parse(&code).unwrap(), None)
        .await
        .unwrap()
        .profile;
    let rec = Recorder::default();
    let sync = || async {
        let p = client.find(None).await.unwrap();
        let prep = client.prepare(&p, &rec).await?;
        client.apply(&prep, &|_| {}).await
    };
    sync().await.unwrap();
    let inst = client.data().instance(&profile.instance_id);
    let mods = inst.join("minecraft/mods");
    assert_eq!(
        names(&mods),
        vec!["AAAA-1.0.jar", "BBBB-1.0.jar", "CCCC-1.0.jar"]
    );
    assert_eq!(
        std::fs::read(mods.join("AAAA-1.0.jar")).unwrap(),
        jar("alpha")
    );

    // 未公開のリビジョンはクライアントに見えない
    change(&app, vec![add("delta")], false).await;
    assert_eq!(names(&server_dir.join("mods")).len(), 4);
    let st = client.status(&profile.key).await.unwrap();
    let ch = st.remote.unwrap().changes;
    assert_eq!(ch.added + ch.updated + ch.removed, 0);
    sync().await.unwrap();
    assert!(!mods.join("DDDD-1.0.jar").exists());
    app.publish("survival").await.unwrap();
    sync().await.unwrap();
    assert!(mods.join("DDDD-1.0.jar").exists());

    // 削除は依存ごと消え、手で置いた jar は残る
    std::fs::write(mods.join("mine.jar"), b"mine").unwrap();
    change(
        &app,
        vec![ChangeOp::Remove {
            item_id: ItemId::modrinth("AAAA"),
        }],
        true,
    )
    .await;
    sync().await.unwrap();
    assert_eq!(
        names(&mods),
        vec!["CCCC-1.0.jar", "DDDD-1.0.jar", "mine.jar"]
    );

    // 無効なら起動しない
    app.update(
        "survival",
        UpdateGatewayRequest {
            enabled: Some(false),
            disabled_message: Some("メンテナンス".into()),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    let e = client
        .launch(&profile.key, Default::default(), &rec, &|_| {})
        .await
        .unwrap_err();
    assert!(matches!(e, Error::Gateway(GatewayError::Disabled(m)) if m == "メンテナンス"));
    assert_eq!(*rec.0.lock().unwrap(), 0);
    app.update(
        "survival",
        UpdateGatewayRequest {
            enabled: Some(true),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    client
        .launch(&profile.key, Default::default(), &rec, &|_| {})
        .await
        .unwrap();
    assert_eq!(*rec.0.lock().unwrap(), 1);

    // token を作り直すと、古い token では接続できない
    app.rotate_token("survival").await.unwrap();
    let e = client
        .launch(&profile.key, Default::default(), &rec, &|_| {})
        .await
        .unwrap_err();
    assert!(matches!(e, Error::Gateway(GatewayError::Unauthorized)));
}

fn cfg_value(inst: &Path, key: &str) -> Option<String> {
    std::fs::read_to_string(inst.join("instance.cfg"))
        .unwrap()
        .lines()
        .find_map(|l| l.strip_prefix(&format!("{key}=")).map(str::to_string))
}

#[tokio::test(flavor = "multi_thread")]
async fn java_arguments_flow_from_gateway_to_instance() {
    let fake = modrinth().start().await;
    let tmp = tempfile::tempdir().unwrap();
    let server_dir = tmp.path().join("server");
    std::fs::create_dir_all(server_dir.join("mods")).unwrap();
    let app: Arc<App<ModrinthClient>> = App::new(
        es_server::paths::DataDir::at(&tmp.path().join("gw")),
        ModrinthClient::new(&fake.base_url()),
    )
    .unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let public = format!("http://{}", listener.local_addr().unwrap());
    app.set_config("public_url", &public).await.unwrap();
    let router = es_server::http::public_router(app.clone());
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let code = app
        .register(RegisterRequest {
            gateway_id: "survival".into(),
            dir: server_dir.to_string_lossy().into(),
            display_name: "みんなのサバイバル".into(),
            target: Some(Target {
                mc_version: "1.21.1".into(),
                loader: Loader::Fabric,
                loader_version: "0.16.5".into(),
            }),
            server_address: None,
        })
        .await
        .unwrap()
        .connection_code;
    app.set_jvm_args("survival", "# gc\n-Xms1G -Xmx4G\n-XX:+UseG1GC\n")
        .await
        .unwrap();

    unsafe { std::env::set_var("END_SHIP_TOKEN_STORE", "file") };
    unsafe { std::env::set_var("END_SHIP_MODRINTH_URL", fake.base_url()) };
    let client = Client::open(es_client::paths::DataDir::resolve(Some(
        tmp.path().join("es"),
    )))
    .await
    .unwrap();
    let profile = client
        .add_gateway(ConnectionCode::parse(&code).unwrap(), None)
        .await
        .unwrap()
        .profile;
    let rec = Recorder::default();
    let sync = || async {
        let p = client.find(None).await.unwrap();
        let prep = client.prepare(&p, &rec).await.unwrap();
        client.apply(&prep, &|_| {}).await.unwrap();
        prep.jvm_args_change
    };
    let inst = client.data().instance(&profile.instance_id);

    assert!(sync().await.is_none());
    assert_eq!(
        cfg_value(&inst, "JvmArgs").as_deref(),
        Some("-Xms1G -Xmx4G -XX:+UseG1GC")
    );
    assert_eq!(cfg_value(&inst, "MinMemAlloc").as_deref(), Some("1024"));
    assert_eq!(cfg_value(&inst, "MaxMemAlloc").as_deref(), Some("4096"));

    app.set_jvm_args("survival", "-Xmx6G").await.unwrap();
    let ch = sync().await.unwrap();
    assert_eq!(
        (ch.from.as_str(), ch.to.as_str()),
        ("-Xms1G -Xmx4G -XX:+UseG1GC", "-Xmx6G")
    );
    assert_eq!(cfg_value(&inst, "JvmArgs").as_deref(), Some("-Xmx6G"));
    assert_eq!(cfg_value(&inst, "MinMemAlloc"), None);

    client
        .set_jvm_args_override(&profile.key, Some("-Xmx2G -A"))
        .await
        .unwrap();
    client.sync_instance_config(&profile.key).await.unwrap();
    app.set_jvm_args("survival", "-Xmx8G").await.unwrap();
    let ch = sync().await.unwrap();
    assert_eq!(ch.to, "-Xmx8G");
    assert_eq!(cfg_value(&inst, "JvmArgs").as_deref(), Some("-Xmx2G -A"));
    assert_eq!(cfg_value(&inst, "MaxMemAlloc").as_deref(), Some("2048"));

    client
        .set_jvm_args_override(&profile.key, None)
        .await
        .unwrap();
    client.sync_instance_config(&profile.key).await.unwrap();
    assert_eq!(cfg_value(&inst, "JvmArgs").as_deref(), Some("-Xmx8G"));
}
