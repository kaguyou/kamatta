//! 入口: HTTP ルータの組み立てと起動。設定(環境変数)はここで 1 回だけ読む。
use axum::{Json, Router, routing::get};

use crate::app;
use crate::domain::health::Health;

/// ルータを組み立てる。テストからも呼べるように起動と分ける。
pub fn router() -> Router {
    Router::new().route("/health", get(health))
}

async fn health() -> Json<Health> {
    Json(app::health::check_health())
}

/// 環境変数 `PORT`(既定 8080)で待ち受ける。
pub async fn run() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();
    let port: u16 = std::env::var("PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(8080);
    let listener = tokio::net::TcpListener::bind(("0.0.0.0", port)).await?;
    tracing::info!(port, "kamatta-backend を起動");
    axum::serve(listener, router()).with_graceful_shutdown(shutdown_signal()).await?;
    Ok(())
}

/// Ctrl-C(SIGINT)か SIGTERM で止める。Cloud Run やコンテナランタイムは SIGTERM を送ってくる。
async fn shutdown_signal() {
    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut sig) => {
                sig.recv().await;
            }
            Err(_) => std::future::pending::<()>().await,
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        _ = tokio::signal::ctrl_c() => {},
        _ = terminate => {},
    }
    tracing::info!("停止信号を受けたので終了する");
}
