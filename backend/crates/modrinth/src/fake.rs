//! テスト用の Modrinth の偽サーバ。127.0.0.1 のランダムなポートで待ち受ける。
use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use es_core::{EnvSupport, Hashes, Project, Version, VersionFile, VersionType};
use serde_json::Value;

#[derive(Default)]
struct Data {
    projects: HashMap<String, Value>,
    slugs: HashMap<String, String>,
    versions: Vec<Version>,
    jars: HashMap<String, Vec<u8>>, // "<version_id>/<filename>"
    base: String,
    /// `POST /v2/version_files` を受けた回数
    version_files_calls: u32,
}

/// 偽サーバの中身。`start` で待ち受けを始める。
#[derive(Default)]
pub struct FakeModrinth {
    data: Data,
}

pub struct FakeHandle {
    base: String,
    data: Arc<RwLock<Data>>,
    _task: tokio::task::JoinHandle<()>,
}

impl FakeHandle {
    pub fn base_url(&self) -> String {
        self.base.clone()
    }
    /// ハッシュで版を引かれた回数（キャッシュのテスト用）
    pub fn version_files_calls(&self) -> u32 {
        self.data.read().unwrap().version_files_calls
    }
    /// 配る jar の中身だけを差し替える（ハッシュは変えない。改ざんのテスト用）。
    pub fn replace_jar(&self, version_id: &str, jar: Vec<u8>) {
        let mut d = self.data.write().unwrap();
        let key = d
            .jars
            .keys()
            .find(|k| k.starts_with(&format!("{version_id}/")))
            .cloned();
        if let Some(k) = key {
            d.jars.insert(k, jar);
        }
    }
    /// 起動後にバージョンを足す（更新の確認のテスト用）。
    pub fn add_version(&self, v: Version, jar: Vec<u8>) {
        let mut d = self.data.write().unwrap();
        let base = d.base.clone();
        insert_version(&mut d, &base, v, jar);
    }
}

impl Drop for FakeHandle {
    fn drop(&mut self) {
        self._task.abort();
    }
}

/// テストで使う Project を作る。
pub fn project(id: &str, slug: &str, client: EnvSupport, server: EnvSupport) -> Project {
    Project {
        id: id.into(),
        slug: slug.into(),
        title: slug.into(),
        client_side: client,
        server_side: server,
    }
}

/// テストで使う Version を作る（release、ファイル 1 つ、依存なし）。ファイルは `add_version` が作り直す。
pub fn version(
    id: &str,
    project_id: &str,
    number: &str,
    loaders: &[&str],
    games: &[&str],
) -> Version {
    Version {
        id: id.into(),
        project_id: project_id.into(),
        version_number: number.into(),
        version_type: VersionType::Release,
        date_published: "2026-01-01T00:00:00Z".into(),
        loaders: loaders.iter().map(|s| s.to_string()).collect(),
        game_versions: games.iter().map(|s| s.to_string()).collect(),
        files: vec![],
        dependencies: vec![],
    }
}

fn insert_version(d: &mut Data, base: &str, mut v: Version, jar: Vec<u8>) {
    let filename = v
        .files
        .first()
        .map(|f| f.filename.clone())
        .unwrap_or_else(|| format!("{}-{}.jar", v.project_id, v.version_number));
    v.files = vec![VersionFile {
        url: format!("{base}/cdn/{}/{filename}", v.id),
        filename: filename.clone(),
        primary: true,
        size: jar.len() as u64,
        hashes: Hashes::of(&jar),
    }];
    d.jars.insert(format!("{}/{filename}", v.id), jar);
    d.versions.retain(|o| o.id != v.id);
    d.versions.push(v);
}

