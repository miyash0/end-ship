use serde::{Deserialize, Serialize};

use crate::{Download, EnvSupport, Item, Target};

pub const FORMAT_VERSION: u32 = 1;

/// Gateway 内部のロックファイル（data-model 5 章）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Lockfile {
    pub format_version: u32,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub revision: u64,
    pub target: Target,
    pub items: Vec<Item>,
}

/// 公開 API が End Ship に返すマニフェスト（data-model 6 章）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Manifest {
    pub format_version: u32,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub revision: u64,
    pub gateway_id: String,
    pub target: Target,
    pub items: Vec<Item>,
}

/// `<base>/api/v1/gateways/<id>/files/<sha512>`
pub fn gateway_file_url(public_base_url: &str, gateway_id: &str, sha512: &str) -> String {
    format!(
        "{}/api/v1/gateways/{gateway_id}/files/{sha512}",
        public_base_url.trim_end_matches('/')
    )
}

impl Lockfile {
    pub fn to_manifest(&self, gateway_id: &str, public_base_url: &str) -> Manifest {
        let items = self
            .items
            .iter()
            .filter(|i| i.env().client != EnvSupport::Unsupported)
            .cloned()
            .map(|mut i| {
                if let Download::GatewayFile(sha) = &i.download {
                    i.download = Download::Url(gateway_file_url(public_base_url, gateway_id, sha));
                }
                i
            })
            .collect();
        Manifest {
            format_version: FORMAT_VERSION,
            revision: self.revision,
            gateway_id: gateway_id.to_string(),
            target: self.target.clone(),
            items,
        }
    }
}
