use std::path::Path;

use es_core::Loader;
use es_server::detect::detect;

fn mk(root: &Path, rel: &str) {
    std::fs::create_dir_all(root.join(rel)).unwrap();
}

#[test]
fn fabric() {
    let t = tempfile::tempdir().unwrap();
    mk(t.path(), "libraries/net/fabricmc/fabric-loader/0.16.5");
    mk(t.path(), "libraries/net/minecraft/server/1.21.1");
    let r = detect(t.path());
    let tg = r.target.unwrap();
    assert_eq!(
        (
            tg.mc_version.as_str(),
            tg.loader,
            tg.loader_version.as_str()
        ),
        ("1.21.1", Loader::Fabric, "0.16.5")
    );
}

#[test]
fn fabric_mc_from_server_jar_and_newest_loader() {
    let t = tempfile::tempdir().unwrap();
    mk(t.path(), "libraries/net/fabricmc/fabric-loader/0.15.11");
    mk(t.path(), "libraries/net/fabricmc/fabric-loader/0.16.5");
    mk(t.path(), ".fabric/server");
    std::fs::write(t.path().join(".fabric/server/1.20.4-server.jar"), b"").unwrap();
    let r = detect(t.path());
    let tg = r.target.unwrap();
    assert_eq!(tg.mc_version, "1.20.4");
    assert_eq!(tg.loader_version, "0.16.5");
    assert!(r.notes.iter().any(|n| n.contains("0.15.11")));
}

#[test]
fn quilt() {
    let t = tempfile::tempdir().unwrap();
    mk(t.path(), "libraries/org/quiltmc/quilt-loader/0.26.0");
    mk(t.path(), "libraries/net/minecraft/server/1.21.1");
    assert_eq!(detect(t.path()).target.unwrap().loader, Loader::Quilt);
}

#[test]
fn forge() {
    let t = tempfile::tempdir().unwrap();
    mk(t.path(), "libraries/net/minecraftforge/forge/1.20.1-47.3.0");
    let tg = detect(t.path()).target.unwrap();
    assert_eq!(
        (
            tg.mc_version.as_str(),
            tg.loader,
            tg.loader_version.as_str()
        ),
        ("1.20.1", Loader::Forge, "47.3.0")
    );
}

#[test]
fn neoforge_prefers_run_script_reference() {
    let t = tempfile::tempdir().unwrap();
    mk(t.path(), "libraries/net/neoforged/neoforge/21.1.50");
    mk(t.path(), "libraries/net/neoforged/neoforge/21.1.77");
    std::fs::write(
        t.path().join("run.sh"),
        "java @libraries/net/neoforged/neoforge/21.1.50/unix_args.txt \"$@\"\n",
    )
    .unwrap();
    let tg = detect(t.path()).target.unwrap();
    assert_eq!(
        (
            tg.mc_version.as_str(),
            tg.loader,
            tg.loader_version.as_str()
        ),
        ("1.21.1", Loader::NeoForge, "21.1.50")
    );
}

#[test]
fn neoforge_mc_mapping() {
    let t = tempfile::tempdir().unwrap();
    mk(t.path(), "libraries/net/neoforged/neoforge/20.4.237");
    assert_eq!(detect(t.path()).target.unwrap().mc_version, "1.20.4");
    let t = tempfile::tempdir().unwrap();
    mk(t.path(), "libraries/net/neoforged/neoforge/21.0.10");
    assert_eq!(detect(t.path()).target.unwrap().mc_version, "1.21");
}

#[test]
fn nothing() {
    let t = tempfile::tempdir().unwrap();
    let r = detect(t.path());
    assert!(r.target.is_none() && r.loader.is_none() && r.mc_version.is_none());
}
