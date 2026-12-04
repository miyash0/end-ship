//! 偽の Gateway と偽の Prism に対して CLI を通しで動かす
use std::process::{Command, Stdio};

use assert_cmd::cargo::CommandCargoExt;
use axum::Json;
use axum::extract::Path;
use axum::http::HeaderMap;
use axum::response::IntoResponse;
use axum::routing::get;
use es_core::*;

const TOKEN: &str = "es_clitoken";

fn tar_gz(script: &str) -> Vec<u8> {
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    {
        let mut t = tar::Builder::new(&mut gz);
        let mut h = tar::Header::new_gnu();
        h.set_size(script.len() as u64);
        h.set_mode(0o755);
        h.set_cksum();
        t.append_data(&mut h, "PrismLauncher", script.as_bytes())
            .unwrap();
        t.finish().unwrap();
    }
    gz.finish().unwrap()
}

async fn fake(base_holder: std::sync::Arc<std::sync::OnceLock<String>>, prism: Vec<u8>) -> String {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    base_holder.set(base.clone()).unwrap();
    let jar_a = b"jar-a".to_vec();
    let jar_x = b"jar-x".to_vec();
    let b2 = base_holder.clone();
    let item = move |id: &str, file: &str, body: &[u8], req: Requirement| Item {
        item_id: ItemId::modrinth(id),
        kind: ItemKind::Mod,
        path: format!("mods/{file}"),
        download: Download::Url(format!("{}/cdn/{file}", b2.get().unwrap())),
        hashes: Hashes::of(body),
        size: body.len() as u64,
        requirement: req,
        reason: InstallReason::Explicit,
        title: id.into(),
        tags: vec![],
        comment: Some("コメント".into()),
        mod_info: None,
        file: None,
    };
    let manifest = Manifest {
        format_version: 1,
        revision: 5,
        gateway_id: "survival".into(),
        target: Target {
            mc_version: "1.21.1".into(),
            loader: Loader::Fabric,
            loader_version: "0.16.5".into(),
        },
        items: vec![
            item("A", "a.jar", &jar_a, Requirement::Required),
            item("X", "x.jar", &jar_x, Requirement::Optional),
        ],
    };
    let ok = |h: &HeaderMap| {
        h.get("authorization").and_then(|v| v.to_str().ok()) == Some(&format!("Bearer {TOKEN}"))
    };
    let app = axum::Router::new()
        .route("/api/v1/info", get(|| async { Json(serde_json::json!({"gateway_version":"0.1.0","api_version":1,"min_client_version":"0.1.0-beta.1"})) }))
        .route(
            "/api/v1/gateways/survival",
            get(move |h: HeaderMap| async move {
                if !ok(&h) {
                    return axum::http::StatusCode::UNAUTHORIZED.into_response();
                }
                Json(serde_json::json!({"gateway_id":"survival","display_name":"みんなのサバイバル","target":{"mc_version":"1.21.1","loader":"fabric","loader_version":"0.16.5"},"server_address":"mc.example.com","revision":5,"jvm_args":"-Xms1G -Xmx4G -XX:+UseG1GC"})).into_response()
            }),
        )
        .route(
            "/api/v1/gateways/survival/manifest",
            get(move |h: HeaderMap| {
                let m = manifest.clone();
                async move { if ok(&h) { Json(m).into_response() } else { axum::http::StatusCode::UNAUTHORIZED.into_response() } }
            }),
        )
        .route(
            "/cdn/{f}",
            get(move |Path(f): Path<String>| {
                let (a, x) = (jar_a.clone(), jar_x.clone());
                async move { if f == "a.jar" { a } else { x } }
            }),
        )
        .route("/prism.tar.gz", get(move || { let p = prism.clone(); async move { p } }));
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    base
}

fn run(data: &std::path::Path, args: &[&str]) -> (i32, String, String) {
    let o = Command::cargo_bin("end-ship")
        .unwrap()
        .arg("--data-dir")
        .arg(data)
        .args(args)
        .env("END_SHIP_TOKEN_STORE", "file")
        .env("LC_ALL", "ja_JP.UTF-8")
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    (
        o.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&o.stdout).into(),
        String::from_utf8_lossy(&o.stderr).into(),
    )
}

