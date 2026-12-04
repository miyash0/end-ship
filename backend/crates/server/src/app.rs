use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, RwLock};

use es_api::admin::*;
use es_core::{ConnectionCode, FORMAT_VERSION, ItemKind, Lockfile, Manifest, ModSource};

use crate::config::Config;
use crate::db::{self, Db, RevisionRow, ServerRow, now_ms};
use crate::error::{Error, Result};
use crate::paths::DataDir;
use crate::{detect, install, token};

pub struct App<S> {
    pub db: Db,
    pub data: DataDir,
    pub config: RwLock<Config>,
    pub source: S,
    pub http: reqwest::Client,
    admin_token: String,
    pub(crate) sessions: crate::session::Sessions,
    /// 新しい版
    pub update: RwLock<Option<es_api::admin::UpdateInfo>>,
    /// 構成の変更は 1 つずつ行う
    pub(crate) change_lock: tokio::sync::Mutex<()>,
    /// token の最終使用日時を書いた時刻
    pub(crate) touched: Mutex<HashMap<i64, i64>>,
    /// `serve --listen` で変えた待ち受けアドレス
    listen_override: RwLock<Option<std::net::SocketAddr>>,
}

pub(crate) fn state_str(s: &str) -> RevisionState {
    if s == "published" {
        RevisionState::Published
    } else {
        RevisionState::Written
    }
}

