#![allow(dead_code)]
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use es_api::admin::RegisterRequest;
use es_core::*;
use es_modrinth::{FakeHandle, FakeModrinth, ModrinthClient, fake};
use es_server::App;
use es_server::paths::DataDir;

pub fn fabric_jar(mod_id: &str, env: &str) -> Vec<u8> {
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut z = zip::ZipWriter::new(&mut buf);
        z.start_file("fabric.mod.json", zip::write::SimpleFileOptions::default())
            .unwrap();
        write!(
            z,
            r#"{{"schemaVersion":1,"id":"{mod_id}","version":"1.0","environment":"{env}"}}"#
        )
        .unwrap();
        z.finish().unwrap();
    }
    buf.into_inner()
}

pub fn target() -> Target {
    Target {
        mc_version: "1.21.1".into(),
        loader: Loader::Fabric,
        loader_version: "0.16.5".into(),
    }
}

fn dep(p: &str) -> Dependency {
    Dependency {
        project_id: Some(p.into()),
        version_id: None,
        dependency_type: DependencyType::Required,
    }
}

/// A → B（両方）、A → C（クライアント専用）。D は単体。
pub fn modrinth() -> FakeModrinth {
    let mut f = FakeModrinth::new();
    f.add_project(fake::project(
        "AAAA",
        "alpha",
        EnvSupport::Required,
        EnvSupport::Required,
    ));
    f.add_project(fake::project(
        "BBBB",
        "beta",
        EnvSupport::Required,
        EnvSupport::Required,
    ));
    f.add_project(fake::project(
        "CCCC",
        "gamma",
        EnvSupport::Required,
        EnvSupport::Unsupported,
    ));
    f.add_project(fake::project(
        "DDDD",
        "delta",
        EnvSupport::Required,
        EnvSupport::Required,
    ));
    let mut a = fake::version("a1", "AAAA", "1.0.0", &["fabric"], &["1.21.1"]);
    a.dependencies = vec![dep("BBBB"), dep("CCCC")];
    f.add_version(a, fabric_jar("alpha", "*"));
    f.add_version(
        fake::version("b1", "BBBB", "2.0.0", &["fabric"], &["1.21.1"]),
        fabric_jar("beta", "*"),
    );
    f.add_version(
        fake::version("c1", "CCCC", "3.0.0", &["fabric"], &["1.21.1"]),
        fabric_jar("gamma", "client"),
    );
    f.add_version(
        fake::version("d1", "DDDD", "4.0.0", &["fabric"], &["1.21.1"]),
        fabric_jar("delta", "*"),
    );
    f
}

pub struct Env {
    pub app: Arc<App<ModrinthClient>>,
    pub fake: FakeHandle,
    pub server_dir: PathBuf,
    _tmp: tempfile::TempDir,
}

pub async fn setup_with(f: FakeModrinth) -> Env {
    let tmp = tempfile::tempdir().unwrap();
    let server_dir = tmp.path().join("server");
    std::fs::create_dir_all(server_dir.join("mods")).unwrap();
    let fake = f.start().await;
    let app = App::new(
        DataDir::at(&tmp.path().join("data")),
        ModrinthClient::new(&fake.base_url()),
    )
    .unwrap();
    Env {
        app,
        fake,
        server_dir,
        _tmp: tmp,
    }
}

pub async fn setup() -> Env {
    setup_with(modrinth()).await
}

pub async fn register(env: &Env, id: &str) -> String {
    let r = env
        .app
        .register(RegisterRequest {
            gateway_id: id.into(),
            dir: env.server_dir.to_string_lossy().into(),
            display_name: format!("Server {id}"),
            target: Some(target()),
            server_address: Some("mc.example.com".into()),
        })
        .await
        .unwrap();
    r.connection_code
}

pub fn mods(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir.join("mods"))
        .unwrap()
        .flatten()
        .map(|e| e.file_name().into_string().unwrap())
        .collect();
    v.sort();
    v
}
