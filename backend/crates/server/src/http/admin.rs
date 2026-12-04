//! 管理 API。127.0.0.1 宛ての Host と管理用トークンを要求する。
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

/// 管理画面のファイル（パス → 中身と Content-Type）。バイナリが埋め込んだものを渡す
pub type UiAssets = Arc<dyn Fn(&str) -> Option<(Vec<u8>, &'static str)> + Send + Sync>;

pub fn admin_router<S: ModSource + 'static>(app: Arc<App<S>>) -> axum::Router {
    admin_router_with_ui(app, None)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Auth {
    Bearer,
    Cookie,
}

pub fn admin_router_with_ui<S: ModSource + 'static>(
    app: Arc<App<S>>,
    ui: Option<UiAssets>,
) -> axum::Router {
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
        .route(
            "/gateways/{id}/jvm-args",
            get(jvm_args::<S>).put(set_jvm_args::<S>),
        )
        .route("/gateways/{id}/changes", post(change::<S>))
        .route("/gateways/{id}/pending", get(pending::<S>))
        .route("/gateways/{id}/publish", post(publish::<S>))
        .route("/gateways/{id}/discard", post(discard::<S>))
        .route("/gateways/{id}/revisions", get(revisions::<S>))
        .route("/gateways/{id}/outdated", get(outdated::<S>))
        .route("/gateways/{id}/untracked", get(untracked::<S>))
        .route("/gateways/{id}/untracked/ignore", post(ignore::<S>))
        .route("/gateways/{id}/untracked/restore", post(restore::<S>))
        .route("/update", get(update_info::<S>))
        .route("/detect", post(detect))
        .route("/config", get(config::<S>).patch(set_config::<S>))
        .route(
            "/uploads",
            post(upload::<S>).layer(axum::extract::DefaultBodyLimit::max(
                crate::custom::MAX_UPLOAD,
            )),
        )
        .route("/gui-token", post(gui_token::<S>))
        .route("/session", post(session::<S>));
    let ui = ui.unwrap_or_else(|| Arc::new(|_: &str| None));
    axum::Router::new()
        .nest("/admin/api/v1", api)
        .fallback(move |uri: axum::http::Uri| {
            let ui = ui.clone();
            async move { serve_ui(&ui, uri.path()) }
        })
        .layer(middleware::from_fn_with_state(app.clone(), guard::<S>))
        .with_state(app)
}

fn serve_ui(ui: &UiAssets, path: &str) -> Response {
    use axum::response::IntoResponse;
    let rel = path.trim_start_matches('/');
    let rel = if rel.is_empty() { "index.html" } else { rel };
    // SPA なので、知らないパスは index.html を返す（API の 404 は除く）
    let found = ui(rel).or_else(|| {
        if rel.starts_with("admin/api/") || rel.starts_with("assets/") {
            None
        } else {
            ui("index.html")
        }
    });
    match found {
        Some((body, ct)) => ([(axum::http::header::CONTENT_TYPE, ct)], body).into_response(),
        None if rel == "index.html" => (
            [(axum::http::header::CONTENT_TYPE, "text/html; charset=utf-8")],
            "<!doctype html><meta charset=utf-8><p>The admin UI is not built into this binary.</p>",
        )
            .into_response(),
        None => Error::not_found("not_found", "not found").into_response(),
    }
}

fn cookie_session(headers: &HeaderMap) -> Option<String> {
    headers
        .get_all("cookie")
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .find_map(|kv| {
            let (k, v) = kv.trim().split_once('=')?;
            (k == crate::session::COOKIE).then(|| v.to_string())
        })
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
    mut req: Request,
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
    let path = req.uri().path().to_string();
    // 管理画面のファイルと、セッションの交換は認証なし
    if !path.starts_with("/admin/api/") || path == "/admin/api/v1/session" {
        return Ok(next.run(req).await);
    }
    let auth = if bearer(&headers)
        .is_some_and(|t| bool::from(t.as_bytes().ct_eq(app.admin_token().as_bytes())))
    {
        Auth::Bearer
    } else if cookie_session(&headers).is_some_and(|s| app.sessions.valid(&s)) {
        // cookie で認証するときは、GET 以外にカスタムヘッダを求める（CSRF 対策）
        let safe = matches!(
            *req.method(),
            axum::http::Method::GET | axum::http::Method::HEAD
        );
        if !safe && headers.get("x-end-ship").and_then(|v| v.to_str().ok()) != Some("1") {
            return Err(Error::new(403, "csrf", "missing X-End-Ship header"));
        }
        Auth::Cookie
    } else {
        return Err(Error::new(
            401,
            "unauthorized",
            "missing or invalid admin token",
        ));
    };
    req.extensions_mut().insert(auth);
    Ok(next.run(req).await)
}

