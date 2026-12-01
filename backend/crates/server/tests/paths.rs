use es_server::config::Config;
use es_server::paths::DataDir;

#[test]
fn flag_wins_over_env() {
    let a = tempfile::tempdir().unwrap();
    let b = tempfile::tempdir().unwrap();
    // 環境変数はこのテストの中でだけ使う
    unsafe { std::env::set_var("END_SHIP_GATEWAY_DATA_DIR", b.path()) };
    assert_eq!(DataDir::resolve(Some(a.path().into())).root(), a.path());
    assert_eq!(DataDir::resolve(None).root(), b.path());
    unsafe { std::env::remove_var("END_SHIP_GATEWAY_DATA_DIR") };
    assert!(DataDir::resolve(None).root().ends_with("end-ship-gateway"));
}

#[test]
fn ensure_creates_layout() {
    let t = tempfile::tempdir().unwrap();
    let d = DataDir::resolve(Some(t.path().join("x")));
    d.ensure().unwrap();
    for p in [d.files(), d.cache(), d.logs()] {
        assert!(p.is_dir(), "{p:?}");
    }
    assert_eq!(d.db(), t.path().join("x/gateway.db"));
}

#[test]
fn config_defaults_save_and_set() {
    let t = tempfile::tempdir().unwrap();
    let d = DataDir::resolve(Some(t.path().into()));
    d.ensure().unwrap();
    let mut c = Config::load(&d).unwrap();
    assert_eq!(c.listen.to_string(), "127.0.0.1:25590");
    assert_eq!(c.admin_listen.to_string(), "127.0.0.1:25591");
    assert_eq!(c.public_base_url(), "http://127.0.0.1:25590");
    c.set("public_url", "https://mc.example.com/endship/")
        .unwrap();
    c.set("listen", "0.0.0.0:8000").unwrap();
    assert!(c.set("nope", "x").is_err());
    assert!(c.set("listen", "bad").is_err());
    c.save(&d).unwrap();
    let c2 = Config::load(&d).unwrap();
    assert_eq!(c2.public_base_url(), "https://mc.example.com/endship");
    assert_eq!(c2.listen.to_string(), "0.0.0.0:8000");
}

#[test]
fn admin_token_is_stable_and_private() {
    let t = tempfile::tempdir().unwrap();
    let d = DataDir::resolve(Some(t.path().into()));
    d.ensure().unwrap();
    let a = es_server::admin_token::load_or_create(&d).unwrap();
    let b = es_server::admin_token::load_or_create(&d).unwrap();
    assert_eq!(a, b);
    assert!(a.len() >= 40);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(d.admin_token())
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}

#[test]
fn public_url_is_suggested_for_unreachable_listen_addresses() {
    let t = tempfile::tempdir().unwrap();
    let d = DataDir::resolve(Some(t.path().into()));
    d.ensure().unwrap();
    let mut c = Config::load(&d).unwrap();
    for (addr, warn) in [
        ("127.0.0.1:25590", true),
        ("0.0.0.0:25590", true),
        ("[::]:25590", true),
        ("192.168.1.10:25590", false),
    ] {
        assert_eq!(c.needs_public_url(addr.parse().unwrap()), warn, "{addr}");
    }
    c.set("public_url", "https://mc.example.com/endship")
        .unwrap();
    assert!(!c.needs_public_url("0.0.0.0:25590".parse().unwrap()));
}
