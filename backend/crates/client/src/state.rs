//! インスタンスの同期状態（data-model 9.2）: `<instance>/.end-ship/state.json`
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

use es_core::{FORMAT_VERSION, ItemId, SyncPolicy};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManagedEntry {
    pub file_name: String,
    pub sha512: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserEntry {
    pub sha512: String,
    pub mod_id: Option<String>,
    pub enabled: bool,
    /// duplicate_mod_id / incompatible / server_only / missing_dependency
    pub disabled_reason: Option<String>,
    /// 警告を承知で使う
    #[serde(rename = "override")]
    pub override_: bool,
    /// 利用者が自分で無効にした（「それでも使う」より優先する）
    #[serde(default)]
    pub disabled_by_user: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileEntry {
    pub path: String,
    pub policy: SyncPolicy,
    pub placed_sha512: String,
    pub base: String,
    pub deleted_by_user: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    pub format_version: u32,
    /// 最後に同期したリビジョン（0 は未同期）
    pub revision: u64,
    pub managed: BTreeMap<ItemId, ManagedEntry>,
    /// 無効にした任意 MOD とその依存先。`managed/` に残すが `mods/` にはリンクしない
    #[serde(default)]
    pub kept: BTreeMap<ItemId, ManagedEntry>,
    pub user: BTreeMap<String, UserEntry>,
    #[serde(default)]
    pub files: BTreeMap<ItemId, FileEntry>,
    /// 前回組み立てた mods/ の中身
    pub mods_dir: Vec<String>,
    /// 自分もサーバも変えたため、どちらを使うか決めていないファイル（file-sync 4.3）
    #[serde(default)]
    pub conflicts: Vec<ConflictEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConflictEntry {
    pub item_id: ItemId,
    /// minecraft/ からの相対パス
    pub path: String,
    /// `.end-ship/incoming/<path>` に置いたサーバの新しい版
    pub incoming_sha512: String,
}

impl Default for State {
    fn default() -> Self {
        State {
            format_version: FORMAT_VERSION,
            revision: 0,
            managed: BTreeMap::new(),
            kept: BTreeMap::new(),
            user: BTreeMap::new(),
            files: BTreeMap::new(),
            mods_dir: Vec::new(),
            conflicts: Vec::new(),
        }
    }
}

/// ユーザ MOD を Modrinth で照合した結果（sha512 → 版。見つからなければ null）
pub fn lookup_cache(instance: &Path) -> PathBuf {
    meta_dir(instance).join("modrinth-lookup.json")
}

pub fn meta_dir(instance: &Path) -> PathBuf {
    instance.join(".end-ship")
}
pub fn managed_dir(instance: &Path) -> PathBuf {
    meta_dir(instance).join("managed")
}
pub fn user_dir(instance: &Path) -> PathBuf {
    meta_dir(instance).join("user")
}
pub fn base_dir(instance: &Path) -> PathBuf {
    meta_dir(instance).join("base")
}
pub fn incoming_dir(instance: &Path) -> PathBuf {
    meta_dir(instance).join("incoming")
}
pub fn overwritten_dir(instance: &Path) -> PathBuf {
    meta_dir(instance).join("overwritten")
}
pub fn game_dir(instance: &Path) -> PathBuf {
    instance.join("minecraft")
}
pub fn mods_dir(instance: &Path) -> PathBuf {
    game_dir(instance).join("mods")
}

impl State {
    /// 無ければ空の状態
    pub fn load(instance: &Path) -> io::Result<State> {
        match std::fs::read_to_string(meta_dir(instance).join("state.json")) {
            Ok(s) => {
                serde_json::from_str(&s).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(State::default()),
            Err(e) => Err(e),
        }
    }

    /// 一時ファイルに書いてから rename
    pub fn save(&self, instance: &Path) -> io::Result<()> {
        let dir = meta_dir(instance);
        std::fs::create_dir_all(&dir)?;
        let tmp = dir.join("state.json.tmp");
        {
            use std::io::Write;
            let mut f = std::fs::File::create(&tmp)?;
            f.write_all(&serde_json::to_vec_pretty(self).expect("serializable"))?;
            // 電源が落ちても空の state.json を残さない
            f.sync_all()?;
        }
        std::fs::rename(tmp, dir.join("state.json"))
    }
}
