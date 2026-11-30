//! 新しい版の通知（自動では更新しない）
use std::time::Duration;

/// 確認先。実行時の環境変数 ＞ ビルド時の環境変数（release.yml が設定する）。どちらも無ければ確認しない
fn api_url() -> Option<String> {
    std::env::var("END_SHIP_RELEASES_API")
        .ok()
        .filter(|s| !s.is_empty())
        .or_else(|| option_env!("END_SHIP_RELEASES_API").map(str::to_string))
}

/// (新しい版, リリースのページ)。失敗しても None
pub async fn check() -> Option<(String, String)> {
    let url = api_url()?;
    let http = reqwest::Client::builder()
        .user_agent(concat!(
            env!("CARGO_BIN_NAME"),
            "/",
            env!("CARGO_PKG_VERSION")
        ))
        .timeout(Duration::from_secs(5))
        .build()
        .ok()?;
    let v: serde_json::Value = http
        .get(url)
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?
        .json()
        .await
        .ok()?;
    let tag = v.get("tag_name")?.as_str()?;
    let page = v
        .get("html_url")
        .and_then(|u| u.as_str())
        .unwrap_or_default()
        .to_string();
    es_core::newer_release(env!("CARGO_PKG_VERSION"), tag).map(|ver| (ver, page))
}
