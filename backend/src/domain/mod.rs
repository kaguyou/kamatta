//! 領域(ドメイン): 型・不変条件・純粋な計算・リポジトリ trait。他の層を import しない。
pub mod account_lifecycle;
pub mod admin;
pub mod admin_operation_log;
pub mod auth;
pub mod auto_login_token;
pub mod clock;
pub mod department;
pub mod error;
pub mod facility;
pub mod google_account;
pub mod health;
pub mod notification_setting;
pub mod permission_request;
pub mod profile;
pub mod settings;
pub mod user;
pub mod user_operation_log;
