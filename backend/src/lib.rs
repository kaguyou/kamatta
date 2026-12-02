//! kamatta(学内交流 SNS)の API サーバ。
//!
//! 層と依存の向き(ARCHITECTURE.md §2):
//!   entry → app → domain ← infra
//! domain は他の層を知らない。app は domain だけを使う。infra は domain の trait を実装する。
pub mod app;
pub mod domain;
pub mod entry;
pub mod infra;
