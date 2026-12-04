//! 管理 API のクライアント
use es_server::config::Config;
use es_server::paths::DataDir;
use rust_i18n::t;
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::Exit;

pub struct AdminClient {
    http: reqwest::Client,
    base: String,
    addr: String,
    token: String,
}

impl AdminClient {
    pub fn new(data: &DataDir) -> Result<AdminClient, Exit> {
        let config = Config::load(data)?;
        let mut addr = config.admin_listen;
        if addr.ip().is_unspecified() {
            addr.set_ip(std::net::Ipv4Addr::LOCALHOST.into());
        }
        let token = es_server::admin_token::read(data).unwrap_or_default();
        Ok(AdminClient {
            http: reqwest::Client::new(),
            base: format!("http://{addr}/admin/api/v1"),
            addr: addr.to_string(),
            token,
        })
    }

    pub fn addr(&self) -> String {
        format!(
            "127.0.0.1:{}",
            self.addr.rsplit(':').next().unwrap_or_default()
        )
    }

    /// Gateway が起動していないときのメッセージ
    pub fn not_running(&self) -> String {
        t!("server.not_running", addr = self.addr).into()
    }

    async fn send<T: DeserializeOwned>(&self, req: reqwest::RequestBuilder) -> Result<T, Exit> {
        // 管理 API は Host がループバックの名前でないと拒否するので、常に 127.0.0.1 を名乗る
        let host = format!(
            "127.0.0.1:{}",
            self.addr.rsplit(':').next().unwrap_or_default()
        );
        let r = req
            .bearer_auth(&self.token)
            .header("host", host)
            .send()
            .await
            .map_err(|e| {
                if e.is_connect() {
                    Exit::Fail(self.not_running())
                } else {
                    Exit::Fail(e.to_string())
                }
            })?;
        let status = r.status();
        let body = r.bytes().await?;
        if status.is_success() {
            return Ok(serde_json::from_slice(&body)?);
        }
        let msg = serde_json::from_slice::<es_api::public::ApiError>(&body)
            .map(|e| format!("{} ({})", e.message, e.code))
            .unwrap_or_else(|_| format!("HTTP {status}"));
        Err(Exit::Fail(msg))
    }

    pub async fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T, Exit> {
        self.send(self.http.get(format!("{}{path}", self.base)))
            .await
    }
    pub async fn post<T: DeserializeOwned, B: Serialize>(
        &self,
        path: &str,
        body: &B,
    ) -> Result<T, Exit> {
        self.send(self.http.post(format!("{}{path}", self.base)).json(body))
            .await
    }
    pub async fn patch<T: DeserializeOwned, B: Serialize>(
        &self,
        path: &str,
        body: &B,
    ) -> Result<T, Exit> {
        self.send(self.http.patch(format!("{}{path}", self.base)).json(body))
            .await
    }
    pub async fn put<T: DeserializeOwned, B: Serialize>(
        &self,
        path: &str,
        body: &B,
    ) -> Result<T, Exit> {
        self.send(self.http.put(format!("{}{path}", self.base)).json(body))
            .await
    }
    pub async fn upload<T: DeserializeOwned>(&self, path: &str, body: Vec<u8>) -> Result<T, Exit> {
        self.send(
            self.http
                .post(format!("{}{path}", self.base))
                .header("content-type", "application/java-archive")
                .body(body),
        )
        .await
    }
    pub async fn delete<T: DeserializeOwned>(&self, path: &str) -> Result<T, Exit> {
        self.send(self.http.delete(format!("{}{path}", self.base)))
            .await
    }
}
