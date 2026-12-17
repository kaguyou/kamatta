//! ルータ一覧。入力 JSON → domain の型、app の結果 → JSON だけを書く(業務ルールは置かない)。
use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::routing::{delete, get, patch, post, put};
use axum::{Json, Router};
use serde::Deserialize;

use crate::app;
use crate::app::auth::AuthDeps;
use crate::app::register::RegisterDeps;
use crate::app::settings::SettingsDeps;
use crate::domain::auth::{
    LoginOutcome, RegisterCheckOutcome, RegisterChoice, RegisterOutcome, SessionCheckOutcome,
};
use crate::domain::auto_login_token::Principal;
use crate::domain::error::DomainError;
use crate::domain::health::Health;
use crate::domain::settings::{
    DeleteAccountOutcome, LogoutOutcome, NotificationKindUpdated, NotifyOnUpdated, UserSettings,
};
use crate::domain::user::UserId;
use crate::entry::auth::{Authenticated, extract_bearer};
use crate::entry::error::{ApiError, ApiResult};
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
        .route("/auth/register/check", post(register_check))
        .route("/auth/register", post(register))
        .route("/auth/register/choice", post(register_choice))
        .route("/settings", get(get_settings))
        .route("/settings/notifications", patch(update_global_notifications))
        .route("/settings/notifications/kinds/{kind}", put(update_notification_kind))
        .route("/auth/logout", post(logout))
        .route("/account", delete(delete_account))
        .with_state(state)
}

/// 認証の依存だけで組み立てるルータ(sd01 の統合テスト用)。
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
    headers: HeaderMap,
) -> ApiResult<Json<SessionCheckOutcome>> {
    Ok(Json(app::auth::check_session(&deps, extract_bearer(&headers)).await?))
}

fn require_user(auth: Authenticated) -> Result<UserId, ApiError> {
    match auth.principal() {
        Principal::User(id) => Ok(id),
        Principal::Admin(_) => Err(DomainError::Forbidden.into()),
    }
}

/// sd02-5〜13: Google の ID トークンで登録できるか確認する。
async fn register_check(
    State(deps): State<RegisterDeps>,
    Json(body): Json<LoginRequest>,
) -> ApiResult<Json<RegisterCheckOutcome>> {
    Ok(Json(app::register::check_registration(&deps, &body.id_token).await?))
}

/// sd02-14〜30: アカウントを新規登録する(未登録・削除後 30 日超)。
async fn register(
    State(deps): State<RegisterDeps>,
    Json(body): Json<LoginRequest>,
) -> ApiResult<Json<RegisterOutcome>> {
    Ok(Json(app::register::register(&deps, &body.id_token).await?))
}

#[derive(Deserialize)]
struct RegisterChoiceRequest {
    id_token: String,
    choice: RegisterChoice,
}

/// sd02-33〜94: 削除後 30 日以内のアカウントを復活するか新しく登録する。
async fn register_choice(
    State(deps): State<RegisterDeps>,
    Json(body): Json<RegisterChoiceRequest>,
) -> ApiResult<Json<RegisterOutcome>> {
    Ok(Json(app::register::register_with_choice(&deps, &body.id_token, body.choice).await?))
}

/// sd23-2〜18: 設定を取得する。
async fn get_settings(
    State(deps): State<SettingsDeps>,
    auth: Authenticated,
) -> ApiResult<Json<UserSettings>> {
    let user_id = require_user(auth)?;
    Ok(Json(app::settings::get_settings(&deps, user_id).await?))
}

#[derive(Deserialize)]
struct UpdateNotifyOnRequest {
    notify_on: bool,
}

/// sd23-20〜24: 全体の通知オン・オフを更新する。
async fn update_global_notifications(
    State(deps): State<SettingsDeps>,
    auth: Authenticated,
    Json(body): Json<UpdateNotifyOnRequest>,
) -> ApiResult<Json<NotifyOnUpdated>> {
    let user_id = require_user(auth)?;
    Ok(Json(app::settings::update_global_notifications(&deps, user_id, body.notify_on).await?))
}

#[derive(Deserialize)]
struct UpdateNotificationKindRequest {
    enabled: bool,
}

/// sd23-26〜32: 通知種別(1〜9)のオン・オフを更新する。
async fn update_notification_kind(
    State(deps): State<SettingsDeps>,
    auth: Authenticated,
    Path(kind): Path<i32>,
    Json(body): Json<UpdateNotificationKindRequest>,
) -> ApiResult<Json<NotificationKindUpdated>> {
    let user_id = require_user(auth)?;
    Ok(Json(app::settings::update_notification_kind(&deps, user_id, kind, body.enabled).await?))
}

/// sd23-38〜44: ログアウトする(今回のトークンを削除)。
async fn logout(
    State(deps): State<SettingsDeps>,
    auth: Authenticated,
    headers: HeaderMap,
) -> ApiResult<Json<LogoutOutcome>> {
    let user_id = require_user(auth)?;
    let raw_token = extract_bearer(&headers).ok_or(DomainError::Unauthorized)?;
    Ok(Json(app::settings::logout(&deps, user_id, raw_token).await?))
}

/// sd23-50〜111: アカウントを論理削除する。
async fn delete_account(
    State(deps): State<SettingsDeps>,
    auth: Authenticated,
) -> ApiResult<Json<DeleteAccountOutcome>> {
    let user_id = require_user(auth)?;
    Ok(Json(app::settings::delete_account(&deps, user_id).await?))
}
