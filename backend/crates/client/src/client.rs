use es_api::public::GatewayProfile;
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
    /// ユーザ MOD の照合に最後に失敗した時刻。少しの間は問い合わせ直さない
    pub(crate) lookup_failed_at: std::sync::Mutex<Option<std::time::Instant>>,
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

/// `update_profile` で変える値。`None` は変えない
#[derive(Debug, Clone, Default)]
pub struct ProfileUpdate {
    pub base_url: Option<String>,
    /// 空白だけなら利用者が付けた名前を消す（Gateway の名前に戻る）
    pub name: Option<String>,
    /// 空白だけなら変えない
    pub token: Option<String>,
}

pub struct UpdateResult {
    pub profile: ProfileRow,
    /// localhost 以外への平文 http
    pub plain_http_warning: bool,
}

/// `http(s)://host[...]` か確かめ、末尾の `/` を除く
fn normalize_base_url(url: &str) -> Result<String> {
    let url = url.trim().trim_end_matches('/');
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .ok_or_else(|| Error::InvalidUrl("must start with http:// or https://".into()))?;
    if rest.contains(['?', '#']) {
        return Err(Error::InvalidUrl(
            "query strings and fragments are not allowed".into(),
        ));
    }
    let host = rest.split('/').next().unwrap_or("");
    if host.is_empty() || host.starts_with(':') {
        return Err(Error::InvalidUrl("missing host".into()));
    }
    // IPv6 アドレスは角括弧で囲む（`http://[::1]:8080`）。囲まないとポートと区別できない
    if !host.starts_with('[') && host.matches(':').count() > 1 {
        return Err(Error::InvalidUrl(
            "put IPv6 addresses in brackets, like [::1]".into(),
        ));
    }
    Ok(url.to_string())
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
            lookup_failed_at: std::sync::Mutex::new(None),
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
        let base =
            normalize_base_url(&code.base_url).map_err(|e| Error::InvalidCode(e.to_string()))?;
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
            jvm_args_recommended: profile.jvm_args.filter(|a| !a.is_empty()),
            jvm_args_override: None,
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

    /// 接続先と token で Gateway に届き、認証が通り、同じ Gateway であることを確かめる。
    /// 配布が止められている（503）ときも、認証は済んでいるので確かめられたものとして `None` を返す
    pub async fn verify_endpoint(
        &self,
        base_url: &str,
        gateway_id: &str,
        token: &str,
    ) -> Result<Option<GatewayProfile>> {
        let gw = GatewayClient::new(base_url, gateway_id, token);
        let info = gw.info().await?;
        if version::cmp(&info.min_client_version, version::CURRENT).is_gt() {
            return Err(GatewayError::TooOld {
                min: info.min_client_version,
            }
            .into());
        }
        let profile = match gw.profile().await {
            Ok(p) => p,
            Err(GatewayError::Disabled(_)) => return Ok(None),
            Err(e) => return Err(e.into()),
        };
        if profile.gateway_id != gateway_id {
            return Err(Error::GatewayIdMismatch {
                expected: gateway_id.into(),
                got: profile.gateway_id,
            });
        }
        Ok(Some(profile))
    }

    /// 接続先・表示名・token を変える。`verify` で接続先か token を変えるときは、保存の前に
    /// `verify_endpoint` で確かめ、失敗したら何も変えない
    pub async fn update_profile(
        &self,
        key: &str,
        u: ProfileUpdate,
        verify: bool,
    ) -> Result<UpdateResult> {
        let k = key.to_string();
        let mut p = self
            .db
            .call(move |c| db::profiles::get(c, &k))
            .await?
            .ok_or_else(|| Error::ProfileNotFound(key.into()))?;
        let mut url_changed = false;
        if let Some(url) = &u.base_url {
            let url = normalize_base_url(url)?;
            url_changed = url != p.base_url;
            p.base_url = url;
        }
        if url_changed {
            let (base, id, me) = (p.base_url.clone(), p.gateway_id.clone(), p.key.clone());
            let all = self.profiles().await?;
            if all
                .iter()
                .any(|o| o.key != me && o.base_url == base && o.gateway_id == id)
            {
                return Err(Error::AlreadyAdded);
            }
        }
        let token = u
            .token
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty());
        // 接続先も token も変わらない（名前だけを変える）ときは、Gateway に接続できなくてもよい
        if verify && (url_changed || token.is_some()) {
            let t = match &token {
                Some(t) => t.clone(),
                None => self.tokens.get(&p.key)?.ok_or(Error::NoToken)?,
            };
            if let Some(remote) = self.verify_endpoint(&p.base_url, &p.gateway_id, &t).await? {
                p.server_name = remote.display_name;
            }
        }
        if let Some(n) = &u.name {
            let n = n.trim();
            p.custom_name = (!n.is_empty()).then(|| n.to_string());
        }
        if let Some(t) = &token {
            self.tokens.set(&p.key, t)?;
        }
        self.save_profile(&p).await?;
        Ok(UpdateResult {
            plain_http_warning: url_changed && is_plain_remote(&p.base_url),
            profile: p,
        })
    }

    pub(crate) async fn save_profile(&self, p: &ProfileRow) -> Result<()> {
        let r = p.clone();
        self.db.call(move |c| db::profiles::update(c, &r)).await?;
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
