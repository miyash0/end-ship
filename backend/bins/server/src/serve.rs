use std::net::SocketAddr;

use es_modrinth::ModrinthClient;
use es_server::App;
use es_server::paths::DataDir;
use rust_i18n::t;
use tracing_subscriber::EnvFilter;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

use crate::CmdResult;

/// テストや自前のミラーで Modrinth の URL を変える
pub const ENV_MODRINTH_URL: &str = "END_SHIP_MODRINTH_URL";

pub fn modrinth() -> ModrinthClient {
    match std::env::var(ENV_MODRINTH_URL) {
        Ok(u) if !u.is_empty() => ModrinthClient::new(&u),
        _ => ModrinthClient::default(),
    }
}

fn init_logging(data: &DataDir, verbose: u8) -> tracing_appender::non_blocking::WorkerGuard {
    let file = tracing_appender::rolling::daily(data.logs(), "gateway.log");
    let (writer, guard) = tracing_appender::non_blocking(file);
    let level = match verbose {
        0 => "info",
        1 => "debug",
        _ => "trace",
    };
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(level));
    tracing_subscriber::registry()
        .with(filter)
        .with(tracing_subscriber::fmt::layer().with_writer(std::io::stderr))
        .with(
            tracing_subscriber::fmt::layer()
                .with_ansi(false)
                .with_writer(writer),
        )
        .init();
    guard
}

pub async fn serve(
    data: DataDir,
    listen: Option<SocketAddr>,
    admin_listen: Option<SocketAddr>,
    verbose: u8,
) -> CmdResult {
    data.ensure()?;
    let _guard = init_logging(&data, verbose);
    let app = App::new(data, modrinth())?;
    let config = app.config();
    let public_addr = listen.unwrap_or(config.listen);
    if let Some(addr) = listen {
        app.set_listen_override(addr);
    }
    let admin_addr = admin_listen.unwrap_or(config.admin_listen);
    if !admin_addr.ip().is_loopback() {
        tracing::warn!("{}", t!("server.serve.admin_exposed", addr = admin_addr));
    }
    if config.needs_public_url(public_addr) {
        tracing::warn!(
            "{}",
            t!("server.serve.public_url_missing", addr = public_addr)
        );
    }
    // 確定値と検出結果を比べる（version-detection 3.1）
    for s in app.list().await? {
        let dir = std::path::PathBuf::from(&s.dir);
        let d = tokio::task::spawn_blocking(move || es_server::detect::detect(&dir)).await?;
        if let Some(t) = d.target
            && t != s.target
        {
            tracing::warn!(
                "{}",
                t!(
                    "server.serve.target_changed",
                    id = s.gateway_id,
                    detected = crate::output::target(&t),
                    confirmed = crate::output::target(&s.target)
                )
            );
        }
    }
    let a2 = app.clone();
    tokio::spawn(async move {
        if let Some((v, page)) = crate::update::check().await {
            tracing::info!("{}", t!("common.update_available", version = v, url = page));
            *a2.update.write().unwrap() = Some(es_api::admin::UpdateInfo {
                version: v,
                url: page,
            });
        }
    });
    let public = tokio::net::TcpListener::bind(public_addr).await?;
    let admin = tokio::net::TcpListener::bind(admin_addr).await?;
    tracing::info!(
        "{}",
        t!(
            "server.serve.listening",
            public = public.local_addr()?,
            admin = admin.local_addr()?
        )
    );
    let p = axum::serve(public, es_server::http::public_router(app.clone()));
    let a = axum::serve(
        admin,
        es_server::http::admin_router_with_ui(app.clone(), Some(crate::ui::assets())),
    );
    tokio::select! {
        r = p => r?,
        r = a => r?,
        _ = tokio::signal::ctrl_c() => tracing::info!("shutting down"),
    }
    Ok(())
}
