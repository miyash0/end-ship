use std::io::Write;
use std::sync::{Arc, Mutex};

use axum::routing::get;
use es_client::paths::DataDir;
use es_client::prism::{self, LaunchBackend, PrismBackend, PrismPin};
use es_core::{Loader, Target};

fn tar_gz(files: &[(&str, &str, u32)]) -> Vec<u8> {
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    {
        let mut t = tar::Builder::new(&mut gz);
        for (name, body, mode) in files {
            let mut h = tar::Header::new_gnu();
            h.set_size(body.len() as u64);
            h.set_mode(*mode);
            h.set_cksum();
            t.append_data(&mut h, name, body.as_bytes()).unwrap();
        }
        t.finish().unwrap();
    }
    gz.finish().unwrap()
}

fn sha256(b: &[u8]) -> String {
    use sha2::Digest;
    hex::encode(sha2::Sha256::digest(b))
}

async fn serve(body: Vec<u8>) -> (String, Arc<Mutex<u32>>, tokio::task::JoinHandle<()>) {
    let hits = Arc::new(Mutex::new(0));
    let h2 = hits.clone();
    let app = axum::Router::new().route(
        "/prism.tar.gz",
        get(move || {
            let b = body.clone();
            let h = h2.clone();
            async move {
                *h.lock().unwrap() += 1;
                b
            }
        }),
    );
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    let task = tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    (base, hits, task)
}

fn pin(url: &str, sha: &str, version: &str) -> PrismPin {
    let toml = format!(
        "version = \"{version}\"\n[assets.{}]\nurl = \"{url}\"\nsha256 = \"{sha}\"\nexe = \"PrismLauncher\"\n",
        prism::platform_key()
    );
    toml::from_str(&toml).unwrap()
}

const SCRIPT: &str = "#!/bin/sh\necho \"$PWD|$*\" > \"$PRISM_TEST_OUT\"\n";

#[tokio::test]
async fn embedded_pin_covers_supported_platforms() {
    let p = PrismPin::embedded();
    assert_eq!(p.version, "11.1.1");
    for k in [
        "windows-x86_64",
        "linux-x86_64",
        "macos-aarch64",
        "macos-x86_64",
    ] {
        assert_eq!(p.assets[k].sha256.len(), 64, "{k}");
    }
}

#[tokio::test]
async fn fetch_verify_and_reuse() {
    let archive = tar_gz(&[
        ("PrismLauncher-11/PrismLauncher", SCRIPT, 0o755),
        ("PrismLauncher-11/portable.txt", "", 0o644),
    ]);
    let (base, hits, _t) = serve(archive.clone()).await;
    let t = tempfile::tempdir().unwrap();
    let data = DataDir::resolve(Some(t.path().into()));
    data.ensure().unwrap();
    let http = reqwest::Client::new();

    let bad = pin(&format!("{base}/prism.tar.gz"), &"0".repeat(64), "1");
    assert!(
        prism::ensure_prism(&data, &http, &bad, &|_, _| {})
            .await
            .is_err()
    );
    assert!(!data.prism().join("PrismLauncher").exists());

    let good = pin(&format!("{base}/prism.tar.gz"), &sha256(&archive), "1");
    let inst = prism::ensure_prism(&data, &http, &good, &|_, _| {})
        .await
        .unwrap();
    assert_eq!(inst.exe, data.prism().join("PrismLauncher"));
    assert!(
        data.prism().join("portable.txt").exists(),
        "single top-level folder is flattened"
    );
    std::fs::create_dir_all(data.instance("keep")).unwrap();
    prism::ensure_prism(&data, &http, &good, &|_, _| {})
        .await
        .unwrap();
    assert_eq!(
        *hits.lock().unwrap(),
        2,
        "same version is not fetched again"
    );

    let newer = pin(&format!("{base}/prism.tar.gz"), &sha256(&archive), "2");
    prism::ensure_prism(&data, &http, &newer, &|_, _| {})
        .await
        .unwrap();
    assert_eq!(*hits.lock().unwrap(), 3);
    assert!(data.instance("keep").exists());
}

#[test]
fn mmc_pack_for_each_loader() {
    let t = tempfile::tempdir().unwrap();
    let cases = [
        (
            Loader::Fabric,
            "0.16.5",
            vec![
                "net.minecraft",
                "net.fabricmc.intermediary",
                "net.fabricmc.fabric-loader",
            ],
        ),
        (
            Loader::Quilt,
            "0.26.0",
            vec![
                "net.minecraft",
                "net.fabricmc.intermediary",
                "org.quiltmc.quilt-loader",
            ],
        ),
        (
            Loader::Forge,
            "47.3.0",
            vec!["net.minecraft", "net.minecraftforge"],
        ),
        (
            Loader::NeoForge,
            "21.1.50",
            vec!["net.minecraft", "net.neoforged"],
        ),
    ];
    for (loader, lv, uids) in cases {
        let dir = t.path().join(loader.as_str());
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("instance.cfg"),
            "JoinServerOnLaunch=false\nname=old\n",
        )
        .unwrap();
        prism::write_instance(
            &dir,
            "みんなのサバイバル",
            &Target {
                mc_version: "1.21.1".into(),
                loader,
                loader_version: lv.into(),
            },
        )
        .unwrap();
        let pack: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(dir.join("mmc-pack.json")).unwrap())
                .unwrap();
        let got: Vec<&str> = pack["components"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["uid"].as_str().unwrap())
            .collect();
        assert_eq!(got, uids);
        assert_eq!(pack["components"][0]["version"], "1.21.1");
        assert_eq!(
            pack["components"].as_array().unwrap().last().unwrap()["version"],
            lv
        );
        let cfg = std::fs::read_to_string(dir.join("instance.cfg")).unwrap();
        assert!(
            cfg.contains("name=みんなのサバイバル")
                && cfg.contains("InstanceType=OneSix")
                && cfg.contains("JoinServerOnLaunch=false"),
            "{cfg}"
        );
        assert!(!cfg.contains("name=old"));
    }
}

