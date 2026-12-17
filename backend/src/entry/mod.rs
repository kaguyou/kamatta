//! 入口: HTTP ルータの組み立て・環境変数の読み込み・infra の配線・起動。
pub mod auth;
mod error;
mod routes;
pub mod state;

pub use routes::{app_router, router, router_with_deps};
pub use state::AppState;

use std::sync::Arc;

use sqlx::PgPool;

use crate::app::admin_accounts::AdminAccountsDeps;
use crate::app::admin_auth::AdminAuthDeps;
use crate::app::admin_facilities::AdminFacilitiesDeps;
use crate::app::admin_logs::AdminLogsDeps;
use crate::app::admin_permission_requests::AdminPermissionRequestsDeps;
use crate::app::admin_profile::AdminProfileDeps;
use crate::app::admin_suspended_users::AdminSuspendedUsersDeps;
use crate::app::auth::AuthDeps;
use crate::app::campus_map::CampusMapDeps;
use crate::app::facility_posts::FacilityPostsDeps;
use crate::app::register::RegisterDeps;
use crate::app::settings::SettingsDeps;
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
    /// 開発用の ID トークン(`dev:<sub>:<email>`)を受け付けるか(ADR-0060)
    pub dev_auth: bool,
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
        let dev_auth = dev_auth_enabled(
            std::env::var("KAMATTA_DEV_AUTH").ok().as_deref(),
            std::env::var("K_SERVICE").ok().as_deref(),
        )?;
        Ok(Self { port, database_url, google_client_ids, allowed_hd, dev_auth })
    }
}

