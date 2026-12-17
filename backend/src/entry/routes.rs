//! ルータ一覧。入力 JSON → domain の型、app の結果 → JSON だけを書く(業務ルールは置かない)。
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{delete, get, patch, post, put};
use axum::{Json, Router};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::app;
use crate::app::admin_accounts::AdminAccountsDeps;
use crate::app::admin_auth::AdminAuthDeps;
use crate::app::admin_facilities::AdminFacilitiesDeps;
use crate::app::admin_logs::AdminLogsDeps;
use crate::app::admin_permission_requests::{
    AdminPermissionRequestsDeps, RequestScope, RequestStatusFilter,
};
use crate::app::admin_profile::AdminProfileDeps;
use crate::app::admin_suspended_users::AdminSuspendedUsersDeps;
use crate::app::auth::AuthDeps;
use crate::app::campus_map::CampusMapDeps;
use crate::app::facility_posts::FacilityPostsDeps;
use crate::app::register::RegisterDeps;
use crate::app::settings::SettingsDeps;
use crate::domain::admin::{AdminListItem, AdminLoginOutcome, AdminProfile};
use crate::domain::admin_operation_log::AdminOperationLogEntry;
use crate::domain::auth::{
    LoginOutcome, RegisterCheckOutcome, RegisterChoice, RegisterOutcome, SessionCheckOutcome,
};
use crate::domain::auto_login_token::{AdminId, Principal};
use crate::domain::error::DomainError;
use crate::domain::facility::{
    AdminBuildingFacilityStatus, AdminDeleteFacilityPostOutcome, AdminOutdoorFacilityStatus,
    Building, BuildingId, BuildingInfo, CongestionSummary, Facility, FacilityId, FacilityUsePlanId,
    FacilityUsePlanItem, FloorScheduleResponse,
};
use crate::domain::health::Health;
use crate::domain::permission_request::{
    ApproveOutcome, PermissionRequestId, PermissionRequestItem, PermissionRequestStatus,
};
use crate::domain::settings::{
    DeleteAccountOutcome, LogoutOutcome, NotificationKindUpdated, NotifyOnUpdated, UserSettings,
};
use crate::domain::user::{SuspendedUserAccount, UserId};
use crate::domain::user_operation_log::UserOperationLogEntry;
use crate::entry::auth::{Authenticated, AuthenticatedAdmin, extract_bearer};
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
        // --- 利用者アカウント・設定関連(sd02・sd23) ---
        .route("/auth/register/check", post(register_check))
        .route("/auth/register", post(register))
        .route("/auth/register/choice", post(register_choice))
        .route("/settings", get(get_settings))
        .route("/settings/notifications", patch(update_global_notifications))
        .route("/settings/notifications/kinds/{kind}", put(update_notification_kind))
        .route("/auth/logout", post(logout))
        .route("/account", delete(delete_account))
        // --- 管理者アカウント関連(sd24・sd29〜sd35) ---
        .route("/admin/auth/login", post(admin_login))
        .route("/admin/auth/logout", post(admin_logout))
        .route("/admin/logs/users", get(admin_user_logs))
        .route("/admin/logs/admins", get(admin_admin_logs))
        .route("/admin/admins", get(admin_list_admins))
        .route("/admin/admins/add-requests", post(admin_request_add))
        .route("/admin/admins/{admin_id}", get(admin_get_detail))
        .route("/admin/admins/{admin_id}/suspend-requests", post(admin_request_suspend))
        .route("/admin/suspended-users", get(admin_list_suspended_users))
        .route("/admin/suspended-users/{user_id}/unsuspend", post(admin_unsuspend_user))
        .route("/admin/permission-requests", get(admin_list_permission_requests))
        .route(
            "/admin/permission-requests/{request_id}/approve",
            post(admin_approve_permission_request),
        )
        .route("/admin/profile", get(admin_get_profile).patch(admin_update_profile))
        // --- 施設・学内マップ関連(sd13・sd14・sd37) ---
        .route("/facilities/buildings", get(list_facility_buildings))
        .route("/facilities/buildings/{building_id}", get(get_facility_building_info))
        .route("/facilities/buildings/{building_id}/floors", get(list_facility_floors))
        .route(
            "/facilities/buildings/{building_id}/floors/{floor_number}/facilities",
            get(list_floor_facilities),
        )
        .route("/facilities/outdoor", get(list_outdoor_facilities))
        .route(
            "/facilities/buildings/{building_id}/floors/{floor_number}/schedules",
            get(get_floor_schedules),
        )
        .route("/facilities/outdoor/schedules", get(get_outdoor_schedules))
        .route("/facilities/{facility_id}/congestion", put(select_facility_congestion))
        .route("/facilities/use-plans", post(create_facility_use_plan))
        .route("/admin/facilities/buildings", get(admin_list_facility_buildings))
        .route(
            "/admin/facilities/buildings/{building_id}/status",
            get(admin_get_building_facility_status),
        )
        .route("/admin/facilities/outdoor/status", get(admin_get_outdoor_facility_status))
        .route(
            "/admin/facilities/{facility_id}/congestion/{user_id}",
            delete(admin_delete_congestion_status),
        )
        .route("/admin/facilities/use-plans/{use_plan_id}", delete(admin_delete_facility_use_plan))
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

