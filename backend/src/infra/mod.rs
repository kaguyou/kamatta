//! 外部(インフラ): DB(sqlx)・Google 認証・乱数・SHA-256・時刻の実装。
//! domain の trait を実装する。app・entry を import しない(ARCHITECTURE.md §2)。
pub mod crypto;
pub mod db;
pub mod dev_auth;
pub mod google;
pub mod local_storage;
pub mod pg_account_lifecycle;
pub mod pg_admin_browsing;
pub mod pg_admin_events;
pub mod pg_admin_operation_logs;
pub mod pg_admins;
pub mod pg_auto_login_tokens;
pub mod pg_calendar;
pub mod pg_departments;
pub mod pg_dm;
pub mod pg_events;
pub mod pg_facilities;
pub mod pg_google_accounts;
pub mod pg_notification_type_settings;
pub mod pg_permission_requests;
pub mod pg_posts;
pub mod pg_profiles;
pub mod pg_reports;
pub mod pg_search;
pub mod pg_social;
pub mod pg_user_operation_logs;
pub mod pg_users;
pub mod supabase_storage;

use crate::domain::error::DomainError;

pub(crate) fn db_err(e: sqlx::Error) -> DomainError {
    DomainError::Internal(format!("DB: {e}"))
}