/// `KAMATTA_DEV_AUTH=1` なら開発用のログインを有効にする。Cloud Run(`K_SERVICE` が入る)では起動を止める(ADR-0060)。
fn dev_auth_enabled(flag: Option<&str>, k_service: Option<&str>) -> Result<bool, String> {
    let on = match flag.map(str::trim) {
        None | Some("") | Some("0") => false,
        Some("1") => true,
        Some(other) => {
            return Err(format!("KAMATTA_DEV_AUTH は 1 か 0(または空)にする: {other:?}"));
        }
    };
    if on && k_service.is_some_and(|v| !v.is_empty()) {
        return Err("KAMATTA_DEV_AUTH は Cloud Run では使えない(ADR-0060)".to_string());
    }
    Ok(on)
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
        admins: Arc::new(infra::pg_admins::PgAdminRepo::new(pool.clone())),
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

/// DB 接続プールと本番用の暗号・時刻実装からルータ全体の `AppState` を組み立てる。
pub fn build_app_state(
    pool: PgPool,
    verifier: Arc<dyn IdTokenVerifier>,
    clock: Arc<dyn Clock>,
    allowed_hd: &str,
) -> AppState {
    let google_accounts =
        Arc::new(infra::pg_google_accounts::PgGoogleAccountRepo::new(pool.clone()));
    let users = Arc::new(infra::pg_users::PgUserRepo::new(pool.clone()));
    let admins = Arc::new(infra::pg_admins::PgAdminRepo::new(pool.clone()));
    let departments = Arc::new(infra::pg_departments::PgDepartmentRepo::new());
    let profiles = Arc::new(infra::pg_profiles::PgProfileRepo::new(pool.clone()));
    let account_lifecycle =
        Arc::new(infra::pg_account_lifecycle::PgAccountLifecycleRepo::new(pool.clone()));
    let notification_type_settings = Arc::new(
        infra::pg_notification_type_settings::PgNotificationTypeSettingRepo::new(pool.clone()),
    );
    let auto_login_tokens =
        Arc::new(infra::pg_auto_login_tokens::PgAutoLoginTokenRepo::new(pool.clone()));
    let user_operation_logs =
        Arc::new(infra::pg_user_operation_logs::PgUserOperationLogRepo::new(pool.clone()));
    let admin_operation_logs =
        Arc::new(infra::pg_admin_operation_logs::PgAdminOperationLogRepo::new(pool.clone()));
    let permission_requests =
        Arc::new(infra::pg_permission_requests::PgPermissionRequestRepo::new(pool.clone()));
    let facilities = Arc::new(infra::pg_facilities::PgFacilityRepo::new(pool.clone()));
    let congestion = Arc::new(infra::pg_facilities::PgCongestionStatusRepo::new(pool.clone()));
    let facility_use_plans =
        Arc::new(infra::pg_facilities::PgFacilityUsePlanRepo::new(pool.clone()));
    let facility_events = Arc::new(infra::pg_facilities::PgFacilityEventRepo::new(pool));
    let token_generator = Arc::new(infra::crypto::CsprngTokenGenerator);
    let token_hasher = Arc::new(infra::crypto::Sha256TokenHasher);

    let auth = AuthDeps {
        verifier: verifier.clone(),
        google_accounts: google_accounts.clone(),
        users: users.clone(),
        admins: admins.clone(),
        auto_login_tokens: auto_login_tokens.clone(),
        user_operation_logs: user_operation_logs.clone(),
        clock: clock.clone(),
        token_generator: token_generator.clone(),
        token_hasher: token_hasher.clone(),
        allowed_hd: allowed_hd.to_string(),
    };
    let register = RegisterDeps {
        verifier: verifier.clone(),
        google_accounts: google_accounts.clone(),
        users: users.clone(),
        departments,
        profiles: profiles.clone(),
        account_lifecycle: account_lifecycle.clone(),
        auto_login_tokens: auto_login_tokens.clone(),
        user_operation_logs: user_operation_logs.clone(),
        clock: clock.clone(),
        token_generator: token_generator.clone(),
        token_hasher: token_hasher.clone(),
        allowed_hd: allowed_hd.to_string(),
    };
    let settings = SettingsDeps {
        users: users.clone(),
        profiles,
        google_accounts: google_accounts.clone(),
        notification_type_settings,
        account_lifecycle,
        auto_login_tokens: auto_login_tokens.clone(),
        user_operation_logs: user_operation_logs.clone(),
        clock: clock.clone(),
        token_hasher: token_hasher.clone(),
    };
    let admin_auth = AdminAuthDeps {
        verifier,
        google_accounts,
        admins: admins.clone(),
        auto_login_tokens: auto_login_tokens.clone(),
        admin_operation_logs: admin_operation_logs.clone(),
        clock: clock.clone(),
        token_generator,
        token_hasher: token_hasher.clone(),
        allowed_hd: allowed_hd.to_string(),
    };
    let admin_logs = AdminLogsDeps {
        user_operation_logs: user_operation_logs.clone(),
        admin_operation_logs: admin_operation_logs.clone(),
    };
    let admin_accounts = AdminAccountsDeps {
        admins: admins.clone(),
        permission_requests: permission_requests.clone(),
        admin_operation_logs: admin_operation_logs.clone(),
        clock: clock.clone(),
        allowed_hd: allowed_hd.to_string(),
    };
    let admin_suspended_users = AdminSuspendedUsersDeps {
        users,
        admin_operation_logs: admin_operation_logs.clone(),
        clock: clock.clone(),
    };
    let admin_permission_requests =
        AdminPermissionRequestsDeps { permission_requests, clock: clock.clone() };
    let admin_profile = AdminProfileDeps {
        admins,
        auto_login_tokens,
        admin_operation_logs: admin_operation_logs.clone(),
        token_hasher,
        clock: clock.clone(),
    };
    let campus_map = CampusMapDeps {
        facilities: facilities.clone(),
        congestion: congestion.clone(),
        use_plans: facility_use_plans.clone(),
        events: facility_events,
        user_operation_logs: user_operation_logs.clone(),
        clock: clock.clone(),
    };
    let facility_posts = FacilityPostsDeps {
        facilities: facilities.clone(),
        use_plans: facility_use_plans.clone(),
        user_operation_logs,
        clock: clock.clone(),
    };
    let admin_facilities = AdminFacilitiesDeps {
        facilities,
        congestion,
        use_plans: facility_use_plans,
        admin_operation_logs,
        clock,
    };

    AppState {
        auth,
        register,
        settings,
        admin_auth,
        admin_logs,
        admin_accounts,
        admin_suspended_users,
        admin_permission_requests,
        admin_profile,
        campus_map,
        facility_posts,
        admin_facilities,
    }
}

/// 環境変数を読み、DB 接続・マイグレーションのあとに `PORT`(既定 8080)で待ち受ける。
pub async fn run() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();
    let config = Config::from_env()?;
    if config.google_client_ids.is_empty() && !config.dev_auth {
        tracing::warn!("GOOGLE_CLIENT_ID が空。Google の ID トークン検証はすべて拒否される(401)");
    }
    let pool = infra::db::connect(&config.database_url).await?;
    let clock: Arc<dyn Clock> = Arc::new(infra::crypto::SystemClock);
    let verifier: Arc<dyn IdTokenVerifier> = if config.dev_auth {
        tracing::warn!(
            "KAMATTA_DEV_AUTH=1: 開発用の ID トークン(dev:<sub>:<email>)を受け付ける。本番では使わない"
        );
        Arc::new(infra::dev_auth::DevIdTokenVerifier)
    } else {
        Arc::new(infra::google::GoogleIdTokenVerifier::new(
            config.google_client_ids.clone(),
            clock.clone(),
        )?)
    };
    let state = build_app_state(pool, verifier, clock, &config.allowed_hd);
    // 開発用のログインが有効なら、同じネットワークの他人がなりすませないよう自分の機械からだけ受ける
    // (エミュレータからは 10.0.2.2 で届く。ADR-0060)
    let host = if config.dev_auth { "127.0.0.1" } else { "0.0.0.0" };
    let listener = tokio::net::TcpListener::bind((host, config.port)).await?;
    tracing::info!(port = config.port, allowed_hd = %config.allowed_hd, "kamatta-backend を起動");
    axum::serve(listener, app_router(state)).with_graceful_shutdown(shutdown_signal()).await?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 開発用ログインは_1_のときだけ有効で_cloud_run_では起動を止める() {
        assert_eq!(dev_auth_enabled(None, None), Ok(false));
        assert_eq!(dev_auth_enabled(Some("0"), None), Ok(false));
        assert_eq!(dev_auth_enabled(Some("1"), None), Ok(true));
        assert_eq!(dev_auth_enabled(Some("1"), Some("")), Ok(true));
        assert!(dev_auth_enabled(Some("1"), Some("kamatta-backend")).is_err());
        assert_eq!(dev_auth_enabled(None, Some("kamatta-backend")), Ok(false));
        // 1・0・空 以外は黙って無効にせず、起動を止める
        assert!(dev_auth_enabled(Some("true"), None).is_err());
        assert!(dev_auth_enabled(Some("yes"), None).is_err());
    }
}
