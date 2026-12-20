//! 入口: HTTP ルータの組み立て・環境変数の読み込み・infra の配線・起動。
pub mod auth;
mod error;
mod routes;
pub mod state;

pub use routes::{
    admin_reports_router, app_router, calendar_router, events_router, posts_router, router,
    router_with_deps, search_dm_router, social_router,
};
pub use state::{AppState, DevMediaStorage};

use std::sync::Arc;

use sqlx::PgPool;

use crate::app::admin_accounts::AdminAccountsDeps;
use crate::app::admin_auth::AdminAuthDeps;
use crate::app::admin_browsing::AdminBrowsingDeps;
use crate::app::admin_events::AdminEventsDeps;
use crate::app::admin_facilities::AdminFacilitiesDeps;
use crate::app::admin_logs::AdminLogsDeps;
use crate::app::admin_permission_requests::AdminPermissionRequestsDeps;
use crate::app::admin_profile::AdminProfileDeps;
use crate::app::admin_reports::AdminReportsDeps;
use crate::app::admin_suspended_users::AdminSuspendedUsersDeps;
use crate::app::auth::AuthDeps;
use crate::app::calendar::CalendarDeps;
use crate::app::campus_map::CampusMapDeps;
use crate::app::dm::DmDeps;
use crate::app::events::EventsDeps;
use crate::app::facility_posts::FacilityPostsDeps;
use crate::app::posts::PostsDeps;
use crate::app::register::RegisterDeps;
use crate::app::schedule_editor::ScheduleEditorDeps;
use crate::app::search::SearchDeps;
use crate::app::settings::SettingsDeps;
use crate::app::social::SocialDeps;
use crate::domain::auth::IdTokenVerifier;
use crate::domain::clock::Clock;
use crate::domain::media::MediaStorage;
use crate::infra;

const DEFAULT_PORT: u16 = 8080;
const DEFAULT_ALLOWED_HD: &str = "g.neec.ac.jp";
const DEFAULT_SUPABASE_BUCKET: &str = "kamatta-media";

/// 写真・動画ストレージの設定(ADR-0016・ADR-0069)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StorageConfig {
    Supabase { url: String, service_role_key: String, bucket: String },
    LocalDisk,
}

/// 起動時に環境変数から 1 回だけ読む設定(`.env.example` が一覧)。
#[derive(Debug, Clone)]
pub struct Config {
    pub port: u16,
    pub database_url: String,
    pub google_client_ids: Vec<String>,
    pub allowed_hd: String,
    /// 開発用の ID トークン(`dev:<sub>:<email>`)を受け付けるか(ADR-0060)
    pub dev_auth: bool,
    /// 写真・動画の保存先設定(ADR-0069)
    pub storage: StorageConfig,
    /// sd42 定期実行エンドポイントの共有シークレット(ADR-0081)
    pub scheduler_secret: Option<String>,
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        let port_raw = match std::env::var("PORT") {
            Ok(v) => Some(v),
            Err(std::env::VarError::NotPresent) => None,
            Err(std::env::VarError::NotUnicode(_)) => {
                return Err("PORT が UTF-8 として読めない".to_string());
            }
        };
        let port = parse_port(port_raw.as_deref())?;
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
        let k_service = std::env::var("K_SERVICE").ok();
        let dev_auth = dev_auth_enabled(
            std::env::var("KAMATTA_DEV_AUTH").ok().as_deref(),
            k_service.as_deref(),
        )?;
        let storage = resolve_storage_config(
            std::env::var("SUPABASE_URL").ok().as_deref(),
            std::env::var("SUPABASE_SERVICE_ROLE_KEY").ok().as_deref(),
            std::env::var("SUPABASE_BUCKET").ok().as_deref(),
            dev_auth,
            k_service.as_deref(),
        )?;
        let scheduler_secret = std::env::var("SCHEDULER_SECRET")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        Ok(Self {
            port,
            database_url,
            google_client_ids,
            allowed_hd,
            dev_auth,
            storage,
            scheduler_secret,
        })
    }
}

