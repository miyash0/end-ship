use es_client::paths::DataDir;
use es_client::secrets::{FileStore, TokenStore};

#[test]
fn file_store_roundtrip_and_permissions() {
    let t = tempfile::tempdir().unwrap();
    let d = DataDir::resolve(Some(t.path().into()));
    d.ensure().unwrap();
    let s = FileStore::new(&d);
    assert_eq!(s.get("k").unwrap(), None);
    s.set("k", "es_secret").unwrap();
    s.set("j", "es_other").unwrap();
    assert_eq!(s.get("k").unwrap().as_deref(), Some("es_secret"));
    s.delete("k").unwrap();
    assert_eq!(s.get("k").unwrap(), None);
    assert_eq!(s.get("j").unwrap().as_deref(), Some("es_other"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(d.tokens()).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }
}

#[test]
fn env_forces_file_store() {
    let t = tempfile::tempdir().unwrap();
    let d = DataDir::resolve(Some(t.path().into()));
    d.ensure().unwrap();
    unsafe { std::env::set_var("END_SHIP_TOKEN_STORE", "file") };
    let (s, fallback) = es_client::secrets::open(&d);
    assert!(fallback);
    s.set("a", "b").unwrap();
    assert!(d.tokens().exists());
}
