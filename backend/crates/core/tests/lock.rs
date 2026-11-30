mod common;
use common::mod_item;
use es_core::*;

fn lock() -> Lockfile {
    let mut custom = mod_item("x", "mods/x.jar", None, EnvSupport::Required);
    custom.item_id = ItemId::custom("e1");
    custom.download = Download::GatewayFile("abc".into());
    Lockfile {
        format_version: FORMAT_VERSION,
        revision: 3,
        target: Target {
            mc_version: "1.21.1".into(),
            loader: Loader::Fabric,
            loader_version: "0.16.5".into(),
        },
        items: vec![
            mod_item("a", "mods/a.jar", None, EnvSupport::Required),
            mod_item("srv", "mods/s.jar", None, EnvSupport::Unsupported),
            custom,
        ],
    }
}

#[test]
fn manifest_drops_server_only_and_rewrites_gateway_files() {
    for base in ["https://h/endship/", "https://h/endship"] {
        let m = lock().to_manifest("survival", base);
        assert_eq!(m.revision, 3);
        assert_eq!(m.gateway_id, "survival");
        let ids: Vec<_> = m
            .items
            .iter()
            .map(|i| i.item_id.as_str().to_string())
            .collect();
        assert_eq!(ids, vec!["modrinth:a", "custom:e1"]);
        assert_eq!(
            m.items[1].download,
            Download::Url("https://h/endship/api/v1/gateways/survival/files/abc".into())
        );
    }
}
