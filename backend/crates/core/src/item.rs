use serde::{Deserialize, Serialize};

use crate::{Env, Hashes, InstallReason, ItemId, Requirement, SyncPolicy};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum ItemKind {
    Mod,
    File,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum Download {
    Url(String),
    /// Gateway が配るファイル。値は sha512。
    GatewayFile(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ModVersion {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modrinth_version_id: Option<String>,
    pub version_number: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ModInfo {
    pub mod_id: Option<String>,
    pub version: ModVersion,
    pub env: Env,
    #[serde(default)]
    pub depends_on: Vec<ItemId>,
    #[serde(default)]
    pub incompatible_with: Vec<ItemId>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct FileInfo {
    pub policy: SyncPolicy,
}

/// ロックファイルとマニフェストの項目（data-model 4 章）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Item {
    pub item_id: ItemId,
    pub kind: ItemKind,
    pub path: String,
    pub download: Download,
    pub hashes: Hashes,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub size: u64,
    pub requirement: Requirement,
    pub reason: InstallReason,
    pub title: String,
    #[serde(default)]
    pub tags: Vec<String>,
    pub comment: Option<String>,
    #[serde(rename = "mod", default, skip_serializing_if = "Option::is_none")]
    pub mod_info: Option<ModInfo>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<FileInfo>,
}

impl Item {
    pub fn env(&self) -> Env {
        self.mod_info.as_ref().map(|m| m.env).unwrap_or(Env::BOTH)
    }
    pub fn file_name(&self) -> &str {
        self.path.rsplit('/').next().unwrap_or(&self.path)
    }
}
