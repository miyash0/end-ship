use es_core::ConnectionCode;

use crate::db::{self, Db, ProfileRow, now_ms};
use crate::error::{Error, Result};
use crate::gateway::{GatewayClient, GatewayError, is_plain_remote};
use crate::paths::DataDir;
use crate::secrets::{self, TokenStore};
use crate::version;

pub struct Client {
    data: DataDir,
    pub(crate) db: Db,
    tokens: Box<dyn TokenStore>,
    token_fallback: bool,
    pub(crate) http: reqwest::Client,
    pub(crate) modrinth: es_modrinth::ModrinthClient,
}

/// テストや自前のミラーで Modrinth の URL を変える
pub const ENV_MODRINTH_URL: &str = "END_SHIP_MODRINTH_URL";

pub struct AddResult {
    pub profile: ProfileRow,
    /// localhost 以外への平文 http
    pub plain_http_warning: bool,
    /// token を OS の資格情報ストアではなくファイルに保存した
    pub token_fallback: bool,
}

impl Client {
    pub async fn open(data: DataDir) -> Result<Client> {
        data.ensure()?;
        let db = Db::open(&data.db())?;
        let (tokens, token_fallback) = secrets::open(&data);
        let modrinth = match std::env::var(ENV_MODRINTH_URL) {
            Ok(u) if !u.is_empty() => es_modrinth::ModrinthClient::new(&u),
            _ => es_modrinth::ModrinthClient::default(),
        };
        Ok(Client {
            data,
            db,
            tokens,
            token_fallback,
            http: crate::gateway::http_client(),
            modrinth,
        })
    }

    pub fn http(&self) -> &reqwest::Client {
        &self.http
    }

    pub fn data(&self) -> &DataDir {
        &self.data
    }

    pub async fn add_gateway(
        &self,
        code: ConnectionCode,
        display_name: Option<String>,
    ) -> Result<AddResult> {
        let id_ok = !code.gateway_id.is_empty()
            && code.gateway_id.len() <= 64
            && code
                .gateway_id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
        if !id_ok {
            return Err(Error::InvalidCode(format!(
                "gateway id {:?} is not allowed",
                code.gateway_id
            )));
        }
        if !(code.base_url.starts_with("http://") || code.base_url.starts_with("https://")) {
            return Err(Error::InvalidCode(
                "address must start with http:// or https://".into(),
            ));
        }
        let base = code.base_url.trim_end_matches('/').to_string();
        let existing = self.profiles().await?;
        if existing
            .iter()
            .any(|p| p.base_url == base && p.gateway_id == code.gateway_id)
        {
            return Err(Error::AlreadyAdded);
        }
        let gw = GatewayClient::new(&base, &code.gateway_id, &code.token);
        let info = gw.info().await?;
        if version::cmp(&info.min_client_version, version::CURRENT).is_gt() {
            return Err(GatewayError::TooOld {
                min: info.min_client_version,
            }
            .into());
        }
        let profile = gw.profile().await?;
        let key = uuid::Uuid::new_v4().to_string();
        let now = now_ms();
        let row = ProfileRow {
            instance_id: format!("es-{}-{}", code.gateway_id, &key[..8]),
            key,
            base_url: base.clone(),
            gateway_id: code.gateway_id.clone(),
            custom_name: display_name
                .map(|n| n.trim().to_string())
                .filter(|n| !n.is_empty()),
            server_name: profile.display_name,
            target: profile.target,
            server_address: profile.server_address,
            created_at: now,
            updated_at: now,
        };
        self.tokens.set(&row.key, &code.token)?;
        let r = row.clone();
        self.db.call(move |c| db::profiles::insert(c, &r)).await?;
        Ok(AddResult {
            profile: row,
            plain_http_warning: is_plain_remote(&base),
            token_fallback: self.token_fallback,
        })
    }

    pub async fn profiles(&self) -> Result<Vec<ProfileRow>> {
        Ok(self.db.call(|c| db::profiles::list(c)).await?)
    }

    /// 利用者が付けた名前 → Gateway の名前 → Gateway ID → key の順に探す。省略時は 1 つだけならそれ。
    pub async fn find(&self, query: Option<&str>) -> Result<ProfileRow> {
        let all = self.profiles().await?;
        let Some(q) = query else {
            return match all.len() {
                0 => Err(Error::NoProfiles),
                1 => Ok(all.into_iter().next().expect("one")),
                _ => Err(Error::Ambiguous("(omitted)".into())),
            };
        };
        for pick in [
            |p: &ProfileRow, q: &str| p.custom_name.as_deref() == Some(q),
            |p: &ProfileRow, q: &str| p.server_name == q,
            |p: &ProfileRow, q: &str| p.gateway_id == q,
            |p: &ProfileRow, q: &str| p.key == q || p.instance_id == q,
        ] {
            let hits: Vec<&ProfileRow> = all.iter().filter(|p| pick(p, q)).collect();
            match hits.len() {
                0 => continue,
                1 => return Ok(hits[0].clone()),
                _ => return Err(Error::Ambiguous(q.into())),
            }
        }
        Err(Error::ProfileNotFound(q.into()))
    }

    /// プロファイル、インスタンス、token を削除する。
    pub async fn remove(&self, key: &str) -> Result<()> {
        let k = key.to_string();
        let p = self
            .db
            .call(move |c| db::profiles::get(c, &k))
            .await?
            .ok_or_else(|| Error::ProfileNotFound(key.into()))?;
        self.tokens.delete(key)?;
        let inst = self.data.instance(&p.instance_id);
        if inst.exists() {
            std::fs::remove_dir_all(&inst)?;
        }
        let k = key.to_string();
        self.db.call(move |c| db::profiles::delete(c, &k)).await?;
        Ok(())
    }

    pub async fn set(
        &self,
        key: &str,
        base_url: Option<String>,
        display_name: Option<String>,
    ) -> Result<ProfileRow> {
        let k = key.to_string();
        let mut p = self
            .db
            .call(move |c| db::profiles::get(c, &k))
            .await?
            .ok_or_else(|| Error::ProfileNotFound(key.into()))?;
        if let Some(u) = base_url {
            p.base_url = u.trim_end_matches('/').to_string();
        }
        if let Some(n) = display_name.filter(|n| !n.trim().is_empty()) {
            p.custom_name = Some(n);
        }
        let r = p.clone();
        self.db.call(move |c| db::profiles::update(c, &r)).await?;
        Ok(p)
    }

    pub(crate) async fn save_profile(&self, p: &ProfileRow) -> Result<()> {
        let r = p.clone();
        self.db.call(move |c| db::profiles::update(c, &r)).await?;
        Ok(())
    }

    pub async fn replace_token(&self, key: &str, token: &str) -> Result<()> {
        self.tokens.set(key, token.trim())?;
        Ok(())
    }

    pub async fn gateway(&self, p: &ProfileRow) -> Result<GatewayClient> {
        let token = self.tokens.get(&p.key)?.ok_or(Error::NoToken)?;
        Ok(GatewayClient::new(&p.base_url, &p.gateway_id, &token))
    }

    pub async fn setting(&self, key: &str) -> Result<Option<String>> {
        let k = key.to_string();
        Ok(self.db.call(move |c| db::settings::get(c, &k)).await?)
    }

    pub async fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        let (k, v) = (key.to_string(), value.to_string());
        Ok(self.db.call(move |c| db::settings::set(c, &k, &v)).await?)
    }
}
