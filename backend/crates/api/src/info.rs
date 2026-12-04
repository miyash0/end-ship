use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// `GET /api/v1/info`（認証不要）の応答
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct InfoResponse {
    pub gateway_version: String,
    pub api_version: u32,
    pub min_client_version: String,
}
