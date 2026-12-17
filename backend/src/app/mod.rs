//! 用途(ユースケース): 1 ユースケース = 1 関数。domain だけに依存し、外部は domain の trait で受け取る。
pub mod admin_accounts;
pub mod admin_auth;
pub mod admin_browsing;
pub mod admin_events;
pub mod admin_facilities;
pub mod admin_logs;
pub mod admin_permission_requests;
pub mod admin_profile;
pub mod admin_reports;
pub mod admin_suspended_users;
pub mod auth;
pub mod campus_map;
pub mod facility_posts;
pub mod health;
pub mod posts;
pub mod register;
pub mod settings;