#[tokio::test(flavor = "multi_thread")]
async fn add_sync_launch_remove() {
    let t = tempfile::tempdir().unwrap();
    let out_file = t.path().join("prism-args.txt");
    let script = format!("#!/bin/sh\necho \"$*\" > '{}'\n", out_file.display());
    let archive = tar_gz(&script);
    let holder = std::sync::Arc::new(std::sync::OnceLock::new());
    let base = fake(holder, archive.clone()).await;
    let data = t.path().join("data");
    let code = format!(
        "endship://{}/survival?token={TOKEN}&tls=0",
        base.trim_start_matches("http://")
    );

    let (c, so, se) = run(&data, &["gateway", "add", &code]);
    assert_eq!(c, 0, "{so}{se}");
    assert!(so.contains("みんなのサバイバル"), "{so}");

    let (c, so, _) = run(&data, &["gateway", "list", "--json"]);
    assert_eq!(c, 0);
    let v: serde_json::Value = serde_json::from_str(&so).unwrap();
    assert_eq!(v[0]["gateway_id"], "survival");

    let (c, so, _) = run(&data, &["optional", "list", "--json"]);
    assert_eq!(c, 0, "{so}");
    let v: serde_json::Value = serde_json::from_str(&so).unwrap();
    assert_eq!(v[0]["item_id"], "modrinth:X");
    assert_eq!(v[0]["enabled"], false);

    let (c, _, _) = run(&data, &["sync"]);
    assert_eq!(c, 3);

    let (c, so, se) = run(&data, &["optional", "enable", "X"]);
    assert_eq!(c, 0, "{so}{se}");
    let (c, so, se) = run(&data, &["sync", "-y"]);
    assert_eq!(c, 0, "{so}{se}");
    let instances = data.join("prism/instances");
    let inst = std::fs::read_dir(&instances)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    assert!(inst.join("minecraft/mods/a.jar").exists());
    assert!(inst.join("minecraft/mods/x.jar").exists());

    let (c, so, _) = run(&data, &["status", "--json"]);
    assert_eq!(c, 0, "{so}");
    let v: serde_json::Value = serde_json::from_str(&so).unwrap();
    assert_eq!(v["local_revision"], 5);

    use sha2::Digest;
    let pin = t.path().join("pin.toml");
    let key = format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH);
    std::fs::write(&pin, format!("version = \"t\"\n[assets.{key}]\nurl = \"{base}/prism.tar.gz\"\nsha256 = \"{}\"\nexe = \"PrismLauncher\"\n", hex::encode(sha2::Sha256::digest(&archive)))).unwrap();
    let o = Command::cargo_bin("end-ship")
        .unwrap()
        .arg("--data-dir")
        .arg(&data)
        .args(["launch", "-y"])
        .env("END_SHIP_TOKEN_STORE", "file")
        .env("LC_ALL", "ja_JP.UTF-8")
        .env("END_SHIP_PRISM_PIN", &pin)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while !out_file.exists() {
        assert!(
            std::time::Instant::now() < deadline,
            "prism was not started"
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    std::thread::sleep(std::time::Duration::from_millis(50));
    let args = std::fs::read_to_string(&out_file).unwrap();
    assert!(
        args.contains("--launch es-survival-") && args.contains("--server mc.example.com"),
        "{args}"
    );

    let (c, _, _) = run(&data, &["gateway", "remove", "-y"]);
    assert_eq!(c, 0);
    assert!(std::fs::read_dir(&instances).unwrap().next().is_none());
}

fn run_in(data: &std::path::Path, args: &[&str], input: &str) -> (i32, String, String) {
    use std::io::Write;
    let mut child = Command::cargo_bin("end-ship")
        .unwrap()
        .arg("--data-dir")
        .arg(data)
        .args(args)
        .env("END_SHIP_TOKEN_STORE", "file")
        .env("LC_ALL", "ja_JP.UTF-8")
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let o = child.wait_with_output().unwrap();
    (
        o.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&o.stdout).into(),
        String::from_utf8_lossy(&o.stderr).into(),
    )
}

/// 偽の Gateway に開通したデータディレクトリを作る
async fn added() -> (tempfile::TempDir, std::path::PathBuf, String) {
    let t = tempfile::tempdir().unwrap();
    let holder = std::sync::Arc::new(std::sync::OnceLock::new());
    let base = fake(holder, tar_gz("#!/bin/sh\n")).await;
    let data = t.path().join("data");
    let code = format!(
        "endship://{}/survival?token={TOKEN}&tls=0",
        base.trim_start_matches("http://")
    );
    let (c, so, se) = run(&data, &["gateway", "add", &code]);
    assert_eq!(c, 0, "{so}{se}");
    (t, data, base)
}

fn listed(data: &std::path::Path) -> serde_json::Value {
    let (c, so, se) = run(data, &["gateway", "list", "--json"]);
    assert_eq!(c, 0, "{so}{se}");
    serde_json::from_str::<serde_json::Value>(&so).unwrap()[0].clone()
}

