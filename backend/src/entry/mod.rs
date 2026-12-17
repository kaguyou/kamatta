//! 入口: HTTP ルータの組み立て・環境変数の読み込み・infra の配線・起動。
pub mod auth;
mod error;
mod routes;

pub use routes::{router, router_with_deps};

use std::sync::Arc;

use sqlx::PgPool;

use crate::app::auth::AuthDeps;
use crate::domain::auth::IdTokenVerifier;
use crate::domain::clock::Clock;
use crate::infra;

const DEFAULT_ALLOWED_HD: &str = "g.neec.ac.jp";

/// 起動時に環境変数から 1 回だけ読む設定(`.env.example` が一覧)。
#[derive(Debug, Clone)]
pub struct Config {
    pub port: u16,
    pub database_url: String,
    pub google_client_ids: Vec<String>,
    pub allowed_hd: String,
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        let port = std::env::var("PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(8080);
        let database_url =
            std::env::var("DATABASE_URL").map_err(|_| "DATABASE_URL が未設定".to_string())?;
        let google_client_ids = std::env::var("GOOGLE_CLIENT_ID")
            .unwrap_or_default()
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from)
            .collect();
        let allowed_hd = std::env::var("GOOGLE_ALLOWED_HD")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| DEFAULT_ALLOWED_HD.to_string());
        Ok(Self { port, database_url, google_client_ids, allowed_hd })
    }
}

/// DB 接続プールと本番用の暗号・時刻実装から `AuthDeps` を組み立てる。
pub fn build_auth_deps(
    pool: PgPool,
    verifier: Arc<dyn IdTokenVerifier>,
    clock: Arc<dyn Clock>,
    allowed_hd: &str,
) -> AuthDeps {
    AuthDeps {
        verifier,
        google_accounts: Arc::new(infra::pg_google_accounts::PgGoogleAccountRepo::new(
            pool.clone(),
        )),
        users: Arc::new(infra::pg_users::PgUserRepo::new(pool.clone())),
        auto_login_tokens: Arc::new(infra::pg_auto_login_tokens::PgAutoLoginTokenRepo::new(
            pool.clone(),
        )),
        user_operation_logs: Arc::new(infra::pg_user_operation_logs::PgUserOperationLogRepo::new(
            pool,
        )),
        clock,
        token_generator: Arc::new(infra::crypto::CsprngTokenGenerator),
        token_hasher: Arc::new(infra::crypto::Sha256TokenHasher),
        allowed_hd: allowed_hd.to_string(),
    }
}

/// 環境変数を読み、DB 接続・マイグレーションのあとに `PORT`(既定 8080)で待ち受ける。
pub async fn run() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();
    let config = Config::from_env()?;
    if config.google_client_ids.is_empty() {
        tracing::warn!("GOOGLE_CLIENT_ID が空。Google の ID トークン検証はすべて拒否される(401)");
    }
    let pool = infra::db::connect(&config.database_url).await?;
    let clock: Arc<dyn Clock> = Arc::new(infra::crypto::SystemClock);
    let verifier: Arc<dyn IdTokenVerifier> = Arc::new(infra::google::GoogleIdTokenVerifier::new(
        config.google_client_ids,
        clock.clone(),
    )?);
    let deps = build_auth_deps(pool, verifier, clock, &config.allowed_hd);
    let listener = tokio::net::TcpListener::bind(("0.0.0.0", config.port)).await?;
    tracing::info!(port = config.port, allowed_hd = %config.allowed_hd, "kamatta-backend を起動");
    axum::serve(listener, router_with_deps(deps)).with_graceful_shutdown(shutdown_signal()).await?;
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
