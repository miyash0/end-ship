//! カスタム MOD（mod-source-and-launch 5.3）: アップロードした jar を保存し、ロックファイルの項目を作る
use es_api::admin::{JarMetaView, UploadResponse};
use es_core::*;

use crate::App;
use crate::db::{self, EntryRow, custom::CustomFileRow, now_ms};
use crate::error::{Error, Result};

pub const MAX_UPLOAD: usize = 256 * 1024 * 1024;

/// パスの要素を落とし、`mods/` の直下に置ける名前にする
pub fn sanitize_name(name: &str) -> Option<String> {
    let base = name.rsplit(['/', '\\']).next()?.trim().to_string();
    if base.is_empty() || base == "." || base == ".." || base.starts_with('.') {
        return None;
    }
    validate_item_path(ItemKind::Mod, &format!("mods/{base}")).ok()?;
    Some(base)
}

pub fn meta_view(m: &es_jar::JarMeta) -> JarMetaView {
    JarMetaView {
        loader: m.loader,
        mod_id: m.mod_id.clone(),
        version: m.version.clone(),
        depends: m.depends.clone(),
        env: m.env,
    }
}

impl<S: ModSource + 'static> App<S> {
    /// jar を保存する（同じ中身なら同じ sha512 の 1 つにまとまる）
    pub async fn upload(&self, name: &str, bytes: Vec<u8>) -> Result<UploadResponse> {
        let file_name = sanitize_name(name)
            .filter(|n| n.to_ascii_lowercase().ends_with(".jar"))
            .ok_or_else(|| {
                Error::bad_request(
                    "invalid_file",
                    format!("{name:?} is not a valid .jar file name"),
                )
            })?;
        self.store(file_name, bytes).await
    }

    /// 配布するファイル（config など）を保存する
    pub async fn upload_file(&self, name: &str, bytes: Vec<u8>) -> Result<UploadResponse> {
        let file_name = sanitize_name(name).ok_or_else(|| {
            Error::bad_request("invalid_file", format!("{name:?} is not a valid file name"))
        })?;
        self.store(file_name, bytes).await
    }

    async fn store(&self, file_name: String, bytes: Vec<u8>) -> Result<UploadResponse> {
        if bytes.len() > MAX_UPLOAD {
            return Err(Error::new(
                413,
                "too_large",
                "upload is larger than 256 MiB",
            ));
        }
        let meta = es_jar::parse_jar(&bytes).ok();
        let hashes = Hashes::of(&bytes);
        let dest = self.data.stored_file(&hashes.sha512);
        if !dest.exists() {
            std::fs::create_dir_all(dest.parent().expect("has parent"))?;
            let tmp = dest.with_extension("tmp");
            std::fs::write(&tmp, &bytes)?;
            std::fs::rename(&tmp, &dest)?;
        }
        let row = CustomFileRow {
            sha512: hashes.sha512.clone(),
            sha1: hashes.sha1.clone(),
            size: bytes.len() as u64,
            original_name: file_name.clone(),
            jar_meta_json: meta
                .as_ref()
                .map(|m| serde_json::to_string(&meta_view(m)).expect("json")),
            stored_path: dest.to_string_lossy().into_owned(),
            created_at: now_ms(),
        };
        self.db.call(move |c| db::custom::insert(c, &row)).await?;
        Ok(UploadResponse {
            sha512: hashes.sha512,
            size: bytes.len() as u64,
            file_name,
            meta: meta.as_ref().map(meta_view),
        })
    }

    /// どこからも参照されない古いカスタムファイルを消す（アップロード直後のものは 1 時間残す）
    pub(crate) async fn gc_custom_files(&self) -> Result<()> {
        let paths = self
            .db
            .call(|c| db::custom::gc(c, now_ms() - 3_600_000))
            .await?;
        for p in paths {
            let _ = std::fs::remove_file(p);
        }
        Ok(())
    }
}

/// カスタムの entry と実体から、ロックファイルの項目を作る
pub fn custom_item(e: &EntryRow, f: &CustomFileRow) -> Item {
    if e.kind == "file" {
        return file_item(e, f);
    }
    let meta: Option<JarMetaView> = f
        .jar_meta_json
        .as_deref()
        .and_then(|j| serde_json::from_str(j).ok());
    let env = e
        .env_override
        .or(meta.as_ref().map(|m| m.env))
        .unwrap_or(Env::BOTH);
    Item {
        item_id: ItemId::custom(&e.id),
        kind: ItemKind::Mod,
        path: format!("mods/{}", f.original_name),
        download: Download::GatewayFile(f.sha512.clone()),
        hashes: Hashes {
            sha1: f.sha1.clone(),
            sha512: f.sha512.clone(),
        },
        size: f.size,
        requirement: e.requirement,
        reason: InstallReason::Explicit,
        title: meta
            .as_ref()
            .map(|m| m.mod_id.clone())
            .unwrap_or_else(|| f.original_name.clone()),
        tags: e.tags.clone(),
        comment: e.comment.clone(),
        mod_info: Some(ModInfo {
            mod_id: meta.as_ref().map(|m| m.mod_id.clone()),
            version: ModVersion {
                modrinth_version_id: None,
                version_number: meta.as_ref().map(|m| m.version.clone()).unwrap_or_default(),
            },
            env,
            depends_on: vec![],
            incompatible_with: vec![],
        }),
        file: None,
    }
}

fn file_item(e: &EntryRow, f: &CustomFileRow) -> Item {
    let path = e
        .folder_path
        .clone()
        .unwrap_or_else(|| format!("config/{}", f.original_name));
    Item {
        item_id: ItemId::custom(&e.id),
        kind: ItemKind::File,
        title: path.clone(),
        path,
        download: Download::GatewayFile(f.sha512.clone()),
        hashes: Hashes {
            sha1: f.sha1.clone(),
            sha512: f.sha512.clone(),
        },
        size: f.size,
        requirement: e.requirement,
        reason: InstallReason::Explicit,
        tags: e.tags.clone(),
        comment: e.comment.clone(),
        mod_info: None,
        file: Some(FileInfo {
            policy: if e.policy.as_deref() == Some("always") {
                SyncPolicy::Always
            } else {
                SyncPolicy::Once
            },
        }),
    }
}
