//! Gateway の公開 API のクライアント
use std::path::Path;
use std::time::Duration;

use es_api::InfoResponse;
use es_api::public::{ApiError, GatewayProfile};
use es_core::{Hasher, Hashes, Manifest};
use futures::StreamExt;
use serde::de::DeserializeOwned;
use tokio::io::AsyncWriteExt;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum GatewayError {
    #[error("unauthorized: the token is invalid or the gateway was removed")]
    Unauthorized,
    #[error("gateway is disabled: {0}")]
    Disabled(String),
    #[error("cannot reach the gateway: {0}")]
    Unreachable(String),
    #[error("End Ship {min} or newer is required")]
    TooOld { min: String },
    #[error("http error: {0}")]
    Http(String),
    #[error("hash mismatch: {0}")]
    Hash(String),
    #[error("io error: {0}")]
    Io(String),
}

impl From<std::io::Error> for GatewayError {
    fn from(e: std::io::Error) -> Self {
        GatewayError::Io(e.to_string())
    }
}

pub const USER_AGENT: &str = concat!("end-ship/", env!("CARGO_PKG_VERSION"));

pub fn http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .connect_timeout(Duration::from_secs(10))
        // 止まった CDN で launch が固まらないよう、受信が途切れたら諦める
        .read_timeout(Duration::from_secs(60))
        .build()
        .expect("reqwest client")
}

/// localhost 以外への平文 http か
pub fn is_plain_remote(base_url: &str) -> bool {
    let Some(rest) = base_url.strip_prefix("http://") else {
        return false;
    };
    let host = rest.split('/').next().unwrap_or("");
    let name = if let Some(v6) = host.strip_prefix('[') {
        v6.split(']').next().unwrap_or("")
    } else {
        host.split(':').next().unwrap_or("")
    };
    !(name == "localhost" || name == "::1" || name.starts_with("127."))
}

#[derive(Clone)]
pub struct GatewayClient {
    http: reqwest::Client,
    base: String,
    gateway_id: String,
    token: String,
}

fn send_err(e: reqwest::Error) -> GatewayError {
    if e.is_connect() || e.is_timeout() {
        GatewayError::Unreachable(e.to_string())
    } else {
        GatewayError::Http(e.to_string())
    }
}

impl GatewayClient {
    pub fn new(base_url: &str, gateway_id: &str, token: &str) -> GatewayClient {
        GatewayClient {
            http: http_client(),
            base: base_url.trim_end_matches('/').to_string(),
            gateway_id: gateway_id.into(),
            token: token.into(),
        }
    }

    pub fn base_url(&self) -> &str {
        &self.base
    }

    async fn get<T: DeserializeOwned>(&self, path: &str, auth: bool) -> Result<T, GatewayError> {
        let mut req = self
            .http
            .get(format!("{}{path}", self.base))
            .timeout(Duration::from_secs(30));
        if auth {
            req = req.bearer_auth(&self.token);
        }
        let r = req.send().await.map_err(send_err)?;
        let status = r.status();
        let body = r.bytes().await.map_err(send_err)?;
        if status.is_success() {
            return serde_json::from_slice(&body)
                .map_err(|e| GatewayError::Http(format!("invalid response: {e}")));
        }
        let api: Option<ApiError> = serde_json::from_slice(&body).ok();
        Err(match (status.as_u16(), api) {
            (401, _) => GatewayError::Unauthorized,
            (503, Some(e)) if e.code == "gateway_disabled" => GatewayError::Disabled(e.message),
            (_, Some(e)) => GatewayError::Http(format!("{} ({})", e.message, e.code)),
            (s, None) => GatewayError::Http(format!("HTTP {s}")),
        })
    }

    pub async fn info(&self) -> Result<InfoResponse, GatewayError> {
        self.get("/api/v1/info", false).await
    }
    pub async fn profile(&self) -> Result<GatewayProfile, GatewayError> {
        self.get(&format!("/api/v1/gateways/{}", self.gateway_id), true)
            .await
    }
    pub async fn manifest(&self) -> Result<Manifest, GatewayError> {
        self.get(
            &format!("/api/v1/gateways/{}/manifest", self.gateway_id),
            true,
        )
        .await
    }

    /// 一時ファイルに取り、ハッシュを確かめてから `dest` に置く。
    /// Gateway 自身の URL にだけ token を付ける（Modrinth の CDN には送らない）。
    pub async fn download(
        &self,
        url: &str,
        hashes: &Hashes,
        dest: &Path,
    ) -> Result<(), GatewayError> {
        self.download_with(url, hashes, dest, &|_| {}).await
    }

    /// `download` に、取れたバイト数（このファイルの中での累計）を知らせる関数を渡す
    pub async fn download_with(
        &self,
        url: &str,
        hashes: &Hashes,
        dest: &Path,
        on_bytes: &(dyn Fn(u64) + Sync),
    ) -> Result<(), GatewayError> {
        // Gateway が配るファイルの URL は、Gateway の公開 URL の設定によって待ち受けアドレスなどになるので、
        // このプロファイルの URL に付け替える
        let marker = format!("/api/v1/gateways/{}/files/", self.gateway_id);
        let url = match url.find(&marker) {
            Some(pos) => format!("{}{}", self.base, &url[pos..]),
            None => url.to_string(),
        };
        let url = url.as_str();
        let mut req = self.http.get(url);
        if url.starts_with(&format!("{}/api/", self.base)) {
            req = req.bearer_auth(&self.token);
        }
        let r = req.send().await.map_err(send_err)?;
        match r.status().as_u16() {
            200..=299 => {}
            401 => return Err(GatewayError::Unauthorized),
            s => return Err(GatewayError::Http(format!("{url}: HTTP {s}"))),
        }
        if let Some(parent) = dest.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        let tmp = dest.with_file_name(format!(
            ".{}.part",
            dest.file_name().unwrap_or_default().to_string_lossy()
        ));
        let result = async {
            let mut f = tokio::fs::File::create(&tmp).await?;
            let mut h = Hasher::default();
            let mut s = r.bytes_stream();
            let mut got_bytes = 0u64;
            while let Some(chunk) = s.next().await {
                let chunk = chunk.map_err(send_err)?;
                h.update(&chunk);
                f.write_all(&chunk).await?;
                got_bytes += chunk.len() as u64;
                on_bytes(got_bytes);
            }
            f.flush().await?;
            drop(f);
            let (got, _) = h.finish();
            if got.sha512 != hashes.sha512 {
                return Err(GatewayError::Hash(url.to_string()));
            }
            tokio::fs::rename(&tmp, dest).await?;
            Ok(())
        }
        .await;
        if result.is_err() {
            let _ = tokio::fs::remove_file(&tmp).await;
        }
        result
    }
}
