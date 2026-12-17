//! 用途(ユースケース): 1 ユースケース = 1 関数。domain だけに依存し、外部は domain の trait で受け取る。
pub mod auth;
pub mod health;
pub mod register;
pub mod settings;
