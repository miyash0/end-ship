//! es-api: 公開 API / 管理 API の型。TypeScript の型は `cargo xtask gen-types` で生成する

mod info;

pub use info::InfoResponse;

use std::path::Path;
use ts_rs::TS;

/// TypeScript に書き出す型をすべて `dir` に書き出す
pub fn export_types(dir: &Path) -> Result<(), ts_rs::ExportError> {
    InfoResponse::export_all_to(dir)?;
    Ok(())
}
