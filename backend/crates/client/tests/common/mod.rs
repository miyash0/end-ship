//! テスト用の偽 Gateway（公開 API と CDN）
#![allow(dead_code)]
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use axum::Json;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use es_core::*;

pub const TOKEN: &str = "es_testtoken";

#[derive(Default)]
pub struct FakeState {
    pub disabled: Option<String>,
    pub min_client_version: String,
    pub manifest: Option<Manifest>,
    /// URL の最後の要素 → 中身
    pub blobs: BTreeMap<String, Vec<u8>>,
    pub cdn_auth_seen: bool,
    pub cdn_hits: u32,
    pub manifest_calls: u32,
    /// プロファイルが返す表示名（None なら「みんなのサバイバル」）
    pub display_name: Option<String>,
    /// プロファイルが返す Gateway ID（None なら「survival」）
    pub profile_gateway_id: Option<String>,
    /// プロファイルが返す MC サーバのアドレス（None なら「mc.example.com」）
    pub server_address: Option<Option<String>>,
    /// プロファイルが返す Java の引数の推奨（None なら返さない）
    pub jvm_args: Option<String>,
}

pub struct FakeGateway {
    pub base: String,
    pub state: Arc<Mutex<FakeState>>,
    _task: tokio::task::JoinHandle<()>,
}

impl Drop for FakeGateway {
    fn drop(&mut self) {
        self._task.abort();
    }
}

pub fn target() -> Target {
    Target {
        mc_version: "1.21.1".into(),
        loader: Loader::Fabric,
        loader_version: "0.16.5".into(),
    }
}

type St = State<Arc<Mutex<FakeState>>>;

fn authed(h: &HeaderMap) -> bool {
    h.get("authorization").and_then(|v| v.to_str().ok()) == Some(&format!("Bearer {TOKEN}"))
}

fn err(status: StatusCode, code: &str, message: &str) -> Response {
    (
        status,
        Json(serde_json::json!({"code": code, "message": message})),
    )
        .into_response()
}

fn guard(s: &FakeState, h: &HeaderMap) -> Option<Response> {
    if !authed(h) {
        return Some(err(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "missing or invalid token",
        ));
    }
    s.disabled
        .as_ref()
        .map(|m| err(StatusCode::SERVICE_UNAVAILABLE, "gateway_disabled", m))
}

impl FakeGateway {
    pub async fn start() -> FakeGateway {
        // ユーザ MOD の照合で本物の Modrinth に問い合わせない
        unsafe { std::env::set_var("END_SHIP_MODRINTH_URL", "http://127.0.0.1:9") };
        let state = Arc::new(Mutex::new(FakeState {
            min_client_version: "0.1.0-beta.1".into(),
            ..Default::default()
        }));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let app = axum::Router::new()
            .route(
                "/api/v1/info",
                get(|State(s): St| async move {
                    let s = s.lock().unwrap();
                    Json(serde_json::json!({"gateway_version":"0.1.0","api_version":1,"min_client_version":s.min_client_version}))
                }),
            )
            .route(
                "/api/v1/gateways/{id}",
                get(|State(s): St, Path(id): Path<String>, h: HeaderMap| async move {
                    let s = s.lock().unwrap();
                    if id != "survival" {
                        return err(StatusCode::UNAUTHORIZED, "unauthorized", "x");
                    }
                    if let Some(r) = guard(&s, &h) {
                        return r;
                    }
                    let rev = s.manifest.as_ref().map(|m| m.revision).unwrap_or(1);
                    let name = s.display_name.clone().unwrap_or_else(|| "みんなのサバイバル".into());
                    let gid = s.profile_gateway_id.clone().unwrap_or_else(|| "survival".into());
                    let addr = s.server_address.clone().unwrap_or_else(|| Some("mc.example.com".into()));
                    let mut body = serde_json::json!({"gateway_id":gid,"display_name":name,"target":target(),"server_address":addr,"revision":rev});
                    if let Some(a) = &s.jvm_args {
                        body["jvm_args"] = serde_json::json!(a);
                    }
                    Json(body).into_response()
                }),
            )
            .route(
                "/api/v1/gateways/{id}/manifest",
                get(|State(s): St, h: HeaderMap| async move {
                    let mut s = s.lock().unwrap();
                    if let Some(r) = guard(&s, &h) {
                        return r;
                    }
                    s.manifest_calls += 1;
                    Json(s.manifest.clone().unwrap()).into_response()
                }),
            )
            .route(
                "/api/v1/gateways/{id}/files/{sha}",
                get(|State(s): St, Path((_, sha)): Path<(String, String)>, h: HeaderMap| async move {
                    let s = s.lock().unwrap();
                    if let Some(r) = guard(&s, &h) {
                        return r;
                    }
                    match s.blobs.get(&sha) {
                        Some(b) => b.clone().into_response(),
                        None => err(StatusCode::NOT_FOUND, "file_not_found", "x"),
                    }
                }),
            )
            .route(
                "/cdn/{name}",
                get(|State(s): St, Path(name): Path<String>, h: HeaderMap| async move {
                    let mut s = s.lock().unwrap();
                    if h.contains_key("authorization") {
                        s.cdn_auth_seen = true;
                    }
                    s.cdn_hits += 1;
                    match s.blobs.get(&name) {
                        Some(b) => b.clone().into_response(),
                        None => StatusCode::NOT_FOUND.into_response(),
                    }
                }),
            )
            .with_state(state.clone());
        let task = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        FakeGateway {
            base,
            state,
            _task: task,
        }
    }

