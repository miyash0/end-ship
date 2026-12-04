//! 管理 API（`/admin/api/v1/...`）の型
use es_core::{Env, InstallReason, Item, ItemId, Loader, Requirement, SyncPolicy, Target};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct GatewaySummary {
    pub gateway_id: String,
    pub display_name: String,
    pub dir: String,
    pub target: Target,
    pub server_address: Option<String>,
    pub enabled: bool,
    pub disabled_message: Option<String>,
    #[ts(type = "number | null")]
    pub published_revision: Option<u64>,
    /// 書き込み済みで未公開のリビジョン
    #[ts(type = "number | null")]
    pub written_revision: Option<u64>,
    pub mod_count: u32,
    /// 配布ファイルの数
    pub file_count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RegisterRequest {
    pub gateway_id: String,
    pub dir: String,
    pub display_name: String,
    #[serde(default)]
    pub target: Option<Target>,
    #[serde(default)]
    pub server_address: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RegisterResponse {
    pub gateway: GatewaySummary,
    /// 1 度だけ表示する接続コード
    pub connection_code: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct UpdateGatewayRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub display_name: Option<String>,
    /// `null` で消す
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "double_option"
    )]
    #[ts(optional, type = "string | null")]
    pub server_address: Option<Option<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub enabled: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub disabled_message: Option<String>,
}

mod double_option {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    pub fn serialize<S: Serializer>(v: &Option<Option<String>>, s: S) -> Result<S::Ok, S::Error> {
        v.as_ref().expect("skipped when None").serialize(s)
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(
        d: D,
    ) -> Result<Option<Option<String>>, D::Error> {
        Ok(Some(Option::<String>::deserialize(d)?))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DetectRequest {
    pub dir: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DetectResponse {
    /// MC と Loader の両方が分かったときだけ入る
    pub target: Option<Target>,
    pub mc_version: Option<String>,
    pub loader: Option<Loader>,
    pub loader_version: Option<String>,
    /// 複数の候補が見つかったときの補足（英語）
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TokenInfo {
    pub created_at: String,
    pub last_used_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TokenResponse {
    pub connection_code: String,
}

/// 構成を変える操作。1 回の変更で複数を指定できる
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum ChangeOp {
    AddModrinth {
        /// Modrinth の URL / slug / project ID
        project: String,
        #[serde(default = "required")]
        requirement: Requirement,
        #[serde(default)]
        tags: Vec<String>,
        #[serde(default)]
        comment: Option<String>,
    },
    Remove {
        item_id: ItemId,
    },
    Set {
        item_id: ItemId,
        #[serde(default)]
        requirement: Option<Requirement>,
        #[serde(default)]
        tags: Option<Vec<String>>,
        #[serde(default)]
        comment: Option<Option<String>>,
    },
    Retarget {
        mc_version: String,
        loader_version: String,
    },
    Rollback {
        #[ts(type = "number")]
        revision: u64,
    },
    /// 互換性のある新しい版に更新する（省略時はすべて）
    Update {
        #[serde(default)]
        item_ids: Option<Vec<ItemId>>,
    },
    /// アップロード済みのファイルを配布する
    AddFile {
        sha512: String,
        /// config/ などの許可したフォルダの中のパス
        path: String,
        policy: SyncPolicy,
        #[serde(default = "required")]
        requirement: Requirement,
    },
    /// サーバの mods/ にある管理外のファイルを取り込む
    Import {
        file: String,
        r#as: ImportAs,
    },
    /// アップロード済みの jar をカスタム MOD として登録する
    AddCustom {
        sha512: String,
        #[serde(default = "required")]
        requirement: Requirement,
        #[serde(default)]
        tags: Vec<String>,
        #[serde(default)]
        comment: Option<String>,
        /// サーバ / クライアントでの動作の上書き（サーバ専用など）
        #[serde(default)]
        env: Option<Env>,
    },
}

fn required() -> Requirement {
    Requirement::Required
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ChangeRequest {
    pub ops: Vec<ChangeOp>,
    #[serde(default)]
    pub dry_run: bool,
    /// false なら書き込みだけ行い、公開は後で行う
    #[serde(default = "yes")]
    pub publish: bool,
}

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ItemBrief {
    pub item_id: ItemId,
    pub title: String,
    pub version: String,
    pub reason: InstallReason,
    pub requirement: Requirement,
    pub server: bool,
    pub client: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ItemChange {
    pub item_id: ItemId,
    pub title: String,
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Preview {
    #[ts(type = "number | null")]
    pub from_revision: Option<u64>,
    pub added: Vec<ItemBrief>,
    pub updated: Vec<ItemChange>,
    pub removed: Vec<ItemBrief>,
    /// 中身は同じで、必須 / 任意・タグ・コメントだけが変わったもの
    pub modified: Vec<ItemBrief>,
    pub target_changed: bool,
}

impl Preview {
    pub fn is_empty(&self) -> bool {
        self.added.is_empty()
            && self.updated.is_empty()
            && self.removed.is_empty()
            && self.modified.is_empty()
            && !self.target_changed
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ChangeResponse {
    pub preview: Preview,
    /// 保存したリビジョン（dry_run では null）
    #[ts(type = "number | null")]
    pub revision: Option<u64>,
    pub published: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum RevisionState {
    Written,
    Published,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RevisionInfo {
    #[ts(type = "number")]
    pub revision: u64,
    pub state: RevisionState,
    pub note: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct GatewayDetail {
    pub summary: GatewaySummary,
    /// 最新のリビジョン（未公開を含む）の項目
    pub items: Vec<Item>,
    pub revisions: Vec<RevisionInfo>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RevisionResponse {
    #[ts(type = "number")]
    pub revision: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ConfigResponse {
    pub listen: String,
    pub admin_listen: String,
    pub public_url: Option<String>,
    pub locale: es_core::Locale,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ConfigSetRequest {
    pub key: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct GuiTokenResponse {
    pub token: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct JarMetaView {
    pub loader: Loader,
    pub mod_id: String,
    pub version: String,
    pub depends: Vec<String>,
    pub env: Env,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct UploadResponse {
    pub sha512: String,
    #[ts(type = "number")]
    pub size: u64,
    pub file_name: String,
    pub meta: Option<JarMetaView>,
}

/// 管理外のファイルの取り込み方
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ImportAs {
    /// Modrinth で見つかった版に固定して取り込む
    Modrinth,
    /// カスタム MOD として登録する（クライアントにも配る）
    Custom,
    /// サーバ専用として記録する（クライアントには配らない）
    ServerOnly,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ModrinthMatch {
    pub project_id: String,
    pub title: String,
    pub version_id: String,
    pub version_number: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct UntrackedFile {
    /// mods/ の中のファイル名
    pub file: String,
    /// missing のときは記録にあるハッシュ
    pub sha512: String,
    #[ts(type = "number")]
    pub size: u64,
    pub modrinth: Option<ModrinthMatch>,
    pub meta: Option<JarMetaView>,
    /// unmanaged（記録に無い）/ modified（Gateway が置いたものと中身が違う）/ missing（Gateway が置いたものが無い）
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct UntrackedResponse {
    pub files: Vec<UntrackedFile>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct IgnoreRequest {
    pub sha512: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct OutdatedItem {
    pub item_id: ItemId,
    pub title: String,
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct UpdateInfo {
    pub version: String,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct JvmArgsResponse {
    pub raw: String,
    pub effective: Option<String>,
    pub warning: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SetJvmArgsRequest {
    pub raw: String,
}
