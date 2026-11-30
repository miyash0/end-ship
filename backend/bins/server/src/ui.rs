//! 管理画面（frontend/apps/server/dist）をバイナリに埋め込む
use std::sync::Arc;

use es_server::http::UiAssets;

#[derive(rust_embed::RustEmbed)]
#[folder = "../../../frontend/apps/server/dist"]
#[allow_missing = true]
struct Dist;

fn content_type(path: &str) -> &'static str {
    match path.rsplit('.').next().unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "ico" => "image/x-icon",
        "json" => "application/json",
        "woff2" => "font/woff2",
        _ => "application/octet-stream",
    }
}

pub fn assets() -> UiAssets {
    Arc::new(|path: &str| Dist::get(path).map(|f| (f.data.into_owned(), content_type(path))))
}