#[cfg(unix)]
#[tokio::test]
async fn launch_passes_dir_instance_and_server() {
    let t = tempfile::tempdir().unwrap();
    let dir = t.path().join("prism");
    std::fs::create_dir_all(&dir).unwrap();
    let exe = dir.join("PrismLauncher");
    let mut f = std::fs::File::create(&exe).unwrap();
    f.write_all(SCRIPT.as_bytes()).unwrap();
    drop(f);
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
    let out = t.path().join("out.txt");
    unsafe { std::env::set_var("PRISM_TEST_OUT", &out) };
    let b = PrismBackend::new(prism::PrismInstall {
        dir: dir.clone(),
        exe,
        version: "x".into(),
    });
    b.launch("es-survival", Some("mc.example.com")).unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while !out.exists() {
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    std::thread::sleep(std::time::Duration::from_millis(50));
    let got = std::fs::read_to_string(&out).unwrap();
    let canon = std::fs::canonicalize(&dir).unwrap();
    assert_eq!(
        got.trim(),
        format!(
            "{}|--dir {} --launch es-survival --server mc.example.com",
            canon.display(),
            dir.display()
        )
    );
}

#[cfg(unix)]
#[test]
fn running_detection_uses_the_game_directory() {
    let t = tempfile::tempdir().unwrap();
    let inst = t.path().join("es-a");
    std::fs::create_dir_all(inst.join("minecraft")).unwrap();
    let b = PrismBackend::new(prism::PrismInstall {
        dir: t.path().into(),
        exe: "x".into(),
        version: "x".into(),
    });
    assert!(!b.is_running(&inst));
    let mut child = std::process::Command::new("sleep")
        .arg("30")
        .current_dir(inst.join("minecraft"))
        .spawn()
        .unwrap();
    std::thread::sleep(std::time::Duration::from_millis(100));
    assert!(b.is_running(&inst));
    child.kill().unwrap();
    child.wait().unwrap();
    assert!(!b.is_running(&inst));
}

fn cfg_of(dir: &std::path::Path) -> std::collections::BTreeMap<String, String> {
    std::fs::read_to_string(dir.join("instance.cfg"))
        .unwrap()
        .lines()
        .filter_map(|l| l.split_once('='))
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

fn instance_with(cfg: &str) -> (tempfile::TempDir, std::path::PathBuf) {
    let t = tempfile::tempdir().unwrap();
    let dir = t.path().join("i");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("instance.cfg"), cfg).unwrap();
    (t, dir)
}

#[test]
fn jvm_args_write_memory_and_arguments() {
    let (_t, dir) = instance_with("JavaPath=/usr/bin/java\nname=x\n");
    prism::write_jvm_args(&dir, "-Xms1G -Xmx4G -XX:+UseG1GC").unwrap();
    let c = cfg_of(&dir);
    assert_eq!(c["OverrideJavaArgs"], "true");
    assert_eq!(c["JvmArgs"], "-Xms1G -Xmx4G -XX:+UseG1GC");
    assert_eq!(c["OverrideMemory"], "true");
    assert_eq!(c["MinMemAlloc"], "1024");
    assert_eq!(c["MaxMemAlloc"], "4096");
    assert_eq!(c["JavaPath"], "/usr/bin/java");
}

#[test]
fn jvm_args_write_only_the_memory_key_that_exists() {
    let (_t, dir) = instance_with("MinMemAlloc=512\nMaxMemAlloc=1024\n");
    prism::write_jvm_args(&dir, "-Xmx6G").unwrap();
    let c = cfg_of(&dir);
    assert_eq!(c["MaxMemAlloc"], "6144");
    assert!(!c.contains_key("MinMemAlloc"));
    prism::write_jvm_args(&dir, "-Xms2G -A").unwrap();
    let c = cfg_of(&dir);
    assert_eq!(c["MinMemAlloc"], "2048");
    assert!(!c.contains_key("MaxMemAlloc"));
    prism::write_jvm_args(&dir, "-A").unwrap();
    let c = cfg_of(&dir);
    assert!(!c.contains_key("OverrideMemory"));
    assert_eq!(c["JvmArgs"], "-A");
}

#[test]
fn jvm_args_empty_removes_the_keys_and_keeps_others() {
    let (_t, dir) = instance_with(
        "JavaPath=/j\nOverrideJavaArgs=true\nJvmArgs=-A\nOverrideMemory=true\nMinMemAlloc=1\nMaxMemAlloc=2\n",
    );
    prism::write_jvm_args(&dir, "").unwrap();
    let c = cfg_of(&dir);
    for k in [
        "OverrideJavaArgs",
        "JvmArgs",
        "OverrideMemory",
        "MinMemAlloc",
        "MaxMemAlloc",
    ] {
        assert!(!c.contains_key(k), "{k}");
    }
    assert_eq!(c["JavaPath"], "/j");
}

#[test]
fn write_instance_keeps_the_jvm_keys() {
    let (_t, dir) = instance_with("");
    prism::write_jvm_args(&dir, "-Xmx4G").unwrap();
    prism::write_instance(
        &dir,
        "n",
        &Target {
            mc_version: "1.21.1".into(),
            loader: Loader::Fabric,
            loader_version: "0.16.5".into(),
        },
    )
    .unwrap();
    assert_eq!(cfg_of(&dir)["JvmArgs"], "-Xmx4G");
}
