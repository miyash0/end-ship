use es_core::*;

const MOD_JSON: &str = r#"{
  "item_id": "modrinth:AANobbMI",
  "kind": "mod",
  "path": "mods/sodium-fabric-0.6.0.jar",
  "download": { "url": "https://cdn.modrinth.com/x.jar" },
  "hashes": { "sha1": "aa", "sha512": "bb" },
  "size": 1048576,
  "requirement": "required",
  "reason": "explicit",
  "title": "Sodium",
  "tags": ["performance"],
  "comment": "描画の軽量化",
  "mod": {
    "mod_id": "sodium",
    "version": { "modrinth_version_id": "u1OEbNKx", "version_number": "0.6.0" },
    "env": { "client": "required", "server": "unsupported" },
    "depends_on": ["modrinth:P7dR8mSH"],
    "incompatible_with": []
  }
}"#;

const FILE_JSON: &str = r#"{
  "item_id": "custom:e_01J",
  "kind": "file",
  "path": "config/xaerominimap.txt",
  "download": { "gateway_file": "cc" },
  "hashes": { "sha1": "aa", "sha512": "cc" },
  "size": 2048,
  "requirement": "optional",
  "reason": "explicit",
  "title": "ミニマップの初期設定",
  "tags": [],
  "comment": null,
  "file": { "policy": "once" }
}"#;

fn roundtrip(src: &str) -> Item {
    let item: Item = serde_json::from_str(src).unwrap();
    let back = serde_json::to_value(&item).unwrap();
    let orig: serde_json::Value = serde_json::from_str(src).unwrap();
    assert_eq!(back, orig);
    item
}

#[test]
fn mod_item_roundtrips() {
    let item = roundtrip(MOD_JSON);
    assert_eq!(item.kind, ItemKind::Mod);
    assert_eq!(item.item_id, ItemId::modrinth("AANobbMI"));
    let m = item.mod_info.unwrap();
    assert_eq!(m.env.server, EnvSupport::Unsupported);
    assert_eq!(m.depends_on, vec![ItemId::modrinth("P7dR8mSH")]);
}

#[test]
fn file_item_roundtrips() {
    let item = roundtrip(FILE_JSON);
    assert_eq!(item.download, Download::GatewayFile("cc".into()));
    assert_eq!(item.file.unwrap().policy, SyncPolicy::Once);
    assert_eq!(item.item_id, ItemId::custom("e_01J"));
}

#[test]
fn loader_serializes_lowercase() {
    assert_eq!(
        serde_json::to_string(&Loader::NeoForge).unwrap(),
        "\"neoforge\""
    );
    assert_eq!(Loader::NeoForge.as_str(), "neoforge");
}

#[test]
fn hashes_of_abc() {
    let h = Hashes::of(b"abc");
    assert_eq!(h.sha1, "a9993e364706816aba3e25717850c26c9cd0d89d");
    assert!(h.sha512.starts_with("ddaf35a193617aba"));
}
