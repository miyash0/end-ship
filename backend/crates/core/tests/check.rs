mod common;
use common::mod_item;
use es_core::*;

#[test]
fn ok_when_no_conflicts() {
    let items = vec![
        mod_item("a", "mods/a.jar", Some("a"), EnvSupport::Required),
        mod_item("b", "mods/b.jar", None, EnvSupport::Required),
        mod_item("c", "mods/c.jar", None, EnvSupport::Required),
    ];
    assert_eq!(check_items(&items), Ok(()));
}

#[test]
fn detects_same_path_same_mod_id_and_incompatible() {
    let a = mod_item("a", "mods/a.jar", Some("dup"), EnvSupport::Required);
    let b = mod_item("b", "mods/a.jar", Some("dup"), EnvSupport::Required);
    let mut c = mod_item("c", "mods/c.jar", None, EnvSupport::Required);
    c.mod_info.as_mut().unwrap().incompatible_with = vec![ItemId::modrinth("a")];
    let errs = check_items(&[a, b, c]).unwrap_err();
    assert!(errs.contains(&Conflict::SamePath {
        path: "mods/a.jar".into(),
        items: vec![ItemId::modrinth("a"), ItemId::modrinth("b")]
    }));
    assert!(errs.contains(&Conflict::SameModId {
        mod_id: "dup".into(),
        items: vec![ItemId::modrinth("a"), ItemId::modrinth("b")]
    }));
    assert!(errs.contains(&Conflict::Incompatible {
        item: ItemId::modrinth("c"),
        with: ItemId::modrinth("a")
    }));
    assert_eq!(errs.len(), 3);
}
