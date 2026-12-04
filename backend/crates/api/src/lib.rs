//! es-api: 公開 API / 管理 API の型。TypeScript の型は `cargo xtask gen-types` で生成する

pub mod admin;
mod info;
pub mod public;

pub use info::InfoResponse;

use std::path::Path;
use ts_rs::TS;

pub fn export_types(dir: &Path) -> Result<(), ts_rs::ExportError> {
    InfoResponse::export_all_to(dir)?;
    public::GatewayProfile::export_all_to(dir)?;
    public::ApiError::export_all_to(dir)?;
    es_core::Manifest::export_all_to(dir)?;
    es_core::Conflict::export_all_to(dir)?;
    es_core::Locale::export_all_to(dir)?;
    use admin::*;
    GatewaySummary::export_all_to(dir)?;
    RegisterRequest::export_all_to(dir)?;
    RegisterResponse::export_all_to(dir)?;
    UpdateGatewayRequest::export_all_to(dir)?;
    DetectRequest::export_all_to(dir)?;
    DetectResponse::export_all_to(dir)?;
    TokenInfo::export_all_to(dir)?;
    TokenResponse::export_all_to(dir)?;
    ChangeOp::export_all_to(dir)?;
    ChangeRequest::export_all_to(dir)?;
    ChangeResponse::export_all_to(dir)?;
    GatewayDetail::export_all_to(dir)?;
    ConfigResponse::export_all_to(dir)?;
    RevisionResponse::export_all_to(dir)?;
    GuiTokenResponse::export_all_to(dir)?;
    UploadResponse::export_all_to(dir)?;
    UntrackedResponse::export_all_to(dir)?;
    IgnoreRequest::export_all_to(dir)?;
    JvmArgsResponse::export_all_to(dir)?;
    SetJvmArgsRequest::export_all_to(dir)?;
    es_core::jvm_args::Edit::export_all_to(dir)?;
    OutdatedItem::export_all_to(dir)?;
    UpdateInfo::export_all_to(dir)?;
    ConfigSetRequest::export_all_to(dir)?;
    Ok(())
}
