mod common;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use common::*;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

struct Admin {
    router: axum::Router,
    token: String,
}

impl Admin {
    fn new(env: &Env) -> Admin {
        Admin {
            router: es_server::http::admin_router(env.app.clone()),
            token: env.app.admin_token().to_string(),
        }
    }
    async fn send(
        &self,
        method: &str,
        path: &str,
        body: Option<Value>,
        host: &str,
        auth: bool,
    ) -> (StatusCode, Value) {
        let mut b = Request::builder()
            .method(method)
            .uri(path)
            .header("host", host);
        if auth {
            b = b.header("authorization", format!("Bearer {}", self.token));
        }
        let req = match body {
            Some(v) => b
                .header("content-type", "application/json")
                .body(Body::from(v.to_string()))
                .unwrap(),
            None => b.body(Body::empty()).unwrap(),
        };
        let r = self.router.clone().oneshot(req).await.unwrap();
        let s = r.status();
        let bytes = r.into_body().collect().await.unwrap().to_bytes();
        (s, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
    }
    async fn call(&self, method: &str, path: &str, body: Option<Value>) -> (StatusCode, Value) {
        self.send(method, path, body, "127.0.0.1:25591", true).await
    }
}

#[tokio::test]
async fn rejects_foreign_host_and_missing_token() {
    let env = setup().await;
    let a = Admin::new(&env);
    assert_eq!(
        a.send("GET", "/admin/api/v1/gateways", None, "evil.example", true)
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        a.send(
            "GET",
            "/admin/api/v1/gateways",
            None,
            "127.0.0.1.evil.example",
            true
        )
        .await
        .0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        a.send(
            "GET",
            "/admin/api/v1/gateways",
            None,
            "localhost:25591",
            false
        )
        .await
        .0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        a.send("GET", "/admin/api/v1/gateways", None, "localhost", true)
            .await
            .0,
        StatusCode::OK
    );
    assert_eq!(
        a.send("GET", "/admin/api/v1/gateways", None, "[::1]:25591", true)
            .await
            .0,
        StatusCode::OK
    );
}

#[tokio::test]
async fn register_list_detail_update_delete() {
    let env = setup().await;
    let a = Admin::new(&env);
    let dir = env.server_dir.to_string_lossy().to_string();
    let (s, r) = a
        .call(
            "POST",
            "/admin/api/v1/gateways",
            Some(json!({"gateway_id":"s","dir":dir,"display_name":"Survival","target":{"mc_version":"1.21.1","loader":"fabric","loader_version":"0.16.5"}})),
        )
        .await;
    assert_eq!(s, StatusCode::OK, "{r}");
    assert!(
        r["connection_code"]
            .as_str()
            .unwrap()
            .starts_with("endship://")
    );
    let (s, r) = a
        .call(
            "POST",
            "/admin/api/v1/gateways",
            Some(json!({"gateway_id":"s","dir":dir,"display_name":"x"})),
        )
        .await;
    assert_eq!(
        (s, r["code"].as_str()),
        (StatusCode::CONFLICT, Some("gateway_exists"))
    );
    let (_, list) = a.call("GET", "/admin/api/v1/gateways", None).await;
    assert_eq!(list.as_array().unwrap().len(), 1);

    let (s, c) = a
        .call(
            "POST",
            "/admin/api/v1/gateways/s/changes",
            Some(json!({"ops":[{"op":"add_modrinth","project":"delta"}],"dry_run":true})),
        )
        .await;
    assert_eq!(s, StatusCode::OK, "{c}");
    assert_eq!(c["preview"]["added"].as_array().unwrap().len(), 1);
    assert!(c["revision"].is_null());
    let (s, _) = a
        .call(
            "POST",
            "/admin/api/v1/gateways/s/changes",
            Some(json!({"ops":[{"op":"add_modrinth","project":"delta"}]})),
        )
        .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(mods(&env.server_dir), vec!["DDDD-4.0.0.jar"]);

    let (_, d) = a.call("GET", "/admin/api/v1/gateways/s", None).await;
    assert_eq!(d["summary"]["mod_count"], 1);
    assert_eq!(d["summary"]["file_count"], 0);
    assert_eq!(d["revisions"].as_array().unwrap().len(), 2);

    let (s, u) = a
        .call(
            "PATCH",
            "/admin/api/v1/gateways/s",
            Some(json!({"enabled":false,"disabled_message":"bye"})),
        )
        .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(u["enabled"], false);

    let (s, t) = a.call("POST", "/admin/api/v1/gateways/s/token", None).await;
    assert_eq!(s, StatusCode::OK);
    assert!(t["connection_code"].is_string());
    let (_, ti) = a.call("GET", "/admin/api/v1/gateways/s/token", None).await;
    assert!(ti["created_at"].is_string());

    let (s, _) = a.call("DELETE", "/admin/api/v1/gateways/s", None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(
        mods(&env.server_dir),
        vec!["DDDD-4.0.0.jar"],
        "files are kept by default"
    );
    assert_eq!(
        a.call("GET", "/admin/api/v1/gateways/s", None).await.0,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn delete_with_purge_removes_placed_files() {
    let env = setup().await;
    register(&env, "s").await;
    let a = Admin::new(&env);
    a.call(
        "POST",
        "/admin/api/v1/gateways/s/changes",
        Some(json!({"ops":[{"op":"add_modrinth","project":"delta"}]})),
    )
    .await;
    std::fs::write(env.server_dir.join("mods/hand.jar"), b"x").unwrap();
    let (s, _) = a
        .call("DELETE", "/admin/api/v1/gateways/s?purge_files=true", None)
        .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(mods(&env.server_dir), vec!["hand.jar"]);
}

#[tokio::test]
async fn detect_and_config() {
    let env = setup().await;
    let a = Admin::new(&env);
    std::fs::create_dir_all(
        env.server_dir
            .join("libraries/net/fabricmc/fabric-loader/0.16.5"),
    )
    .unwrap();
    std::fs::create_dir_all(env.server_dir.join("libraries/net/minecraft/server/1.21.1")).unwrap();
    let (s, d) = a
        .call(
            "POST",
            "/admin/api/v1/detect",
            Some(json!({"dir": env.server_dir})),
        )
        .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(d["target"]["loader_version"], "0.16.5");
    let (s, c) = a
        .call(
            "PATCH",
            "/admin/api/v1/config",
            Some(json!({"key":"public_url","value":"https://mc.example.com/es"})),
        )
        .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(c["public_url"], "https://mc.example.com/es");
    let (s, e) = a
        .call(
            "PATCH",
            "/admin/api/v1/config",
            Some(json!({"key":"nope","value":"x"})),
        )
        .await;
    assert_eq!(
        (s, e["code"].as_str()),
        (StatusCode::BAD_REQUEST, Some("invalid_config"))
    );
    let code = register(&env, "z").await;
    assert!(code.starts_with("endship://mc.example.com/es/z?"), "{code}");
}

#[tokio::test]
async fn connection_code_follows_listen_override() {
    let env = setup().await;
    env.app
        .set_listen_override("127.0.0.1:25600".parse().unwrap());
    let code = register(&env, "a").await;
    assert!(code.starts_with("endship://127.0.0.1:25600/a?"), "{code}");
    assert_eq!(env.app.config_response().listen, "127.0.0.1:25590");
}

#[tokio::test]
async fn public_url_wins_over_listen_override() {
    let env = setup().await;
    env.app
        .set_config("public_url", "https://mc.example.com/endship")
        .await
        .unwrap();
    env.app
        .set_listen_override("127.0.0.1:25600".parse().unwrap());
    let code = register(&env, "a").await;
    assert!(
        code.starts_with("endship://mc.example.com/endship/a?"),
        "{code}"
    );
    assert!(code.ends_with("&tls=1"), "{code}");
}

#[tokio::test]
async fn jvm_args_round_trip_and_validation() {
    let env = setup().await;
    register(&env, "a").await;
    let a = Admin::new(&env);
    let path = "/admin/api/v1/gateways/a/jvm-args";
    let (s, r) = a.call("GET", path, None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(r["raw"], "");
    assert_eq!(r["effective"], Value::Null);

    let (s, r) = a
        .call("PUT", path, Some(json!({"raw": "# x\n-Xmx4G\n"})))
        .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(r["effective"], "-Xmx4G");
    let (_, r) = a.call("GET", path, None).await;
    assert_eq!(r["raw"], "# x\n-Xmx4G\n");

    let long = format!("-D{}", "x".repeat(999));
    let (s, r) = a.call("PUT", path, Some(json!({"raw": long}))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    assert_eq!(r["code"], "invalid_jvm_args");

    let (s, _) = a.send("GET", path, None, "127.0.0.1:25591", false).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
    let (s, _) = a
        .call("GET", "/admin/api/v1/gateways/nope/jvm-args", None)
        .await;
    assert_eq!(s, StatusCode::NOT_FOUND);
}
