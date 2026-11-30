use es_core::{ItemKind, validate_item_path};

#[test]
fn accepts_valid_paths() {
    assert!(validate_item_path(ItemKind::Mod, "mods/a.jar").is_ok());
    assert!(validate_item_path(ItemKind::File, "config/x/y.toml").is_ok());
    assert!(validate_item_path(ItemKind::File, "resourcepacks/p.zip").is_ok());
}

#[test]
fn rejects_invalid_paths() {
    for p in [
        "",
        "/mods/a.jar",
        "C:/a.jar",
        "mods\\a.jar",
        "mods/../a.jar",
        "mods/./a.jar",
        "mods/sub/a.jar",
        "mods/",
        "mods//a.jar",
    ] {
        assert!(validate_item_path(ItemKind::Mod, p).is_err(), "mod {p:?}");
    }
    for p in [
        "saves/a",
        "mods/a.jar",
        "config",
        "config/",
        "config/../x",
        "c:/config/a",
    ] {
        assert!(validate_item_path(ItemKind::File, p).is_err(), "file {p:?}");
    }
}