#[tokio::test(flavor = "multi_thread")]
async fn set_url_and_token() {
    let (_t, data, base) = added().await;
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let dead = format!("http://127.0.0.1:{port}");
    let (c, so, se) = run(&data, &["gateway", "set", "--url", &dead]);
    assert_eq!(c, 1, "{so}{se}");
    assert_eq!(listed(&data)["base_url"], base.as_str());
    let (c, so, se) = run(&data, &["gateway", "set", "--url", &dead, "--no-verify"]);
    assert_eq!(c, 0, "{so}{se}");
    assert_eq!(listed(&data)["base_url"], dead.as_str());
    let (c, so, se) = run(&data, &["gateway", "set", "--url", &base]);
    assert_eq!(c, 0, "{so}{se}");
    let (c, so, se) = run_in(&data, &["gateway", "token"], "es_bad\n");
    assert_eq!(c, 1, "{so}{se}");
    let (c, so, se) = run_in(&data, &["gateway", "token"], &format!("{TOKEN}\n"));
    assert_eq!(c, 0, "{so}{se}");
}

#[tokio::test(flavor = "multi_thread")]
async fn set_url_rejects_non_http() {
    let (_t, data, _) = added().await;
    let (c, so, se) = run(&data, &["gateway", "set", "--url", "mc.example.com"]);
    assert_eq!(c, 2, "{so}{se}");
}

#[tokio::test(flavor = "multi_thread")]
async fn set_name_and_clear() {
    let (_t, data, _) = added().await;
    let (c, so, se) = run(&data, &["gateway", "set", "--name", "自分の名前"]);
    assert_eq!(c, 0, "{so}{se}");
    let v = listed(&data);
    assert_eq!(v["name"], "自分の名前");
    assert_eq!(v["custom_name"], "自分の名前");
    assert_eq!(v["server_name"], "みんなのサバイバル");
    let (c, so, se) = run(&data, &["gateway", "set", "--name", ""]);
    assert_eq!(c, 0, "{so}{se}");
    let v = listed(&data);
    assert_eq!(v["name"], "みんなのサバイバル");
    assert_eq!(v["custom_name"], serde_json::Value::Null);
}

#[tokio::test(flavor = "multi_thread")]
async fn empty_token_and_empty_set_are_refused() {
    let (_t, data, _) = added().await;
    let (c, so, se) = run_in(&data, &["gateway", "token"], "\n");
    assert_eq!(c, 1, "{so}{se}");
    assert!(!so.contains("差し替えました"), "{so}");
    let (c, so, se) = run(&data, &["gateway", "set"]);
    assert_eq!(c, 2, "{so}{se}");
}