    pub fn code(&self) -> ConnectionCode {
        ConnectionCode {
            base_url: self.base.clone(),
            gateway_id: "survival".into(),
            token: TOKEN.into(),
        }
    }

    /// CDN に jar を置き、マニフェストの項目を作る
    pub fn mod_item(
        &self,
        project: &str,
        file: &str,
        content: &[u8],
        requirement: Requirement,
        deps: &[&str],
    ) -> Item {
        self.state
            .lock()
            .unwrap()
            .blobs
            .insert(file.to_string(), content.to_vec());
        Item {
            item_id: ItemId::modrinth(project),
            kind: ItemKind::Mod,
            path: format!("mods/{file}"),
            download: Download::Url(format!("{}/cdn/{file}", self.base)),
            hashes: Hashes::of(content),
            size: content.len() as u64,
            requirement,
            reason: InstallReason::Explicit,
            title: project.into(),
            tags: vec![],
            comment: None,
            mod_info: Some(ModInfo {
                mod_id: Some(project.to_lowercase()),
                version: ModVersion {
                    modrinth_version_id: Some(format!("{project}-v")),
                    version_number: "1.0".into(),
                },
                env: Env::BOTH,
                depends_on: deps.iter().map(|d| ItemId::modrinth(d)).collect(),
                incompatible_with: vec![],
            }),
            file: None,
        }
    }

    pub fn set_manifest(&self, revision: u64, items: Vec<Item>) {
        self.state.lock().unwrap().manifest = Some(Manifest {
            format_version: 1,
            revision,
            gateway_id: "survival".into(),
            target: target(),
            items,
        });
    }
}

pub fn fabric_jar(mod_id: &str, env: &str, depends: &[&str]) -> Vec<u8> {
    use std::io::Write;
    let deps: Vec<String> = depends.iter().map(|d| format!("\"{d}\":\"*\"")).collect();
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut z = zip::ZipWriter::new(&mut buf);
        z.start_file("fabric.mod.json", zip::write::SimpleFileOptions::default())
            .unwrap();
        write!(z, r#"{{"schemaVersion":1,"id":"{mod_id}","version":"1","environment":"{env}","depends":{{{}}}}}"#, deps.join(",")).unwrap();
        z.finish().unwrap();
    }
    buf.into_inner()
}

impl FakeGateway {
    /// CDN にファイルを置き、kind = file の項目を作る
    pub fn file_item(&self, id: &str, path: &str, content: &[u8], policy: SyncPolicy) -> Item {
        let key = Hashes::of(content).sha512;
        self.state
            .lock()
            .unwrap()
            .blobs
            .insert(key.clone(), content.to_vec());
        Item {
            item_id: ItemId::custom(id),
            kind: ItemKind::File,
            path: path.into(),
            download: Download::Url(format!("{}/cdn/{key}", self.base)),
            hashes: Hashes::of(content),
            size: content.len() as u64,
            requirement: Requirement::Required,
            reason: InstallReason::Explicit,
            title: path.into(),
            tags: vec![],
            comment: None,
            mod_info: None,
            file: Some(FileInfo { policy }),
        }
    }
}