/// `PORT` 環境変数を解釈する。未設定・空なら 8080、数字以外や範囲外(0・65536 以上)は起動エラーにする(#152)。
fn parse_port(raw: Option<&str>) -> Result<u16, String> {
    match raw.map(str::trim) {
        None | Some("") => Ok(DEFAULT_PORT),
        Some(s) => match s.parse::<u16>() {
            Ok(p) if p >= 1 => Ok(p),
            _ => Err(format!("PORT は 1〜65535 の整数にする: {s:?}")),
        },
    }
}

/// 写真・動画ストレージ設定を解決する(ADR-0069)。
/// Supabase 未設定時にローカル保存を許すのは `KAMATTA_DEV_AUTH=1` かつ Cloud Run(`K_SERVICE`)でないときだけ。
fn resolve_storage_config(
    supabase_url: Option<&str>,
    service_role_key: Option<&str>,
    bucket: Option<&str>,
    dev_auth: bool,
    k_service: Option<&str>,
) -> Result<StorageConfig, String> {
    let url = supabase_url.map(str::trim).filter(|s| !s.is_empty());
    let key = service_role_key.map(str::trim).filter(|s| !s.is_empty());
    let bucket_name = bucket
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(DEFAULT_SUPABASE_BUCKET)
        .to_string();

    match (url, key) {
        (Some(u), Some(k)) => Ok(StorageConfig::Supabase {
            url: u.to_string(),
            service_role_key: k.to_string(),
            bucket: bucket_name,
        }),
        (Some(_), None) | (None, Some(_)) => {
            Err("SUPABASE_URL と SUPABASE_SERVICE_ROLE_KEY は両方設定する必要がある(ADR-0069)"
                .to_string())
        }
        (None, None) => {
            if k_service.is_some_and(|v| !v.is_empty()) {
                return Err(
                    "Cloud Run では SUPABASE_URL と SUPABASE_SERVICE_ROLE_KEY が必須(ADR-0069)"
                        .to_string(),
                );
            }
            if dev_auth {
                Ok(StorageConfig::LocalDisk)
            } else {
                Err(
                    "SUPABASE_URL と SUPABASE_SERVICE_ROLE_KEY が未設定(ローカル開発は KAMATTA_DEV_AUTH=1 が必要: ADR-0069)"
                        .to_string(),
                )
            }
        }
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

/// DB 接続プールと本番用の暗号・時刻実装からルータ全体の `AppState` を組み立てる(統合テスト用の既定ローカルストレージ付き)。
pub fn build_app_state(
    pool: PgPool,
    verifier: Arc<dyn IdTokenVerifier>,
    clock: Arc<dyn Clock>,
    allowed_hd: &str,
) -> AppState {
    let local_storage = Arc::new(infra::local_storage::LocalDiskMediaStorage::new(
        infra::local_storage::LocalDiskMediaStorage::default_temp_dir(),
        Arc::new(infra::crypto::CsprngTokenGenerator),
        clock.clone(),
    ));
    let media_storage: Arc<dyn MediaStorage> = local_storage.clone();
    build_app_state_with_storage(
        pool,
        verifier,
        clock,
        allowed_hd,
        media_storage,
        DevMediaStorage(Some(local_storage)),
    )
}

/// ストレージ実装を明示指定してルータ全体の `AppState` を組み立てる(ADR-0069)。
pub fn build_app_state_with_storage(
    pool: PgPool,
    verifier: Arc<dyn IdTokenVerifier>,
    clock: Arc<dyn Clock>,
    allowed_hd: &str,
    media_storage: Arc<dyn MediaStorage>,
    dev_media_storage: DevMediaStorage,
) -> AppState {
    let google_accounts =
        Arc::new(infra::pg_google_accounts::PgGoogleAccountRepo::new(pool.clone()));
    let users = Arc::new(infra::pg_users::PgUserRepo::new(pool.clone()));
    let admins = Arc::new(infra::pg_admins::PgAdminRepo::new(pool.clone()));
    let departments = Arc::new(infra::pg_departments::PgDepartmentRepo::new(pool.clone()));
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
    let pg_posts = Arc::new(infra::pg_posts::PgPostRepo::new(pool.clone()));
    let pg_social = Arc::new(infra::pg_social::PgSocialRepo::new(pool.clone()));
    let pg_events = Arc::new(infra::pg_events::PgEventRepo::new(pool.clone()));
    let facilities = Arc::new(infra::pg_facilities::PgFacilityRepo::new(pool.clone()));
    let congestion = Arc::new(infra::pg_facilities::PgCongestionStatusRepo::new(pool.clone()));
    let facility_use_plans =
        Arc::new(infra::pg_facilities::PgFacilityUsePlanRepo::new(pool.clone()));
    let pg_search = Arc::new(infra::pg_search::PgSearchRepo::new(pool.clone()));
    let pg_dm = Arc::new(infra::pg_dm::PgDmRepo::new(pool.clone()));
    let pg_reports = Arc::new(infra::pg_reports::PgReportRepo::new(pool.clone()));
    let pg_admin_browsing =
        Arc::new(infra::pg_admin_browsing::PgAdminBrowsingRepo::new(pool.clone()));
    let user_schedules = Arc::new(infra::pg_calendar::PgUserScheduleRepo::new(pool));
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
        departments: departments.clone(),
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
        token_generator: token_generator.clone(),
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
        media_storage: media_storage.clone(),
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
        media_storage: media_storage.clone(),
        token_generator: token_generator.clone(),
        token_hasher,
        clock: clock.clone(),
    };
    let posts = PostsDeps {
        posts: pg_posts.clone(),
        departments: departments.clone(),
        follows: pg_posts.clone(),
        direct_messages: pg_posts.clone(),
        notifications: pg_posts.clone(),
        media_storage: media_storage.clone(),
        token_generator: token_generator.clone(),
        user_operation_logs: user_operation_logs.clone(),
        clock: clock.clone(),
    };
    let social = SocialDeps {
        posts: pg_posts,
        profiles: pg_social.clone(),
        follows: pg_social.clone(),
        user_notifications: pg_social.clone(),
        notifications: pg_social.clone(),
        reports: pg_social,
        media_storage: media_storage.clone(),
        token_generator: token_generator.clone(),
        user_operation_logs: user_operation_logs.clone(),
        clock: clock.clone(),
    };
    let campus_map = CampusMapDeps {
        facilities: facilities.clone(),
        congestion: congestion.clone(),
        use_plans: facility_use_plans.clone(),
        events: pg_events.clone(),
        user_operation_logs: user_operation_logs.clone(),
        clock: clock.clone(),
    };
    let facility_posts = FacilityPostsDeps {
        facilities: facilities.clone(),
        use_plans: facility_use_plans.clone(),
        clock: clock.clone(),
    };
    let admin_facilities = AdminFacilitiesDeps {
        facilities: facilities.clone(),
        congestion,
        use_plans: facility_use_plans,
        admin_operation_logs: admin_operation_logs.clone(),
        clock: clock.clone(),
    };
    let events = EventsDeps {
        events: pg_events.clone(),
        facilities,
        departments,
        notifications: pg_events.clone(),
        media_storage: media_storage.clone(),
        token_generator: token_generator.clone(),
        user_operation_logs,
        admin_operation_logs,
        clock: clock.clone(),
        scheduler_secret: None,
    };
    let search = SearchDeps {
        search_histories: pg_search.clone(),
        posts: pg_search.clone(),
        facilities: pg_search.clone(),
        users: pg_search,
        schedules: user_schedules.clone(),
        events: pg_events.clone(),
        media_storage: media_storage.clone(),
        clock: clock.clone(),
    };
    let dm = DmDeps {
        rooms: pg_dm.clone(),
        messages: pg_dm,
        media_storage: media_storage.clone(),
        token_generator,
        clock: clock.clone(),
    };
    let admin_reports = AdminReportsDeps {
        reports: pg_reports,
        media_storage: media_storage.clone(),
        clock: clock.clone(),
    };
    let admin_browsing = AdminBrowsingDeps { browsing: pg_admin_browsing, media_storage };
    let admin_events = AdminEventsDeps { events: pg_events.clone(), clock: clock.clone() };
    let calendar =
        CalendarDeps { schedules: user_schedules.clone(), events: pg_events, clock: clock.clone() };
    let schedule_editor = ScheduleEditorDeps { schedules: user_schedules, clock };

    AppState {
        auth,
        register,
        settings,
        calendar,
        schedule_editor,
        admin_auth,
        admin_logs,
        admin_accounts,
        admin_suspended_users,
        admin_permission_requests,
        admin_profile,
        posts,
        dev_media_storage,
        campus_map,
        facility_posts,
        admin_facilities,
        social,
        events,
        search,
        dm,
        admin_reports,
        admin_browsing,
        admin_events,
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
    let (media_storage, dev_media_storage): (Arc<dyn MediaStorage>, DevMediaStorage) = match &config
        .storage
    {
        StorageConfig::Supabase { url, service_role_key, bucket } => (
            Arc::new(infra::supabase_storage::SupabaseMediaStorage::new(
                url.clone(),
                service_role_key.clone(),
                bucket.clone(),
            )?),
            DevMediaStorage(None),
        ),
        StorageConfig::LocalDisk => {
            let dir = infra::local_storage::LocalDiskMediaStorage::default_temp_dir();
            tracing::warn!(
                dir = %dir.display(),
                "Supabase 未設定かつ KAMATTA_DEV_AUTH=1 のためローカルディスクストレージを使う(ADR-0069)"
            );
            let local = Arc::new(infra::local_storage::LocalDiskMediaStorage::new(
                dir,
                Arc::new(infra::crypto::CsprngTokenGenerator),
                clock.clone(),
            ));
            (local.clone(), DevMediaStorage(Some(local)))
        }
    };
    let mut state = build_app_state_with_storage(
        pool,
        verifier,
        clock,
        &config.allowed_hd,
        media_storage,
        dev_media_storage,
    );
    state.events.scheduler_secret = config.scheduler_secret;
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
    fn port設定は未設定や空なら8080にし数値以外や範囲外は起動エラーにする() {
        assert_eq!(parse_port(None), Ok(8080));
        assert_eq!(parse_port(Some("")), Ok(8080));
        assert_eq!(parse_port(Some("   ")), Ok(8080));
        assert_eq!(parse_port(Some("3000")), Ok(3000));
        assert_eq!(parse_port(Some(" 8081 ")), Ok(8081));
        assert_eq!(parse_port(Some("1")), Ok(1));
        assert_eq!(parse_port(Some("65535")), Ok(65535));

        for bad in ["abc", "8080a", "-1", "0", "65536", "999999"] {
            let err = parse_port(Some(bad)).expect_err(&format!("{bad} must fail"));
            assert!(err.contains("PORT"), "error must mention PORT: {err}");
        }
    }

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

    #[test]
    fn ストレージ設定はcloud_runでsupabase未設定なら起動を止め開発時のみローカル保存を許す() {
        // Supabase 両方あり → Supabase
        assert_eq!(
            resolve_storage_config(
                Some("https://p.supabase.co"),
                Some("key"),
                None,
                false,
                Some("kamatta-backend"),
            ),
            Ok(StorageConfig::Supabase {
                url: "https://p.supabase.co".into(),
                service_role_key: "key".into(),
                bucket: "kamatta-media".into(),
            })
        );
        // 片方だけ → エラー
        assert!(
            resolve_storage_config(Some("https://p.supabase.co"), None, None, true, None).is_err()
        );
        assert!(resolve_storage_config(None, Some("key"), None, true, None).is_err());
        // Cloud Run で未設定 → エラー
        assert!(resolve_storage_config(None, None, None, false, Some("kamatta-backend")).is_err());
        // 本番相当(dev_auth=false)で未設定 → エラー
        assert!(resolve_storage_config(None, None, None, false, None).is_err());
        // ローカル開発(dev_auth=true かつ非 Cloud Run)で未設定 → LocalDisk
        assert_eq!(
            resolve_storage_config(None, None, None, true, None),
            Ok(StorageConfig::LocalDisk)
        );
    }
}