// === 管理者アカウント関連(sd24・sd29〜sd35) ========================================

/// sd24-5〜29: 管理者としてログインする。
async fn admin_login(
    State(deps): State<AdminAuthDeps>,
    Json(body): Json<LoginRequest>,
) -> ApiResult<Json<AdminLoginOutcome>> {
    Ok(Json(app::admin_auth::login(&deps, &body.id_token).await?))
}

#[derive(Serialize)]
struct LogoutResponse {
    status: &'static str,
}

/// sd34-12〜17: 管理者ログアウト。
async fn admin_logout(
    auth: AuthenticatedAdmin,
    State(deps): State<AdminProfileDeps>,
    headers: HeaderMap,
) -> ApiResult<Json<LogoutResponse>> {
    let raw_token = extract_bearer(&headers).ok_or(DomainError::Unauthorized)?;
    app::admin_profile::logout(&deps, auth.admin_id(), raw_token).await?;
    Ok(Json(LogoutResponse { status: "logged_out" }))
}

#[derive(Deserialize)]
struct LogPageQuery {
    limit: Option<i64>,
    offset: Option<i64>,
}

#[derive(Serialize)]
struct UserLogsResponse {
    logs: Vec<UserOperationLogEntry>,
}

/// sd29-2〜6・12〜14: ユーザー操作ログ一覧。
async fn admin_user_logs(
    _auth: AuthenticatedAdmin,
    State(deps): State<AdminLogsDeps>,
    Query(query): Query<LogPageQuery>,
) -> ApiResult<Json<UserLogsResponse>> {
    let logs = app::admin_logs::list_user_logs(&deps, query.limit, query.offset).await?;
    Ok(Json(UserLogsResponse { logs }))
}

#[derive(Serialize)]
struct AdminLogsResponse {
    logs: Vec<AdminOperationLogEntry>,
}

/// sd29-8〜11: 管理者操作ログ一覧。
async fn admin_admin_logs(
    _auth: AuthenticatedAdmin,
    State(deps): State<AdminLogsDeps>,
    Query(query): Query<LogPageQuery>,
) -> ApiResult<Json<AdminLogsResponse>> {
    let logs = app::admin_logs::list_admin_logs(&deps, query.limit, query.offset).await?;
    Ok(Json(AdminLogsResponse { logs }))
}

#[derive(Serialize)]
struct AdminListResponse {
    admins: Vec<AdminListItem>,
}

/// sd30-2〜9: 管理者一覧。
async fn admin_list_admins(
    auth: AuthenticatedAdmin,
    State(deps): State<AdminAccountsDeps>,
) -> ApiResult<Json<AdminListResponse>> {
    let admins = app::admin_accounts::list_admins(&deps, auth.admin_id()).await?;
    Ok(Json(AdminListResponse { admins }))
}

/// sd30-25〜26: 管理者詳細。
async fn admin_get_detail(
    auth: AuthenticatedAdmin,
    State(deps): State<AdminAccountsDeps>,
    Path(admin_id): Path<i64>,
) -> ApiResult<Json<AdminListItem>> {
    let item =
        app::admin_accounts::get_admin_detail(&deps, auth.admin_id(), AdminId(admin_id)).await?;
    Ok(Json(item))
}

#[derive(Deserialize)]
struct SuspendAdminRequestBody {
    reason: String,
}

#[derive(Serialize)]
struct CreatedPermissionRequestResponse {
    request_id: PermissionRequestId,
    request_status: PermissionRequestStatus,
}

