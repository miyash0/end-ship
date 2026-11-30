use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// `GET /api/v1/info`（認証不要）の応答
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct InfoResponse {
    /// Gateway のバージョン
    pub gateway_version: String,
    /// 公開 API のバージョン
    pub api_version: u32,
    /// 対応する End Ship の最低バージョン
    pub min_client_version: String,
}