#[derive(Deserialize)]
struct SessionRequest {
    token: String,
}

async fn session<S: ModSource + 'static>(
    State(app): St<S>,
    Json(r): Json<SessionRequest>,
) -> Result<Response> {
    use axum::response::IntoResponse;
    let s = app
        .sessions
        .exchange(&r.token)
        .ok_or_else(|| Error::new(401, "unauthorized", "invalid or expired login link"))?;
    let cookie = format!(
        "{}={s}; HttpOnly; SameSite=Strict; Path=/",
        crate::session::COOKIE
    );
    Ok((
        axum::http::StatusCode::NO_CONTENT,
        [(axum::http::header::SET_COOKIE, cookie)],
    )
        .into_response())
}

async fn gui_token<S: ModSource + 'static>(
    State(app): St<S>,
    axum::Extension(auth): axum::Extension<Auth>,
) -> Result<Json<GuiTokenResponse>> {
    // 画面のセッションから新しいログインのリンクは作らせない
    if auth != Auth::Bearer {
        return Err(Error::new(401, "unauthorized", "admin token required"));
    }
    Ok(Json(GuiTokenResponse {
        token: app.issue_gui_token(),
    }))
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
async fn jvm_args<S: ModSource + 'static>(
    State(app): St<S>,
    Path(id): Path<String>,
) -> Result<Json<JvmArgsResponse>> {
    Ok(Json(app.jvm_args(&id).await?))
}
async fn set_jvm_args<S: ModSource + 'static>(
    State(app): St<S>,
    Path(id): Path<String>,
    Json(req): Json<SetJvmArgsRequest>,
) -> Result<Json<JvmArgsResponse>> {
    Ok(Json(app.set_jvm_args(&id, &req.raw).await?))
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
async fn pending<S: ModSource + 'static>(
    State(app): St<S>,
    Path(id): Path<String>,
) -> Result<Json<Preview>> {
    Ok(Json(app.pending(&id).await?))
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

#[derive(Deserialize)]
struct UploadQuery {
    name: String,
    /// "file" なら配布するファイル（拡張子の制限なし）、省略時は jar
    #[serde(default)]
    kind: Option<String>,
}

async fn upload<S: ModSource + 'static>(
    State(app): St<S>,
    Query(q): Query<UploadQuery>,
    body: axum::body::Bytes,
) -> Result<Json<UploadResponse>> {
    let r = if q.kind.as_deref() == Some("file") {
        app.upload_file(&q.name, body.to_vec()).await?
    } else {
        app.upload(&q.name, body.to_vec()).await?
    };
    Ok(Json(r))
}

async fn untracked<S: ModSource + 'static>(
    State(app): St<S>,
    Path(id): Path<String>,
) -> Result<Json<UntrackedResponse>> {
    Ok(Json(app.untracked(&id).await?))
}

async fn ignore<S: ModSource + 'static>(
    State(app): St<S>,
    Path(id): Path<String>,
    Json(r): Json<IgnoreRequest>,
) -> Result<Json<serde_json::Value>> {
    app.ignore(&id, &r.sha512).await?;
    Ok(Json(serde_json::json!({})))
}

async fn outdated<S: ModSource + 'static>(
    State(app): St<S>,
    Path(id): Path<String>,
) -> Result<Json<Vec<OutdatedItem>>> {
    Ok(Json(app.outdated(&id).await?))
}

#[derive(Deserialize)]
struct RestoreRequest {
    file: String,
}

async fn restore<S: ModSource + 'static>(
    State(app): St<S>,
    Path(id): Path<String>,
    Json(r): Json<RestoreRequest>,
) -> Result<Json<serde_json::Value>> {
    app.restore(&id, &r.file).await?;
    Ok(Json(serde_json::json!({})))
}

async fn update_info<S: ModSource + 'static>(State(app): St<S>) -> Json<Option<UpdateInfo>> {
    Json(app.update.read().unwrap().clone())
}