/// sd30-14〜20: 管理者停止申請。
async fn admin_request_suspend(
    auth: AuthenticatedAdmin,
    State(deps): State<AdminAccountsDeps>,
    Path(admin_id): Path<i64>,
    Json(body): Json<SuspendAdminRequestBody>,
) -> ApiResult<(StatusCode, Json<CreatedPermissionRequestResponse>)> {
    let request_id = app::admin_accounts::request_suspend_admin(
        &deps,
        auth.admin_id(),
        AdminId(admin_id),
        &body.reason,
    )
    .await?;
    Ok((
        StatusCode::CREATED,
        Json(CreatedPermissionRequestResponse {
            request_id,
            request_status: PermissionRequestStatus::Pending,
        }),
    ))
}

#[derive(Deserialize)]
struct AddAdminRequestBody {
    name: String,
    email: String,
    reason: String,
}

/// sd31-5〜14: 管理者追加申請。
async fn admin_request_add(
    auth: AuthenticatedAdmin,
    State(deps): State<AdminAccountsDeps>,
    Json(body): Json<AddAdminRequestBody>,
) -> ApiResult<(StatusCode, Json<CreatedPermissionRequestResponse>)> {
    let request_id = app::admin_accounts::request_add_admin(
        &deps,
        auth.admin_id(),
        &body.name,
        &body.email,
        &body.reason,
    )
    .await?;
    Ok((
        StatusCode::CREATED,
        Json(CreatedPermissionRequestResponse {
            request_id,
            request_status: PermissionRequestStatus::Pending,
        }),
    ))
}

#[derive(Serialize)]
struct SuspendedUsersResponse {
    accounts: Vec<SuspendedUserAccount>,
}

/// sd32-2〜6: 停止済みアカウント一覧。
async fn admin_list_suspended_users(
    _auth: AuthenticatedAdmin,
    State(deps): State<AdminSuspendedUsersDeps>,
) -> ApiResult<Json<SuspendedUsersResponse>> {
    let accounts = app::admin_suspended_users::list_suspended_users(&deps).await?;
    Ok(Json(SuspendedUsersResponse { accounts }))
}

#[derive(Serialize)]
struct UnsuspendResponse {
    user_id: UserId,
    status: &'static str,
}

/// sd32-8〜14: 停止解除。
async fn admin_unsuspend_user(
    auth: AuthenticatedAdmin,
    State(deps): State<AdminSuspendedUsersDeps>,
    Path(user_id): Path<i64>,
) -> ApiResult<Json<UnsuspendResponse>> {
    let uid = UserId(user_id);
    app::admin_suspended_users::unsuspend_user(&deps, auth.admin_id(), uid).await?;
    Ok(Json(UnsuspendResponse { user_id: uid, status: "active" }))
}

#[derive(Deserialize)]
struct PermissionRequestsQuery {
    scope: Option<String>,
    status: Option<String>,
}

#[derive(Serialize)]
struct PermissionRequestsResponse {
    requests: Vec<PermissionRequestItem>,
}

/// sd33-2〜17: 権限申請一覧。
async fn admin_list_permission_requests(
    auth: AuthenticatedAdmin,
    State(deps): State<AdminPermissionRequestsDeps>,
    Query(query): Query<PermissionRequestsQuery>,
) -> ApiResult<Json<PermissionRequestsResponse>> {
    let scope = match query.scope.as_deref().unwrap_or("others") {
        "others" => RequestScope::Others,
        "mine" => RequestScope::Mine,
        other => {
            return Err(DomainError::Invalid(format!("scope が不正: {other}")).into());
        }
    };
    let status_filter = match query.status.as_deref().unwrap_or("all") {
        "all" => RequestStatusFilter::All,
        "pending" => RequestStatusFilter::Pending,
        "executed" => RequestStatusFilter::Executed,
        other => {
            return Err(DomainError::Invalid(format!("status が不正: {other}")).into());
        }
    };
    let requests =
        app::admin_permission_requests::list_requests(&deps, auth.admin_id(), scope, status_filter)
            .await?;
    Ok(Json(PermissionRequestsResponse { requests }))
}

/// sd33-19〜40: 権限申請の承認。
async fn admin_approve_permission_request(
    auth: AuthenticatedAdmin,
    State(deps): State<AdminPermissionRequestsDeps>,
    Path(request_id): Path<i64>,
) -> ApiResult<Json<ApproveOutcome>> {
    let outcome = app::admin_permission_requests::approve_request(
        &deps,
        auth.admin_id(),
        PermissionRequestId(request_id),
    )
    .await?;
    Ok(Json(outcome))
}

