//! 公開 API
use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use es_api::InfoResponse;
use es_api::public::GatewayProfile;
use es_core::{Download, Manifest, ModSource};

use super::bearer;
use crate::App;
use crate::db::{self, ServerRow, now_ms};
use crate::error::{Error, Result};
use crate::token;

pub const API_VERSION: u32 = 1;
/// 公開 API v1 は 0.1.0-beta.1 から変わっていないため、そのころの End Ship も受け付ける
pub const MIN_CLIENT_VERSION: &str = "0.1.0-beta.1";

type St<S> = State<Arc<App<S>>>;

pub fn public_router<S: ModSource + 'static>(app: Arc<App<S>>) -> axum::Router {
    axum::Router::new()
        .route("/api/v1/info", get(info))
        .route("/api/v1/gateways/{id}", get(profile::<S>))
        .route("/api/v1/gateways/{id}/manifest", get(manifest::<S>))
        .route("/api/v1/gateways/{id}/files/{sha512}", get(file::<S>))
        .with_state(app)
}

fn unauthorized() -> Error {
    Error::new(401, "unauthorized", "missing or invalid token")
}

/// token を確かめる。Gateway ID が無い場合も同じ 401 を返す。無効なら token が正しい相手にだけ 503。
async fn authorize<S: ModSource + 'static>(
    app: &App<S>,
    id: &str,
    headers: &HeaderMap,
) -> Result<ServerRow> {
    let tok = bearer(headers).ok_or_else(unauthorized)?.to_string();
    let id2 = id.to_string();
    let (server, tokens) = app
        .db
        .call(move |c| Ok((db::servers::get(c, &id2)?, db::tokens::active_for(c, &id2)?)))
        .await?;
    let hashes: Vec<String> = tokens.iter().map(|t| t.hash.clone()).collect();
    let (Some(server), Some(i)) = (server, token::verify(&tok, &hashes)) else {
        return Err(unauthorized());
    };
    // 最終使用日時は 1 分に 1 回まで書く
    let tid = tokens[i].id;
    let now = now_ms();
    let write = {
        let mut t = app.touched.lock().unwrap();
        let last = t.get(&tid).copied().unwrap_or(0);
        if now - last >= 60_000 {
            t.insert(tid, now);
            true
        } else {
            false
        }
    };
    if write {
        app.db.call(move |c| db::tokens::touch(c, tid, now)).await?;
    }
    if !server.enabled {
        return Err(Error::new(
            503,
            "gateway_disabled",
            server.disabled_message.clone().unwrap_or_default(),
        ));
    }
    Ok(server)
}

async fn info() -> Json<InfoResponse> {
    Json(InfoResponse {
        gateway_version: env!("CARGO_PKG_VERSION").to_string(),
        api_version: API_VERSION,
        min_client_version: MIN_CLIENT_VERSION.to_string(),
    })
}

async fn profile<S: ModSource + 'static>(
    State(app): St<S>,
    Path(id): Path<String>,
    h: HeaderMap,
) -> Result<Json<GatewayProfile>> {
    let s = authorize(&app, &id, &h).await?;
    let rev = app.published(&id).await?;
    let jvm_args = crate::jvm_args::read(&s.dir).await.effective;
    Ok(Json(GatewayProfile {
        gateway_id: s.gateway_id,
        display_name: s.display_name,
        target: rev.lock.target,
        server_address: s.server_address,
        revision: rev.revision,
        jvm_args,
    }))
}

async fn manifest<S: ModSource + 'static>(
    State(app): St<S>,
    Path(id): Path<String>,
    h: HeaderMap,
) -> Result<Json<Manifest>> {
    authorize(&app, &id, &h).await?;
    Ok(Json(app.manifest(&id).await?))
}

async fn file<S: ModSource + 'static>(
    State(app): St<S>,
    Path((id, sha512)): Path<(String, String)>,
    h: HeaderMap,
) -> Result<Response> {
    authorize(&app, &id, &h).await?;
    let rev = app.published(&id).await?;
    let not_found = || {
        Error::not_found(
            "file_not_found",
            "file is not part of the published revision",
        )
    };
    let item = rev
        .lock
        .items
        .iter()
        .find(|i| matches!(&i.download, Download::GatewayFile(s) if s == &sha512))
        // サーバ専用のファイルはクライアントに渡さない
        .filter(|i| i.env().client != es_core::EnvSupport::Unsupported)
        .ok_or_else(not_found)?;
    let path = app.data.stored_file(&sha512);
    let bytes = tokio::fs::read(&path).await.map_err(|_| not_found())?;
    let name = item.file_name().replace('"', "");
    Ok((
        [
            (header::CONTENT_TYPE, "application/octet-stream".to_string()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{name}\""),
            ),
        ],
        bytes,
    )
        .into_response())
}
