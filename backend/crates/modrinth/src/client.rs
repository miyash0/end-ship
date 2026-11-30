use std::collections::HashMap;
use std::time::Duration;

use es_core::{ModSource, Project, SourceError, Version};
use serde::de::DeserializeOwned;

use crate::wire::{WProject, WVersion};

pub const DEFAULT_BASE_URL: &str = "https://api.modrinth.com";
pub const USER_AGENT: &str = concat!("end-ship/", env!("CARGO_PKG_VERSION"));

#[derive(Clone)]
pub struct ModrinthClient {
    http: reqwest::Client,
    base: String,
}

impl Default for ModrinthClient {
    fn default() -> Self {
        Self::new(DEFAULT_BASE_URL)
    }
}

impl ModrinthClient {
    pub fn new(base_url: &str) -> Self {
        let http = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .timeout(Duration::from_secs(60))
            .build()
            .expect("reqwest client");
        ModrinthClient {
            http,
            base: base_url.trim_end_matches('/').to_string(),
        }
    }

    async fn send<T: DeserializeOwned>(
        &self,
        req: reqwest::RequestBuilder,
        what: &str,
    ) -> Result<T, SourceError> {
        let http = |e: reqwest::Error| SourceError::Http(e.to_string());
        let mut attempt = 0;
        loop {
            let r = req
                .try_clone()
                .expect("cloneable request")
                .send()
                .await
                .map_err(http)?;
            match r.status() {
                s if s.is_success() => {
                    let body = r.bytes().await.map_err(http)?;
                    return serde_json::from_slice(&body)
                        .map_err(|e| SourceError::Decode(format!("{what}: {e}")));
                }
                reqwest::StatusCode::NOT_FOUND => {
                    return Err(SourceError::NotFound(what.to_string()));
                }
                reqwest::StatusCode::TOO_MANY_REQUESTS if attempt < 2 => {
                    let wait = r
                        .headers()
                        .get("x-ratelimit-reset")
                        .and_then(|v| v.to_str().ok())
                        .and_then(|v| v.parse::<u64>().ok())
                        .unwrap_or(5)
                        .min(60);
                    attempt += 1;
                    tokio::time::sleep(Duration::from_secs(wait)).await;
                }
                s => return Err(SourceError::Http(format!("{what}: HTTP {s}"))),
            }
        }
    }
}

/// URL のパスに入れる ID・slug は英数字と `_` `-` `.` だけを許す。
fn check_id(id: &str) -> Result<&str, SourceError> {
    if !id.is_empty()
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-' || b == b'.')
        && id != "."
        && id != ".."
    {
        Ok(id)
    } else {
        Err(SourceError::NotFound(id.to_string()))
    }
}

impl ModSource for ModrinthClient {
    async fn project(&self, id_or_slug: &str) -> Result<Project, SourceError> {
        let id_or_slug = check_id(id_or_slug)?;
        let req = self
            .http
            .get(format!("{}/v2/project/{id_or_slug}", self.base));
        Ok(self
            .send::<WProject>(req, &format!("project {id_or_slug}"))
            .await?
            .into())
    }

    async fn versions(
        &self,
        project_id: &str,
        loaders: &[&str],
        mc_version: &str,
    ) -> Result<Vec<Version>, SourceError> {
        let project_id = check_id(project_id)?;
        let req = self
            .http
            .get(format!("{}/v2/project/{project_id}/version", self.base))
            .query(&[
                ("loaders", serde_json::to_string(loaders).unwrap()),
                (
                    "game_versions",
                    serde_json::to_string(&[mc_version]).unwrap(),
                ),
            ]);
        let v: Vec<WVersion> = self.send(req, &format!("versions of {project_id}")).await?;
        Ok(v.into_iter().map(Into::into).collect())
    }

    async fn version(&self, version_id: &str) -> Result<Version, SourceError> {
        let version_id = check_id(version_id)?;
        let req = self
            .http
            .get(format!("{}/v2/version/{version_id}", self.base));
        Ok(self
            .send::<WVersion>(req, &format!("version {version_id}"))
            .await?
            .into())
    }

    async fn versions_by_sha512(
        &self,
        hashes: &[String],
    ) -> Result<HashMap<String, Version>, SourceError> {
        if hashes.is_empty() {
            return Ok(HashMap::new());
        }
        let req = self
            .http
            .post(format!("{}/v2/version_files", self.base))
            .json(&serde_json::json!({ "hashes": hashes, "algorithm": "sha512" }));
        let m: HashMap<String, WVersion> = self.send(req, "version_files").await?;
        Ok(m.into_iter()
            .map(|(k, v)| (k.to_lowercase(), v.into()))
            .collect())
    }
}
