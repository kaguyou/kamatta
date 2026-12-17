//! ルータ一覧。入力 JSON → domain の型、app の結果 → JSON だけを書く(業務ルールは置かない)。
use axum::extract::State;
use axum::http::HeaderMap;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;

use crate::app;
use crate::app::auth::AuthDeps;
use crate::domain::auth::{LoginOutcome, SessionCheckOutcome};
use crate::domain::health::Health;
use crate::entry::auth::extract_bearer;
use crate::entry::error::ApiResult;
use crate::entry::state::AppState;

/// 依存を持たない最小ルータ(`/health` のみ)。
pub fn router() -> Router {
    Router::new().route("/health", get(health))
}

/// 本番・統合テスト用のルータ。ハンドラは `State<○○Deps>` で必要な依存だけを受け取る(`entry::state`)。
pub fn app_router(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/auth/login", post(login))
        .route("/auth/session", get(session))
        .with_state(state)
}

/// 認証の依存だけで組み立てるルータ(sd01 の統合テスト用)。
pub fn router_with_deps(deps: AuthDeps) -> Router {
    app_router(AppState { auth: deps })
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
    headers: HeaderMap,
) -> ApiResult<Json<SessionCheckOutcome>> {
    Ok(Json(app::auth::check_session(&deps, extract_bearer(&headers)).await?))
}
