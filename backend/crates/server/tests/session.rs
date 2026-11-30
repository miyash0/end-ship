mod common;
use std::time::Duration;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use common::*;
use http_body_util::BodyExt;
use tower::ServiceExt;

async fn send(r: &axum::Router, req: Request<Body>) -> (StatusCode, Option<String>, String) {
    let resp = r.clone().oneshot(req).await.unwrap();
    let s = resp.status();
    let cookie = resp
        .headers()
        .get("set-cookie")
        .map(|v| v.to_str().unwrap().to_string());
    let b = resp.into_body().collect().await.unwrap().to_bytes();
    (s, cookie, String::from_utf8_lossy(&b).into())
}

fn req(method: &str, path: &str) -> axum::http::request::Builder {
    Request::builder()
        .method(method)
        .uri(path)
        .header("host", "127.0.0.1:25591")
}

async fn exchange(r: &axum::Router, token: &str) -> (StatusCode, Option<String>) {
    let (s, c, _) = send(
        r,
        req("POST", "/admin/api/v1/session")
            .header("content-type", "application/json")
            .body(Body::from(format!("{{\"token\":\"{token}\"}}")))
            .unwrap(),
    )
    .await;
    (s, c)
}

#[tokio::test]
async fn gui_token_is_one_time_and_gives_a_cookie() {
    let env = setup().await;
    let r = es_server::http::admin_router(env.app.clone());
    // 一時トークンの発行には管理用トークンが要る
    let (s, _, _) = send(
        &r,
        req("POST", "/admin/api/v1/gui-token")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
    let (s, _, body) = send(
        &r,
        req("POST", "/admin/api/v1/gui-token")
            .header("authorization", format!("Bearer {}", env.app.admin_token()))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    let token = serde_json::from_str::<serde_json::Value>(&body).unwrap()["token"]
        .as_str()
        .unwrap()
        .to_string();

    let (s, cookie) = exchange(&r, &token).await;
    assert_eq!(s, StatusCode::NO_CONTENT);
    let cookie = cookie.unwrap();
    assert!(
        cookie.contains("HttpOnly") && cookie.contains("SameSite=Strict"),
        "{cookie}"
    );
    assert_eq!(
        exchange(&r, &token).await.0,
        StatusCode::UNAUTHORIZED,
        "token is one-time"
    );
    let jar = cookie.split(';').next().unwrap().to_string();

    let (s, _, _) = send(
        &r,
        req("GET", "/admin/api/v1/gateways")
            .header("cookie", &jar)
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    let (s, _, _) = send(
        &r,
        req("PATCH", "/admin/api/v1/config")
            .header("cookie", &jar)
            .header("content-type", "application/json")
            .body(Body::from(r#"{"key":"public_url","value":"https://x"}"#))
            .unwrap(),
    )
    .await;
    assert_eq!(s, StatusCode::FORBIDDEN, "cookie without X-End-Ship");
    let (s, _, _) = send(
        &r,
        req("PATCH", "/admin/api/v1/config")
            .header("cookie", &jar)
            .header("x-end-ship", "1")
            .header("content-type", "application/json")
            .body(Body::from(r#"{"key":"public_url","value":"https://x"}"#))
            .unwrap(),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    let (s, _, _) = send(
        &r,
        req("GET", "/admin/api/v1/gateways")
            .header("cookie", "es_admin=forged")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn gui_token_expires() {
    let env = setup().await;
    let r = es_server::http::admin_router(env.app.clone());
    let token = env.app.issue_gui_token_with_ttl(Duration::from_millis(10));
    tokio::time::sleep(Duration::from_millis(30)).await;
    assert_eq!(exchange(&r, &token).await.0, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn session_exchange_still_checks_host() {
    let env = setup().await;
    let r = es_server::http::admin_router(env.app.clone());
    let token = env.app.issue_gui_token_with_ttl(Duration::from_secs(60));
    let (s, _, _) = send(
        &r,
        Request::builder()
            .method("POST")
            .uri("/admin/api/v1/session")
            .header("host", "evil.example")
            .header("content-type", "application/json")
            .body(Body::from(format!("{{\"token\":\"{token}\"}}")))
            .unwrap(),
    )
    .await;
    assert_eq!(s, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn ui_is_served_with_spa_fallback() {
    let env = setup().await;
    let ui: es_server::http::UiAssets = std::sync::Arc::new(|path: &str| match path {
        "index.html" => Some((b"<html>admin</html>".to_vec(), "text/html")),
        "assets/app.js" => Some((b"js".to_vec(), "text/javascript")),
        _ => None,
    });
    let r = es_server::http::admin_router_with_ui(env.app.clone(), Some(ui));
    let (s, _, body) = send(&r, req("GET", "/").body(Body::empty()).unwrap()).await;
    assert_eq!((s, body.as_str()), (StatusCode::OK, "<html>admin</html>"));
    let (s, _, body) = send(
        &r,
        req("GET", "/assets/app.js").body(Body::empty()).unwrap(),
    )
    .await;
    assert_eq!((s, body.as_str()), (StatusCode::OK, "js"));
    let (_, _, body) = send(
        &r,
        req("GET", "/servers/survival").body(Body::empty()).unwrap(),
    )
    .await;
    assert_eq!(body, "<html>admin</html>");
    let (s, _, _) = send(
        &r,
        Request::get("/")
            .header("host", "evil.example")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(s, StatusCode::FORBIDDEN);
}
