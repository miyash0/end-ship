mod common;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use common::*;
use es_api::admin::{ChangeOp, ChangeRequest, UpdateGatewayRequest};
use es_core::{ConnectionCode, Requirement};
use http_body_util::BodyExt;
use tower::ServiceExt;

async fn get(
    app: &axum::Router,
    path: &str,
    token: Option<&str>,
) -> (StatusCode, serde_json::Value) {
    let mut b = Request::get(path);
    if let Some(t) = token {
        b = b.header("authorization", format!("Bearer {t}"));
    }
    let r = app
        .clone()
        .oneshot(b.body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = r.status();
    let bytes = r.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null),
    )
}

fn token_of(code: &str) -> String {
    ConnectionCode::parse(code).unwrap().token
}

#[tokio::test]
async fn info_needs_no_auth() {
    let env = setup().await;
    let r = es_server::http::public_router(env.app.clone());
    let (s, body) = get(&r, "/api/v1/info", None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(body["api_version"], 1);
    assert_eq!(body["gateway_version"], env!("CARGO_PKG_VERSION"));
}

#[tokio::test]
async fn auth_failures_look_the_same() {
    let env = setup().await;
    let a = token_of(&register(&env, "a").await);
    std::fs::create_dir_all(env.server_dir.join("../other")).unwrap();
    let r = es_server::http::public_router(env.app.clone());
    let cases = [
        ("/api/v1/gateways/a", None),
        ("/api/v1/gateways/a", Some("es_wrong")),
        ("/api/v1/gateways/missing", Some(a.as_str())),
        ("/api/v1/gateways/missing/manifest", Some(a.as_str())),
    ];
    let mut bodies = Vec::new();
    for (path, tok) in cases {
        let (s, body) = get(&r, path, tok).await;
        assert_eq!(s, StatusCode::UNAUTHORIZED, "{path}");
        bodies.push(body);
    }
    assert!(bodies.windows(2).all(|w| w[0] == w[1]));
    assert_eq!(bodies[0]["code"], "unauthorized");
}

#[tokio::test]
async fn token_is_bound_to_its_gateway() {
    let env = setup().await;
    let a = token_of(&register(&env, "a").await);
    let other = env.server_dir.parent().unwrap().join("server-b");
    std::fs::create_dir_all(&other).unwrap();
    env.app
        .register(es_api::admin::RegisterRequest {
            gateway_id: "b".into(),
            dir: other.to_string_lossy().into(),
            display_name: "B".into(),
            target: Some(target()),
            server_address: None,
        })
        .await
        .unwrap();
    let r = es_server::http::public_router(env.app.clone());
    assert_eq!(
        get(&r, "/api/v1/gateways/b/manifest", Some(&a)).await.0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        get(&r, "/api/v1/gateways/a/manifest", Some(&a)).await.0,
        StatusCode::OK
    );
}

#[tokio::test]
async fn profile_manifest_and_disabled() {
    let env = setup().await;
    let a = token_of(&register(&env, "a").await);
    env.app
        .change(
            "a",
            ChangeRequest {
                ops: vec![ChangeOp::AddModrinth {
                    project: "delta".into(),
                    requirement: Requirement::Required,
                    tags: vec![],
                    comment: None,
                }],
                dry_run: false,
                publish: true,
            },
        )
        .await
        .unwrap();
    let r = es_server::http::public_router(env.app.clone());
    let (s, p) = get(&r, "/api/v1/gateways/a", Some(&a)).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(p["display_name"], "Server a");
    assert_eq!(p["server_address"], "mc.example.com");
    assert_eq!(p["revision"], 2);
    assert_eq!(p["target"]["loader"], "fabric");
    let (_, m) = get(&r, "/api/v1/gateways/a/manifest", Some(&a)).await;
    assert_eq!(m["revision"], 2);
    assert_eq!(m["items"].as_array().unwrap().len(), 1);

    env.app
        .update(
            "a",
            UpdateGatewayRequest {
                enabled: Some(false),
                disabled_message: Some("maintenance".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    let (s, body) = get(&r, "/api/v1/gateways/a/manifest", Some(&a)).await;
    assert_eq!(s, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(body["code"], "gateway_disabled");
    assert_eq!(body["message"], "maintenance");
    assert_eq!(
        get(&r, "/api/v1/gateways/a/manifest", Some("es_x")).await.0,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn files_outside_the_published_revision_are_not_served() {
    let env = setup().await;
    let a = token_of(&register(&env, "a").await);
    let r = es_server::http::public_router(env.app.clone());
    let sha = "0".repeat(128);
    let (s, body) = get(&r, &format!("/api/v1/gateways/a/files/{sha}"), Some(&a)).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    assert_eq!(body["code"], "file_not_found");
}

#[tokio::test]
async fn rotating_the_token_revokes_the_old_one() {
    let env = setup().await;
    let old = token_of(&register(&env, "a").await);
    let new = token_of(&env.app.rotate_token("a").await.unwrap().connection_code);
    let r = es_server::http::public_router(env.app.clone());
    assert_eq!(
        get(&r, "/api/v1/gateways/a", Some(&old)).await.0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        get(&r, "/api/v1/gateways/a", Some(&new)).await.0,
        StatusCode::OK
    );
    assert!(
        env.app
            .token_info("a")
            .await
            .unwrap()
            .last_used_at
            .is_some()
    );
}

#[tokio::test]
async fn profile_serves_the_recommended_java_arguments() {
    let env = setup().await;
    let a = token_of(&register(&env, "a").await);
    let r = es_server::http::public_router(env.app.clone());
    let (_, p) = get(&r, "/api/v1/gateways/a", Some(&a)).await;
    assert!(p.get("jvm_args").is_none());
    let rev = p["revision"].clone();

    env.app
        .set_jvm_args("a", "# gc\n-Xmx4G\n-XX:+UseG1GC\n")
        .await
        .unwrap();
    let (_, p) = get(&r, "/api/v1/gateways/a", Some(&a)).await;
    assert_eq!(p["jvm_args"], "-Xmx4G -XX:+UseG1GC");
    assert_eq!(p["revision"], rev);

    env.app.set_jvm_args("a", "-Xmx6G").await.unwrap();
    let (_, p) = get(&r, "/api/v1/gateways/a", Some(&a)).await;
    assert_eq!(p["jvm_args"], "-Xmx6G");
    assert_eq!(p["revision"], rev);
}
