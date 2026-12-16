//! ルータ一覧。入力 JSON → domain の型、app の結果 → JSON だけを書く(業務ルールは置かない)。
use axum::extract::State;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;

use crate::app;
use crate::app::auth::AuthDeps;
use crate::domain::auth::{LoginOutcome, SessionCheckOutcome};
use crate::domain::health::Health;
use crate::entry::auth::Authenticated;
use crate::entry::error::ApiResult;

/// 依存を持たない最小ルータ(`/health` のみ)。
pub fn router() -> Router {
    Router::new().route("/health", get(health))
}

/// 依存を差し込んだ本番・統合テスト用のルータ。
pub fn router_with_deps(deps: AuthDeps) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/auth/login", post(login))
        .route("/auth/session", get(session))
        .with_state(deps)
}

async fn health() -> Json<Health> {
    Json(app::health::check_health())
}

#[derive(Deserialize)]
struct LoginRequest {
    id_token: String,
}

/// sd01-20〜33: Google の ID トークンでログインする。
async fn login(
    State(deps): State<AuthDeps>,
    Json(body): Json<LoginRequest>,
) -> ApiResult<Json<LoginOutcome>> {
    Ok(Json(app::auth::login(&deps, &body.id_token).await?))
}

/// sd01-2〜13: 自動ログイントークンからログイン状態を確認する。
async fn session(
    State(deps): State<AuthDeps>,
    auth: Option<Authenticated>,
) -> ApiResult<Json<SessionCheckOutcome>> {
    let resolved = auth.map(Authenticated::into_resolved);
    Ok(Json(app::auth::check_session_with_resolved(&deps, resolved).await?))
}