impl<S: ModSource + 'static> App<S> {
    pub fn new(data: DataDir, source: S) -> Result<Arc<App<S>>> {
        data.ensure()?;
        let config = Config::load(&data).map_err(|e| Error::internal(e.to_string()))?;
        let db = Db::open(&data.db())?;
        let http = reqwest::Client::builder()
            .user_agent(concat!("end-gateway/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|e| Error::internal(e.to_string()))?;
        let admin_token = crate::admin_token::load_or_create(&data)?;
        Ok(Arc::new(App {
            sessions: Default::default(),
            update: RwLock::new(None),
            admin_token,
            db,
            data,
            config: RwLock::new(config),
            source,
            http,
            change_lock: tokio::sync::Mutex::new(()),
            touched: Mutex::new(HashMap::new()),
            listen_override: RwLock::new(None),
        }))
    }

    pub fn issue_gui_token(&self) -> String {
        self.sessions.issue(crate::session::GUI_TOKEN_TTL)
    }

    pub fn issue_gui_token_with_ttl(&self, ttl: std::time::Duration) -> String {
        self.sessions.issue(ttl)
    }

    pub fn admin_token(&self) -> &str {
        &self.admin_token
    }

    pub fn config(&self) -> Config {
        self.config.read().unwrap().clone()
    }

    /// `serve --listen` で待ち受けアドレスを変えたことを覚える。`public_url` が無ければ、
    /// 接続コードとマニフェストの URL にこのアドレスを使う
    pub fn set_listen_override(&self, addr: std::net::SocketAddr) {
        *self.listen_override.write().unwrap() = Some(addr);
    }

    /// 接続コードとマニフェストの URL に使う（`public_url` → `--listen` → 設定の `listen` の順）
    fn public_base_url(&self) -> String {
        let c = self.config();
        match (&c.public_url, *self.listen_override.read().unwrap()) {
            (None, Some(addr)) => format!("http://{addr}"),
            _ => c.public_base_url(),
        }
    }

    pub(crate) async fn server(&self, id: &str) -> Result<ServerRow> {
        let id2 = id.to_string();
        self.db
            .call(move |c| db::servers::get(c, &id2))
            .await?
            .ok_or_else(|| Error::gateway_not_found(id))
    }

    fn connection_code(&self, gateway_id: &str, token: &str) -> String {
        ConnectionCode {
            base_url: self.public_base_url(),
            gateway_id: gateway_id.into(),
            token: token.into(),
        }
        .format()
    }

    pub async fn register(&self, req: RegisterRequest) -> Result<RegisterResponse> {
        if !token::valid_gateway_id(&req.gateway_id) {
            return Err(Error::bad_request(
                "invalid_gateway_id",
                "gateway id must match ^[a-z0-9][a-z0-9-]{0,31}$",
            ));
        }
        let gid = req.gateway_id.clone();
        if self
            .db
            .call(move |c| db::servers::get(c, &gid))
            .await?
            .is_some()
        {
            return Err(Error::conflict(
                "gateway_exists",
                format!("gateway {} already exists", req.gateway_id),
            ));
        }
        let dir = Path::new(&req.dir);
        if !dir.is_absolute() || !dir.is_dir() {
            return Err(Error::bad_request(
                "invalid_dir",
                format!("{} is not an existing absolute directory", req.dir),
            ));
        }
        let dir = std::fs::canonicalize(dir)?;
        let target = match req.target {
            Some(t) => t,
            None => detect::detect(&dir).target.ok_or_else(|| {
                Error::bad_request(
                    "target_unknown",
                    "could not detect MC and loader versions; specify them",
                )
            })?,
        };
        let display_name = if req.display_name.trim().is_empty() {
            req.gateway_id.clone()
        } else {
            req.display_name
        };
        let row = ServerRow {
            gateway_id: req.gateway_id.clone(),
            display_name,
            dir: dir.to_string_lossy().into_owned(),
            target: target.clone(),
            server_address: req.server_address.filter(|s| !s.trim().is_empty()),
            enabled: true,
            disabled_message: None,
            created_at: now_ms(),
        };
        let tok = token::generate();
        let hash = token::hash(&tok);
        let lock = Lockfile {
            format_version: FORMAT_VERSION,
            revision: 0,
            target,
            items: vec![],
        };
        let r = row.clone();
        self.db
            .call(move |c| {
                let tx = c.transaction()?;
                if db::servers::get(&tx, &r.gateway_id)?.is_some() {
                    return Ok(Err(Error::conflict(
                        "gateway_exists",
                        format!("gateway {} already exists", r.gateway_id),
                    )));
                }
                if db::servers::list(&tx)?.iter().any(|s| s.dir == r.dir) {
                    return Ok(Err(Error::conflict(
                        "dir_in_use",
                        format!("{} is already registered", r.dir),
                    )));
                }
                db::servers::insert(&tx, &r)?;
                db::revisions::insert(&tx, &r.gateway_id, &lock, "published", Some("registered"))?;
                db::tokens::insert(&tx, &r.gateway_id, "shared", &hash, now_ms())?;
                tx.commit()?;
                Ok(Ok(()))
            })
            .await??;
        Ok(RegisterResponse {
            gateway: self.summary(&row.gateway_id).await?,
            connection_code: self.connection_code(&row.gateway_id, &tok),
        })
    }

    pub async fn list(&self) -> Result<Vec<GatewaySummary>> {
        let rows = self.db.call(|c| db::servers::list(c)).await?;
        let mut out = Vec::new();
        for r in rows {
            out.push(self.summary(&r.gateway_id).await?);
        }
        Ok(out)
    }

    pub async fn summary(&self, id: &str) -> Result<GatewaySummary> {
        let s = self.server(id).await?;
        let id2 = id.to_string();
        let (latest, published) = self
            .db
            .call(move |c| {
                Ok((
                    db::revisions::latest(c, &id2)?,
                    db::revisions::latest_published(c, &id2)?,
                ))
            })
            .await?;
        let written = latest
            .as_ref()
            .filter(|r| r.state == "written")
            .map(|r| r.revision);
        let count = |kind: ItemKind| {
            latest
                .as_ref()
                .map(|r| r.lock.items.iter().filter(|i| i.kind == kind).count() as u32)
                .unwrap_or(0)
        };
        let (mod_count, file_count) = (count(ItemKind::Mod), count(ItemKind::File));
        Ok(GatewaySummary {
            gateway_id: s.gateway_id,
            display_name: s.display_name,
            dir: s.dir,
            target: s.target,
            server_address: s.server_address,
            enabled: s.enabled,
            disabled_message: s.disabled_message,
            published_revision: published.map(|r| r.revision),
            written_revision: written,
            mod_count,
            file_count,
        })
    }

    pub async fn jvm_args(&self, id: &str) -> Result<JvmArgsResponse> {
        let s = self.server(id).await?;
        Ok(crate::jvm_args::read(&s.dir).await)
    }

    pub async fn set_jvm_args(&self, id: &str, raw: &str) -> Result<JvmArgsResponse> {
        let s = self.server(id).await?;
        crate::jvm_args::write(&s.dir, raw).await?;
        Ok(crate::jvm_args::read(&s.dir).await)
    }

    pub async fn detail(&self, id: &str) -> Result<GatewayDetail> {
        let summary = self.summary(id).await?;
        let id2 = id.to_string();
        let revs = self.db.call(move |c| db::revisions::list(c, &id2)).await?;
        let items = revs
            .first()
            .map(|r| r.lock.items.clone())
            .unwrap_or_default();
        let revisions = revs
            .into_iter()
            .map(|r| RevisionInfo {
                revision: r.revision,
                state: state_str(&r.state),
                note: r.note,
                created_at: db::ms_to_rfc3339(r.created_at),
            })
            .collect();
        Ok(GatewayDetail {
            summary,
            items,
            revisions,
        })
    }

    pub async fn revisions(&self, id: &str) -> Result<Vec<RevisionInfo>> {
        Ok(self.detail(id).await?.revisions)
    }

    pub(crate) async fn published(&self, id: &str) -> Result<RevisionRow> {
        let id2 = id.to_string();
        self.db
            .call(move |c| db::revisions::latest_published(c, &id2))
            .await?
            .ok_or_else(|| Error::not_found("no_published_revision", "no published revision"))
    }

    /// 公開済みの最新リビジョンのマニフェスト
    pub async fn manifest(&self, id: &str) -> Result<Manifest> {
        let rev = self.published(id).await?;
        Ok(rev.lock.to_manifest(id, &self.public_base_url()))
    }

    pub async fn update(&self, id: &str, req: UpdateGatewayRequest) -> Result<GatewaySummary> {
        let guard = self.change_lock.lock().await;
        let mut s = self.server(id).await?;
        if let Some(n) = req.display_name {
            if n.trim().is_empty() {
                return Err(Error::bad_request(
                    "invalid_name",
                    "display name must not be empty",
                ));
            }
            s.display_name = n;
        }
        if let Some(a) = req.server_address {
            s.server_address = a.filter(|x| !x.trim().is_empty());
        }
        if let Some(m) = req.disabled_message {
            s.disabled_message = Some(m).filter(|x| !x.trim().is_empty());
        }
        if let Some(e) = req.enabled {
            s.enabled = e;
        }
        self.db.call(move |c| db::servers::update(c, &s)).await?;
        drop(guard);
        self.summary(id).await
    }

    pub async fn unregister(&self, id: &str, purge_files: bool) -> Result<()> {
        let _g = self.change_lock.lock().await;
        let s = self.server(id).await?;
        let id2 = id.to_string();
        let installed = self.db.call(move |c| db::installed::list(c, &id2)).await?;
        if purge_files {
            install::purge(Path::new(&s.dir), &installed)?;
        }
        let id2 = id.to_string();
        self.db.call(move |c| db::servers::delete(c, &id2)).await?;
        Ok(())
    }

    pub async fn rotate_token(&self, id: &str) -> Result<TokenResponse> {
        let _g = self.change_lock.lock().await;
        self.server(id).await?;
        let tok = token::generate();
        let hash = token::hash(&tok);
        let id2 = id.to_string();
        self.db
            .call(move |c| {
                let tx = c.transaction()?;
                db::tokens::revoke_all(&tx, &id2, now_ms())?;
                db::tokens::insert(&tx, &id2, "shared", &hash, now_ms())?;
                tx.commit()?;
                Ok(())
            })
            .await?;
        Ok(TokenResponse {
            connection_code: self.connection_code(id, &tok),
        })
    }

    pub async fn token_info(&self, id: &str) -> Result<TokenInfo> {
        self.server(id).await?;
        let id2 = id.to_string();
        let t = self
            .db
            .call(move |c| db::tokens::active_for(c, &id2))
            .await?;
        let t = t
            .last()
            .ok_or_else(|| Error::not_found("no_token", "no active token; rotate it"))?;
        Ok(TokenInfo {
            created_at: db::ms_to_rfc3339(t.created_at),
            last_used_at: t.last_used_at.map(db::ms_to_rfc3339),
        })
    }

    pub async fn set_config(&self, key: &str, value: &str) -> Result<ConfigResponse> {
        let mut c = self.config();
        c.set(key, value)
            .map_err(|e| Error::bad_request("invalid_config", e.to_string()))?;
        c.save(&self.data)
            .map_err(|e| Error::internal(e.to_string()))?;
        *self.config.write().unwrap() = c;
        Ok(self.config_response())
    }

    pub fn config_response(&self) -> ConfigResponse {
        let c = self.config();
        ConfigResponse {
            listen: c.listen.to_string(),
            admin_listen: c.admin_listen.to_string(),
            public_url: c.public_url,
            locale: c.locale,
        }
    }
}