/// sd34-2〜5・sd35-2〜5: 自分の管理者プロフィール取得。
async fn admin_get_profile(
    auth: AuthenticatedAdmin,
    State(deps): State<AdminProfileDeps>,
) -> ApiResult<Json<AdminProfile>> {
    let profile = app::admin_profile::get_profile(&deps, auth.admin_id()).await?;
    Ok(Json(profile))
}

#[derive(Deserialize)]
struct UpdateAdminProfileRequest {
    image_url: Option<String>,
}

/// sd35-18〜25: 自分の管理者プロフィール画像 URL 更新・削除。
async fn admin_update_profile(
    auth: AuthenticatedAdmin,
    State(deps): State<AdminProfileDeps>,
    Json(body): Json<UpdateAdminProfileRequest>,
) -> ApiResult<Json<AdminProfile>> {
    let profile =
        app::admin_profile::update_profile_image(&deps, auth.admin_id(), body.image_url.as_deref())
            .await?;
    Ok(Json(profile))
}

// === 施設・学内マップ関連(sd13・sd14・sd37) =========================================

#[derive(Serialize)]
struct BuildingsResponse {
    buildings: Vec<Building>,
}

#[derive(Serialize)]
struct FloorsResponse {
    floors: Vec<i32>,
}

#[derive(Serialize)]
struct FacilitiesResponse {
    facilities: Vec<Facility>,
}

/// sd13-2〜5・sd14-2〜5: 建物一覧・位置。
async fn list_facility_buildings(
    auth: Authenticated,
    State(deps): State<CampusMapDeps>,
) -> ApiResult<Json<BuildingsResponse>> {
    let _ = require_user(auth)?;
    let buildings = app::campus_map::list_buildings(&deps).await?;
    Ok(Json(BuildingsResponse { buildings }))
}

/// sd13-8〜14: 建物の情報(階一覧・共有施設・混雑状況)。
async fn get_facility_building_info(
    auth: Authenticated,
    State(deps): State<CampusMapDeps>,
    Path(building_id): Path<i64>,
) -> ApiResult<Json<BuildingInfo>> {
    let user_id = require_user(auth)?;
    let info = app::campus_map::get_building_info(&deps, user_id, BuildingId(building_id)).await?;
    Ok(Json(info))
}

/// sd14-11〜14: 建物の階一覧。
async fn list_facility_floors(
    auth: Authenticated,
    State(deps): State<FacilityPostsDeps>,
    Path(building_id): Path<i64>,
) -> ApiResult<Json<FloorsResponse>> {
    let _ = require_user(auth)?;
    let floors = app::facility_posts::list_floors(&deps, BuildingId(building_id)).await?;
    Ok(Json(FloorsResponse { floors }))
}

/// C14(sd14): 階の部屋施設一覧(`facility_kind = 1`)。
async fn list_floor_facilities(
    auth: Authenticated,
    State(deps): State<FacilityPostsDeps>,
    Path((building_id, floor_number)): Path<(i64, i32)>,
) -> ApiResult<Json<FacilitiesResponse>> {
    let _ = require_user(auth)?;
    let facilities =
        app::facility_posts::list_floor_facilities(&deps, BuildingId(building_id), floor_number)
            .await?;
    Ok(Json(FacilitiesResponse { facilities }))
}

/// C14(sd14): 屋外の施設一覧。
async fn list_outdoor_facilities(
    auth: Authenticated,
    State(deps): State<FacilityPostsDeps>,
) -> ApiResult<Json<FacilitiesResponse>> {
    let _ = require_user(auth)?;
    let facilities = app::facility_posts::list_outdoor_facilities(&deps).await?;
    Ok(Json(FacilitiesResponse { facilities }))
}

/// sd13-29〜35: その階のイベント・施設利用予定一覧。
async fn get_floor_schedules(
    auth: Authenticated,
    State(deps): State<CampusMapDeps>,
    Path((building_id, floor_number)): Path<(i64, i32)>,
) -> ApiResult<Json<FloorScheduleResponse>> {
    let user_id = require_user(auth)?;
    let schedules =
        app::campus_map::get_floor_schedules(&deps, user_id, BuildingId(building_id), floor_number)
            .await?;
    Ok(Json(schedules))
}