fn instance_dir(data: &std::path::Path) -> std::path::PathBuf {
    std::fs::read_dir(data.join("prism/instances"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path()
}

#[tokio::test(flavor = "multi_thread")]
async fn optional_disable_keeps_and_remove_deletes() {
    let (_t, data, _) = added().await;
    let (c, so, se) = run(&data, &["optional", "enable", "X"]);
    assert_eq!(c, 0, "{so}{se}");
    let (c, so, se) = run(&data, &["sync", "-y"]);
    assert_eq!(c, 0, "{so}{se}");
    let inst = instance_dir(&data);
    assert!(inst.join("minecraft/mods/x.jar").exists());
    let (c, so, se) = run(&data, &["optional", "disable", "X"]);
    assert_eq!(c, 0, "{so}{se}");
    assert!(!inst.join("minecraft/mods/x.jar").exists());
    assert!(inst.join(".end-ship/managed/x.jar").exists());
    let (c, so, se) = run(&data, &["optional", "enable", "X"]);
    assert_eq!(c, 0, "{so}{se}");
    assert!(inst.join("minecraft/mods/x.jar").exists());
    let (c, so, se) = run(&data, &["optional", "remove", "X"]);
    assert_eq!(c, 0, "{so}{se}");
    assert!(!inst.join("minecraft/mods/x.jar").exists());
    assert!(!inst.join(".end-ship/managed/x.jar").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn usermod_disable_and_enable() {
    let (t, data, _) = added().await;
    let (c, so, se) = run(&data, &["sync", "-y"]);
    assert_eq!(c, 0, "{so}{se}");
    let jar = t.path().join("mine.jar");
    std::fs::write(&jar, b"not really a jar").unwrap();
    let (c, so, se) = run(&data, &["usermod", "add", jar.to_str().unwrap()]);
    assert_eq!(c, 0, "{so}{se}");
    let inst = instance_dir(&data);
    assert!(inst.join("minecraft/mods/mine.jar").exists());
    let (c, so, se) = run(&data, &["usermod", "disable", "mine.jar"]);
    assert_eq!(c, 0, "{so}{se}");
    assert!(!inst.join("minecraft/mods/mine.jar").exists());
    let (c, so, se) = run(&data, &["usermod", "enable", "mine.jar"]);
    assert_eq!(c, 0, "{so}{se}");
    assert!(inst.join("minecraft/mods/mine.jar").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn mods_json_lists_all_kinds() {
    let (_t, data, _) = added().await;
    let (c, so, se) = run(&data, &["sync", "-y"]);
    assert_eq!(c, 0, "{so}{se}");
    let (c, so, se) = run(&data, &["mods", "--json"]);
    assert_eq!(c, 0, "{so}{se}");
    let v: serde_json::Value = serde_json::from_str(&so).unwrap();
    assert!(v["required"].is_array() && v["user"].is_array());
    assert_eq!(v["optional"][0]["title"], "X");
    assert_eq!(v["optional"][0]["state"]["state"], "off");
}

#[tokio::test(flavor = "multi_thread")]
async fn gateway_list_has_counts() {
    let (_t, data, _) = added().await;
    let (c, so, se) = run(&data, &["sync", "-y"]);
    assert_eq!(c, 0, "{so}{se}");
    let v = listed(&data);
    assert_eq!(v["counts"]["required"]["explicit"], 1);
    assert_eq!(v["counts"]["optional"]["explicit"], 1);
    assert_eq!(v["counts"]["optional"]["local"], 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn optional_disable_works_offline() {
    let (_t, data, _) = added().await;
    for args in [vec!["optional", "enable", "X"], vec!["sync", "-y"]] {
        let (c, so, se) = run(&data, &args);
        assert_eq!(c, 0, "{so}{se}");
    }
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let dead = format!("http://127.0.0.1:{port}");
    let (c, so, se) = run(&data, &["gateway", "set", "--url", &dead, "--no-verify"]);
    assert_eq!(c, 0, "{so}{se}");
    let (c, so, se) = run(&data, &["optional", "disable", "X"]);
    assert_eq!(c, 0, "{so}{se}");
    assert!(!instance_dir(&data).join("minecraft/mods/x.jar").exists());
}

fn cfg_value(inst: &std::path::Path, key: &str) -> Option<String> {
    std::fs::read_to_string(inst.join("instance.cfg"))
        .unwrap()
        .lines()
        .find_map(|l| l.strip_prefix(&format!("{key}=")).map(str::to_string))
}

#[tokio::test(flavor = "multi_thread")]
async fn jvm_set_show_reset() {
    let (_t, data, _) = added().await;
    let (c, so, se) = run(&data, &["sync", "-y"]);
    assert_eq!(c, 0, "{so}{se}");
    let inst = instance_dir(&data);
    assert_eq!(
        cfg_value(&inst, "JvmArgs").as_deref(),
        Some("-Xms1G -Xmx4G -XX:+UseG1GC")
    );
    assert_eq!(cfg_value(&inst, "MaxMemAlloc").as_deref(), Some("4096"));

    let (c, so, se) = run(&data, &["jvm", "set", "-Xmx6G  -A"]);
    assert_eq!(c, 0, "{so}{se}");
    assert_eq!(cfg_value(&inst, "JvmArgs").as_deref(), Some("-Xmx6G -A"));
    assert_eq!(cfg_value(&inst, "MinMemAlloc"), None);
    let (c, so, se) = run(&data, &["jvm", "show"]);
    assert_eq!(c, 0, "{so}{se}");
    assert!(so.contains("+ -Xmx6G") && so.contains("- -Xmx4G"), "{so}");
    assert!(
        so.contains("推奨: -Xms1G -Xmx4G -XX:+UseG1GC")
            && !so.contains("{value}")
            && !so.contains("%{"),
        "{so}"
    );
    let (c, so, se) = run(&data, &["jvm", "show", "--json"]);
    assert_eq!(c, 0, "{so}{se}");
    let v: serde_json::Value = serde_json::from_str(&so).unwrap();
    assert_eq!(v["override_value"], "-Xmx6G -A");
    assert_eq!(v["recommended"], "-Xms1G -Xmx4G -XX:+UseG1GC");

    let (c, so, se) = run(&data, &["jvm", "set", ""]);
    assert_eq!(c, 0, "{so}{se}");
    assert_eq!(cfg_value(&inst, "JvmArgs"), None);
    assert_eq!(cfg_value(&inst, "OverrideJavaArgs"), None);

    let (c, so, se) = run(&data, &["jvm", "reset"]);
    assert_eq!(c, 0, "{so}{se}");
    assert_eq!(
        cfg_value(&inst, "JvmArgs").as_deref(),
        Some("-Xms1G -Xmx4G -XX:+UseG1GC")
    );
}
