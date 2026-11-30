// テスト用の項目の組み立て
#![allow(dead_code)]
use es_core::*;

pub fn mod_item(id: &str, path: &str, mod_id: Option<&str>, client: EnvSupport) -> Item {
    Item {
        item_id: ItemId::modrinth(id),
        kind: ItemKind::Mod,
        path: path.into(),
        download: Download::Url(format!("https://cdn/{id}.jar")),
        hashes: Hashes {
            sha1: "s1".into(),
            sha512: format!("h{id}"),
        },
        size: 1,
        requirement: Requirement::Required,
        reason: InstallReason::Explicit,
        title: id.into(),
        tags: vec![],
        comment: None,
        mod_info: Some(ModInfo {
            mod_id: mod_id.map(Into::into),
            version: ModVersion {
                modrinth_version_id: Some("v".into()),
                version_number: "1".into(),
            },
            env: Env {
                client,
                server: EnvSupport::Required,
            },
            depends_on: vec![],
            incompatible_with: vec![],
        }),
        file: None,
    }
}