/// C13(sd13・施設.md): 屋外のイベント・施設利用予定一覧。
async fn get_outdoor_schedules(
    auth: Authenticated,
    State(deps): State<CampusMapDeps>,
) -> ApiResult<Json<FloorScheduleResponse>> {
    let user_id = require_user(auth)?;
    let schedules = app::campus_map::get_outdoor_schedules(&deps, user_id).await?;
    Ok(Json(schedules))
}

#[derive(Deserialize)]
struct SelectCongestionRequest {
    level: i32,
}

/// sd13-17〜26: 共有施設の混雑状況を選択・上書きする。
async fn select_facility_congestion(
    auth: Authenticated,
    State(deps): State<CampusMapDeps>,
    Path(facility_id): Path<i64>,
    Json(body): Json<SelectCongestionRequest>,
) -> ApiResult<Json<CongestionSummary>> {
    let user_id = require_user(auth)?;
    let summary =
        app::campus_map::select_congestion(&deps, user_id, FacilityId(facility_id), body.level)
            .await?;
    Ok(Json(summary))
}

#[derive(Deserialize)]
struct CreateFacilityUsePlanRequest {
    facility_id: i64,
    starts_at: DateTime<Utc>,
    ends_at: DateTime<Utc>,
    comment: String,
}

/// sd14-18〜24: 施設利用予定を登録する。
async fn create_facility_use_plan(
    auth: Authenticated,
    State(deps): State<FacilityPostsDeps>,
    Json(body): Json<CreateFacilityUsePlanRequest>,
) -> ApiResult<(StatusCode, Json<FacilityUsePlanItem>)> {
    let user_id = require_user(auth)?;
    let created = app::facility_posts::create_use_plan(
        &deps,
        user_id,
        FacilityId(body.facility_id),
        body.starts_at,
        body.ends_at,
        &body.comment,
    )
    .await?;
    Ok((StatusCode::CREATED, Json(created)))
}

/// sd37-2〜5: 建物一覧・位置(管理者)。
async fn admin_list_facility_buildings(
    _auth: AuthenticatedAdmin,
    State(deps): State<AdminFacilitiesDeps>,
) -> ApiResult<Json<BuildingsResponse>> {
    let buildings = app::admin_facilities::list_buildings(&deps).await?;
    Ok(Json(BuildingsResponse { buildings }))
}

/// sd37-8〜18: 建物の施設状況(管理者)。
async fn admin_get_building_facility_status(
    _auth: AuthenticatedAdmin,
    State(deps): State<AdminFacilitiesDeps>,
    Path(building_id): Path<i64>,
) -> ApiResult<Json<AdminBuildingFacilityStatus>> {
    let status = app::admin_facilities::get_building_status(&deps, BuildingId(building_id)).await?;
    Ok(Json(status))
}

/// C40(sd37・施設.md): 屋外の施設状況(管理者)。
async fn admin_get_outdoor_facility_status(
    _auth: AuthenticatedAdmin,
    State(deps): State<AdminFacilitiesDeps>,
) -> ApiResult<Json<AdminOutdoorFacilityStatus>> {
    let status = app::admin_facilities::get_outdoor_status(&deps).await?;
    Ok(Json(status))
}

/// sd37-22〜38(混雑状況の削除): 混雑度状況の論理削除 + 管理者操作ログ(種別 13)。
async fn admin_delete_congestion_status(
    auth: AuthenticatedAdmin,
    State(deps): State<AdminFacilitiesDeps>,
    Path((facility_id, user_id)): Path<(i64, i64)>,
) -> ApiResult<Json<AdminDeleteFacilityPostOutcome>> {
    let outcome = app::admin_facilities::delete_congestion_status(
        &deps,
        auth.admin_id(),
        FacilityId(facility_id),
        UserId(user_id),
    )
    .await?;
    Ok(Json(outcome))
}

/// sd37-22〜38(施設利用予定の削除): 施設利用予定の論理削除 + 管理者操作ログ(種別 12)。
async fn admin_delete_facility_use_plan(
    auth: AuthenticatedAdmin,
    State(deps): State<AdminFacilitiesDeps>,
    Path(use_plan_id): Path<i64>,
) -> ApiResult<Json<AdminDeleteFacilityPostOutcome>> {
    let outcome = app::admin_facilities::delete_use_plan(
        &deps,
        auth.admin_id(),
        FacilityUsePlanId(use_plan_id),
    )
    .await?;
    Ok(Json(outcome))
}
