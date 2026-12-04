use es_core::Target;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// `GET /api/v1/gateways/{id}` の応答（プロファイル情報）
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct GatewayProfile {
    pub gateway_id: String,
    pub display_name: String,
    pub target: Target,
    pub server_address: Option<String>,
    #[ts(type = "number")]
    pub revision: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub jvm_args: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ApiError {
    pub code: String,
    pub message: String,
}
