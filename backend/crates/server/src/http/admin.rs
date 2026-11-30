//! 管理 API（gateway-admin-ui 4.2、4.3）。127.0.0.1 宛ての Host と管理用トークンを要求する。
use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, Query, Request, State};
use axum::http::HeaderMap;
use axum::middleware::{self, Next};
use axum::response::Response;
use axum::routing::{get, post};
use es_api::admin::*;
use es_core::ModSource;
use serde::Deserialize;
use subtle::ConstantTimeEq;

use super::bearer;
use crate::App;
use crate::error::{Error, Result};

type St<S> = State<Arc<App<S>>>;

pub fn admin_router<S: ModSource + 'static>(app: Arc<App<S>>) -> axum::Router {
    let api = axum::Router::new()
        .route("/gateways", get(list::<S>).post(register::<S>))
        .route(
            "/gateways/{id}",
            get(detail::<S>).patch(update::<S>).delete(unregister::<S>),
        )
        .route(
            "/gateways/{id}/token",
            get(token_info::<S>).post(rotate::<S>),
        )
        .route("/gateways/{id}/changes", post(change::<S>))
        .route("/gateways/{id}/publish", post(publish::<S>))
        .route("/gateways/{id}/discard", post(discard::<S>))
        .route("/gateways/{id}/revisions", get(revisions::<S>))
        .route("/detect", post(detect))
        .route("/config", get(config::<S>).patch(set_config::<S>));
    axum::Router::new()
        .nest("/admin/api/v1", api)
        .layer(middleware::from_fn_with_state(app.clone(), guard::<S>))
        .with_state(app)
}

/// DNS rebinding 対策として、Host がループバックの名前であることを確かめる。
pub fn loopback_host(host: &str) -> bool {
    let name = if let Some(rest) = host.strip_prefix('[') {
        match rest.split_once(']') {
            Some((h, tail))
                if tail.is_empty()
                    || tail
                        .strip_prefix(':')
                        .is_some_and(|p| p.bytes().all(|b| b.is_ascii_digit())) =>
            {
                return h == "::1";
            }
            _ => return false,
        }
    } else {
        match host.rsplit_once(':') {
            Some((h, p)) if p.bytes().all(|b| b.is_ascii_digit()) => h,
            Some(_) => return false,
            None => host,
        }
    };
    name == "127.0.0.1" || name.eq_ignore_ascii_case("localhost")
}

async fn guard<S: ModSource + 'static>(
    State(app): St<S>,
    headers: HeaderMap,
    req: Request,
    next: Next,
) -> Result<Response> {
    let host = headers
        .get("host")
        .and_then(|h| h.to_str().ok())
        .unwrap_or("");
    if !loopback_host(host) {
        return Err(Error::new(
            403,
            "forbidden_host",
            "admin API only accepts loopback Host headers",
        ));
    }
    let ok = bearer(&headers)
        .is_some_and(|t| bool::from(t.as_bytes().ct_eq(app.admin_token().as_bytes())));
    if !ok {
        return Err(Error::new(
            401,
            "unauthorized",
            "missing or invalid admin token",
        ));
    }
    Ok(next.run(req).await)
}

async fn list<S: ModSource + 'static>(State(app): St<S>) -> Result<Json<Vec<GatewaySummary>>> {
    Ok(Json(app.list().await?))
}
async fn register<S: ModSource + 'static>(
    State(app): St<S>,
    Json(r): Json<RegisterRequest>,
) -> Result<Json<RegisterResponse>> {
    Ok(Json(app.register(r).await?))
}
async fn detail<S: ModSource + 'static>(
    State(app): St<S>,
    Path(id): Path<String>,
) -> Result<Json<GatewayDetail>> {
    Ok(Json(app.detail(&id).await?))
}
async fn update<S: ModSource + 'static>(
    State(app): St<S>,
    Path(id): Path<String>,
    Json(r): Json<UpdateGatewayRequest>,
) -> Result<Json<GatewaySummary>> {
    Ok(Json(app.update(&id, r).await?))
}

#[derive(Deserialize)]
struct DeleteQuery {
    #[serde(default)]
    purge_files: bool,
}

async fn unregister<S: ModSource + 'static>(
    State(app): St<S>,
    Path(id): Path<String>,
    Query(q): Query<DeleteQuery>,
) -> Result<Json<serde_json::Value>> {
    app.unregister(&id, q.purge_files).await?;
    Ok(Json(serde_json::json!({})))
}
async fn token_info<S: ModSource + 'static>(
    State(app): St<S>,
    Path(id): Path<String>,
) -> Result<Json<TokenInfo>> {
    Ok(Json(app.token_info(&id).await?))
}
async fn rotate<S: ModSource + 'static>(
    State(app): St<S>,
    Path(id): Path<String>,
) -> Result<Json<TokenResponse>> {
    Ok(Json(app.rotate_token(&id).await?))
}
async fn change<S: ModSource + 'static>(
    State(app): St<S>,
    Path(id): Path<String>,
    Json(r): Json<ChangeRequest>,
) -> Result<Json<ChangeResponse>> {
    Ok(Json(app.change(&id, r).await?))
}
async fn publish<S: ModSource + 'static>(
    State(app): St<S>,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>> {
    Ok(Json(
        serde_json::json!({ "revision": app.publish(&id).await? }),
    ))
}
async fn discard<S: ModSource + 'static>(
    State(app): St<S>,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>> {
    Ok(Json(
        serde_json::json!({ "revision": app.discard(&id).await? }),
    ))
}
async fn revisions<S: ModSource + 'static>(
    State(app): St<S>,
    Path(id): Path<String>,
) -> Result<Json<Vec<RevisionInfo>>> {
    Ok(Json(app.revisions(&id).await?))
}
async fn detect(Json(r): Json<DetectRequest>) -> Result<Json<DetectResponse>> {
    let dir = std::path::PathBuf::from(&r.dir);
    if !dir.is_dir() {
        return Err(Error::bad_request(
            "invalid_dir",
            format!("{} is not a directory", r.dir),
        ));
    }
    Ok(Json(
        tokio::task::spawn_blocking(move || crate::detect::detect(&dir))
            .await
            .map_err(|e| Error::internal(e.to_string()))?,
    ))
}
async fn config<S: ModSource + 'static>(State(app): St<S>) -> Json<ConfigResponse> {
    Json(app.config_response())
}
async fn set_config<S: ModSource + 'static>(
    State(app): St<S>,
    Json(r): Json<ConfigSetRequest>,
) -> Result<Json<ConfigResponse>> {
    Ok(Json(app.set_config(&r.key, &r.value).await?))
}
