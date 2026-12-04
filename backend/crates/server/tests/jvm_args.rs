mod common;
use common::*;

fn file(env: &Env) -> std::path::PathBuf {
    env.server_dir.join("end-gateway").join("jvm-args.txt")
}

#[tokio::test]
async fn missing_file_means_no_recommendation() {
    let env = setup().await;
    register(&env, "a").await;
    let r = env.app.jvm_args("a").await.unwrap();
    assert_eq!(r.raw, "");
    assert_eq!(r.effective, None);
    assert_eq!(r.warning, None);
}

#[tokio::test]
async fn comment_only_file_means_no_recommendation() {
    let env = setup().await;
    register(&env, "a").await;
    std::fs::create_dir_all(file(&env).parent().unwrap()).unwrap();
    std::fs::write(file(&env), "# nothing\n\n").unwrap();
    let r = env.app.jvm_args("a").await.unwrap();
    assert_eq!(r.raw, "# nothing\n\n");
    assert_eq!(r.effective, None);
    assert_eq!(r.warning, None);
}

#[tokio::test]
async fn write_then_read_round_trips() {
    let env = setup().await;
    register(&env, "a").await;
    let raw = "# gc\n-Xmx4G\n  -XX:+UseG1GC\n";
    let w = env.app.set_jvm_args("a", raw).await.unwrap();
    assert_eq!(w.raw, raw);
    let r = env.app.jvm_args("a").await.unwrap();
    assert_eq!(r.raw, raw);
    assert_eq!(r.effective.as_deref(), Some("-Xmx4G -XX:+UseG1GC"));
    assert_eq!(std::fs::read_to_string(file(&env)).unwrap(), raw);
}

#[tokio::test]
async fn empty_raw_empties_the_file() {
    let env = setup().await;
    register(&env, "a").await;
    env.app.set_jvm_args("a", "-A").await.unwrap();
    let r = env.app.set_jvm_args("a", "").await.unwrap();
    assert_eq!(r.effective, None);
    assert_eq!(std::fs::read_to_string(file(&env)).unwrap(), "");
}

#[tokio::test]
async fn too_long_is_rejected_and_file_stays() {
    let env = setup().await;
    register(&env, "a").await;
    env.app.set_jvm_args("a", "-A").await.unwrap();
    let long = format!("-D{}", "x".repeat(999));
    assert_eq!(long.len(), 1001);
    let e = env.app.set_jvm_args("a", &long).await.unwrap_err();
    assert_eq!((e.status, e.code), (400, "invalid_jvm_args"));
    assert_eq!(std::fs::read_to_string(file(&env)).unwrap(), "-A");
    let ok = format!("-D{}", "x".repeat(998));
    env.app.set_jvm_args("a", &ok).await.unwrap();
}

#[tokio::test]
async fn unreadable_or_oversized_file_warns() {
    let env = setup().await;
    register(&env, "a").await;
    std::fs::create_dir_all(file(&env)).unwrap();
    let r = env.app.jvm_args("a").await.unwrap();
    assert_eq!(r.effective, None);
    assert!(r.warning.is_some());
    std::fs::remove_dir(file(&env)).unwrap();
    std::fs::write(file(&env), "x".repeat(1001)).unwrap();
    let r = env.app.jvm_args("a").await.unwrap();
    assert_eq!(r.effective, None);
    assert!(r.warning.is_some());
}

#[tokio::test]
async fn unknown_gateway_is_404() {
    let env = setup().await;
    let e = env.app.jvm_args("nope").await.unwrap_err();
    assert_eq!(e.status, 404);
}