impl FakeModrinth {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn add_project(&mut self, p: Project) {
        self.data.slugs.insert(p.slug.clone(), p.id.clone());
        self.data
            .projects
            .insert(p.id.clone(), serde_json::to_value(&p).unwrap());
    }
    /// 解析の頑健さを確かめるため、任意の JSON を Project として返す。
    pub fn add_raw_project(&mut self, id: &str, json: Value) {
        if let Some(slug) = json.get("slug").and_then(Value::as_str) {
            self.data.slugs.insert(slug.into(), id.into());
        }
        self.data.projects.insert(id.into(), json);
    }
    /// jar の中身からファイルの url・ハッシュ・サイズを作る。url は起動後に決まるので `start` で書き換える。
    pub fn add_version(&mut self, v: Version, jar: Vec<u8>) {
        insert_version(&mut self.data, "", v, jar);
    }

    pub async fn start(self) -> FakeHandle {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let mut data = self.data;
        data.base = base.clone();
        for v in &mut data.versions {
            for f in &mut v.files {
                f.url = format!("{base}{}", f.url);
            }
        }
        let data = Arc::new(RwLock::new(data));
        let app = axum::Router::new()
            .route("/v2/project/{id}", get(get_project))
            .route("/v2/project/{id}/version", get(get_versions))
            .route("/v2/version/{id}", get(get_version))
            .route("/v2/version_files", post(post_version_files))
            .route("/cdn/{vid}/{file}", get(get_cdn))
            .with_state(data.clone());
        let task = tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });
        FakeHandle {
            base,
            data,
            _task: task,
        }
    }
}

type St = State<Arc<RwLock<Data>>>;

fn not_found() -> Response {
    (
        StatusCode::NOT_FOUND,
        Json(serde_json::json!({"error":"not_found"})),
    )
        .into_response()
}

fn resolve_id(d: &Data, id: &str) -> Option<String> {
    if d.projects.contains_key(id) {
        Some(id.to_string())
    } else {
        d.slugs.get(id).cloned()
    }
}

async fn get_project(State(s): St, Path(id): Path<String>) -> Response {
    let d = s.read().unwrap();
    match resolve_id(&d, &id).and_then(|id| d.projects.get(&id).cloned()) {
        Some(p) => Json(p).into_response(),
        None => not_found(),
    }
}

async fn get_versions(
    State(s): St,
    Path(id): Path<String>,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let d = s.read().unwrap();
    let Some(id) = resolve_id(&d, &id) else {
        return not_found();
    };
    let list =
        |k: &str| -> Option<Vec<String>> { q.get(k).and_then(|v| serde_json::from_str(v).ok()) };
    let loaders = list("loaders");
    let games = list("game_versions");
    let vs: Vec<&Version> = d
        .versions
        .iter()
        .filter(|v| v.project_id == id)
        .filter(|v| {
            loaders
                .as_ref()
                .is_none_or(|l| v.loaders.iter().any(|x| l.contains(x)))
        })
        .filter(|v| {
            games
                .as_ref()
                .is_none_or(|g| v.game_versions.iter().any(|x| g.contains(x)))
        })
        .collect();
    Json(serde_json::to_value(vs).unwrap()).into_response()
}

async fn get_version(State(s): St, Path(id): Path<String>) -> Response {
    let d = s.read().unwrap();
    match d.versions.iter().find(|v| v.id == id) {
        Some(v) => Json(serde_json::to_value(v).unwrap()).into_response(),
        None => not_found(),
    }
}

async fn post_version_files(State(s): St, Json(body): Json<Value>) -> Response {
    s.write().unwrap().version_files_calls += 1;
    let d = s.read().unwrap();
    let hashes: Vec<String> = body
        .get("hashes")
        .and_then(|h| serde_json::from_value(h.clone()).ok())
        .unwrap_or_default();
    let mut out = serde_json::Map::new();
    for h in hashes {
        if let Some(v) = d
            .versions
            .iter()
            .find(|v| v.files.iter().any(|f| f.hashes.sha512 == h))
        {
            out.insert(h, serde_json::to_value(v).unwrap());
        }
    }
    Json(Value::Object(out)).into_response()
}

async fn get_cdn(State(s): St, Path((vid, file)): Path<(String, String)>) -> Response {
    let d = s.read().unwrap();
    match d.jars.get(&format!("{vid}/{file}")) {
        Some(b) => b.clone().into_response(),
        None => not_found(),
    }
}
