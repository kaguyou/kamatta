//! ルータ一覧。入力 JSON → domain の型、app の結果 → JSON だけを書く(業務ルールは置かない)。
use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path, Query, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::IntoResponse;
use axum::routing::{delete, get, patch, post, put};
use axum::{Json, Router};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::app;
use crate::app::admin_accounts::AdminAccountsDeps;
use crate::app::admin_auth::AdminAuthDeps;
use crate::app::admin_browsing::AdminBrowsingDeps;
use crate::app::admin_events::AdminEventsDeps;
use crate::app::admin_facilities::AdminFacilitiesDeps;
use crate::app::admin_logs::AdminLogsDeps;
use crate::app::admin_permission_requests::{
    AdminPermissionRequestsDeps, RequestScope, RequestStatusFilter,
};
use crate::app::admin_profile::AdminProfileDeps;
use crate::app::admin_reports::AdminReportsDeps;
use crate::app::admin_suspended_users::AdminSuspendedUsersDeps;
use crate::app::auth::AuthDeps;
use crate::app::calendar::CalendarDeps;
use crate::app::campus_map::CampusMapDeps;
use crate::app::dm::{DmDeps, SendDmCommand};
use crate::app::events::{CreateEventCommand, EventsDeps, UpdateEventCommand};
use crate::app::facility_posts::FacilityPostsDeps;
use crate::app::posts::{CreatePostCommand, PostsDeps, SaveDraftCommand};
use crate::app::register::RegisterDeps;
use crate::app::schedule_editor::{ScheduleEditorDeps, UpsertScheduleCommand};
use crate::app::search::{SearchCommand, SearchDeps};
use crate::app::settings::SettingsDeps;
use crate::app::social::{CreateReportCommand, SocialDeps, UpdateProfileCommand};
use crate::domain::admin::{AdminListItem, AdminLoginOutcome, AdminProfile};
use crate::domain::admin_browsing::{
    AdminPostDetailOutcome, AdminPostItem, AdminSearchUserItem, AdminTimelineOutcome,
};
use crate::domain::admin_event::{
    AdminEventCalendarOutcome, AdminEventDetail, AdminEventId, AdminEventListItem,
    AdminEventStatusFilter,
};
use crate::domain::admin_operation_log::AdminOperationLogEntry;
use crate::domain::auth::{
    LoginOutcome, RegisterCheckOutcome, RegisterChoice, RegisterOutcome, SessionCheckOutcome,
};
use crate::domain::auto_login_token::{AdminId, Principal};
use crate::domain::calendar::{
    AllCalendarResponse, DeleteScheduleOutcome, PersonalCalendarResponse, ScheduleId,
    UserScheduleItem,
};
use crate::domain::department::{DepartmentId, DepartmentOptions};
use crate::domain::dm::{
    DirectMessageRoomId, DmMessageItem, DmMessagesOutcome, DmRoomListOutcome, NewDmMedia,
    OpenDmRoomOutcome,
};
use crate::domain::error::DomainError;
use crate::domain::event::{
    DayBeforeRemindersOutcome, DeleteEventOutcome, DeleteEventQuestionOutcome,
    EventAnnouncementItem, EventCancelParticipationOutcome, EventCountOutcome, EventDetail,
    EventFilter, EventId, EventJoinOutcome, EventLikeToggleOutcome, EventListOutcome,
    EventQuestionId, EventQuestionItem, EventQuestionReplyItem, EventShareToggleOutcome, EventSort,
    EventVenueType, EventVisibility,
};
use crate::domain::facility::{
    AdminBuildingFacilityStatus, AdminDeleteFacilityPostOutcome, AdminOutdoorFacilityStatus,
    Building, BuildingId, BuildingInfo, CongestionSummary, Facility, FacilityId, FacilityUsePlanId,
    FacilityUsePlanItem, FloorScheduleResponse,
};
use crate::domain::health::Health;
use crate::domain::media::{IssuedUploadUrl, MAX_VIDEO_BYTES, MediaKind, UploadFileSpec};
use crate::domain::permission_request::{
    ApproveOutcome, PermissionRequestId, PermissionRequestItem, PermissionRequestStatus,
};
use crate::domain::post::{
    DeletePostOutcome, DraftItem, FollowingTimelineOutcome, LikeToggleOutcome, NewPostMedia,
    PollVoteOutcome, PostCountOutcome, PostDetailOutcome, PostFilter, PostId, PostItem,
    PostVisibility, ShareToggleOutcome, TimelineOutcome, TimelineTab,
};
use crate::domain::report::{
    ReportActionOutcome, ReportDetail, ReportId, ReportListOutcome, ReportStatusFilter,
    ReportTargetType, ResolveReportAction, SuspendUserFromReportOutcome,
};
use crate::domain::search::{SearchDiscoverOutcome, SearchOutcome, SearchTab};
use crate::domain::settings::{
    DeleteAccountOutcome, LogoutOutcome, NotificationKindUpdated, NotifyOnUpdated, UserSettings,
};
use crate::domain::social::{
    CreateReportOutcome, EditableProfile, FollowFilter, FollowListOutcome, FollowTab,
    FollowToggleOutcome, NotificationFilter, NotificationListOutcome, OtherUserProfileOutcome,
    OwnProfileOutcome, PinPostOutcome, ReportTargetPreview, SharedPostsOutcome,
    UserNotificationToggleOutcome, UserProfileDetail,
};
use crate::domain::user::{SuspendedUserAccount, UserId};
use crate::domain::user_operation_log::UserOperationLogEntry;
use crate::entry::auth::{Authenticated, AuthenticatedAdmin, extract_bearer};
use crate::entry::error::{ApiError, ApiResult};
use crate::entry::state::{AppState, DevMediaStorage};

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
        .route("/admin/profile/media/upload-url", post(admin_issue_profile_image_upload_url))
        // --- 投稿機能(sd03・sd04・sd05・sd10・sd39・sd41) ---
        .route("/departments", get(list_department_options))
        .route("/posts", get(list_timeline).post(create_post))
        .route("/posts/following", get(list_following_timeline))
        .route("/posts/count", get(count_posts))
        .route("/posts/drafts", get(list_drafts).post(save_draft))
        .route("/posts/media/upload-urls", post(issue_upload_urls))
        .route("/posts/{post_id}", get(get_post_detail).patch(edit_post).delete(delete_post))
        .route("/posts/{post_id}/comments", post(create_comment))
        .route("/posts/{post_id}/like", post(toggle_like))
        .route("/posts/{post_id}/share", post(toggle_share))
        .route("/posts/{post_id}/poll/vote", post(vote_poll))
        // --- 開発専用ローカルメディア保存ルート(本番では 404: ADR-0069) ---
        .route(
            "/dev/media/upload/{token}",
            put(dev_media_upload).layer(DefaultBodyLimit::max(MAX_VIDEO_BYTES as usize + 1024)),
        )
        .route("/dev/media/files/{token}", get(dev_media_download))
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
        // --- 交流機能(sd19・20・21・22・16・06) ---
        .route("/profile/me", get(get_own_profile).patch(update_profile))
        .route("/profile/me/shares", get(list_own_shared_posts))
        .route("/profile/me/edit", get(get_editable_profile))
        .route("/profile/me/media/upload-url", post(issue_profile_image_upload_url))
        .route("/posts/{post_id}/pin", post(toggle_pin_post))
        .route("/users/{user_id}/follows", get(list_follows))
        .route("/users/{user_id}/profile", get(get_user_profile))
        .route("/users/{user_id}/follow", post(toggle_follow))
        .route("/users/{user_id}/notification", post(toggle_user_notification))
        .route("/notifications", get(list_notifications))
        .route("/reports/target", get(get_report_target))
        .route("/reports", post(create_report))
        // --- 検索・DM 関連(sd15・sd17・sd18) ---
        .route("/search/discover", get(search_discover))
        .route("/search", get(search_execute))
        .route("/dm/rooms", get(dm_list_rooms).post(dm_open_room))
        .route("/dm/rooms/{room_id}/messages", get(dm_list_messages).post(dm_send_message))
        .route("/dm/media/upload-urls", post(dm_issue_upload_urls))
        // --- イベント機能(sd07・sd08・sd09・sd40・sd42・sd19/sd22 イベントタブ) ---
        .route("/profile/me/events", get(list_own_events))
        .route("/users/{user_id}/events", get(list_user_events))
        .route("/events", get(list_events).post(create_event))
        .route("/events/count", get(count_events))
        .route("/events/cover/upload-url", post(issue_event_cover_upload_url))
        .route("/events/{event_id}", get(get_event_detail).put(update_event).delete(delete_event))
        .route("/events/{event_id}/cancel", post(cancel_event))
        .route("/events/{event_id}/like", post(toggle_event_like))
        .route("/events/{event_id}/share", post(toggle_event_share))
        .route("/events/{event_id}/participations", post(join_event))
        .route("/events/{event_id}/participations/me", delete(cancel_event_participation))
        .route("/events/{event_id}/announcements", post(create_event_announcement))
        .route("/events/{event_id}/questions", post(create_event_question))
        .route(
            "/events/{event_id}/questions/{question_id}/replies",
            post(create_event_question_reply),
        )
        .route("/events/{event_id}/questions/{question_id}", delete(delete_event_question))
        .route("/internal/jobs/events/day-before-reminders", post(run_day_before_reminders))
        // --- 管理の通報と閲覧(sd25〜28・sd36・sd38) ---
        .route("/admin/reports", get(admin_list_reports))
        .route("/admin/reports/{report_id}", get(admin_get_report_detail))
        .route("/admin/reports/{report_id}/close", post(admin_close_report))
        .route("/admin/reports/{report_id}/resolve", post(admin_resolve_report))
        .route("/admin/reports/{report_id}/suspend-user", post(admin_suspend_user_from_report))
        .route("/admin/search/users", get(admin_search_users))
        .route("/admin/search/posts", get(admin_search_posts))
        .route("/admin/posts", get(admin_list_timeline))
        .route("/admin/posts/{post_id}", get(admin_get_post_detail))
        .route("/admin/events", get(admin_list_events))
        .route("/admin/events/calendar", get(admin_list_event_calendar))
        .route("/admin/events/{event_id}", get(admin_get_event_detail))
        // --- カレンダー・予定関連(sd11・sd12) ---
        .route("/calendar/personal", get(get_personal_calendar))
        .route("/calendar/all", get(get_all_calendar))
        .route("/calendar/schedules", post(create_schedule))
        .route(
            "/calendar/schedules/{schedule_id}",
            get(get_schedule).put(update_schedule).delete(delete_schedule),
        )
        .with_state(state)
}

/// イベント機能と認証だけで組み立てるルータ(イベントの統合テスト用)。
pub fn events_router(
    auth: AuthDeps,
    events: EventsDeps,
    dev_media_storage: DevMediaStorage,
) -> Router {
    #[derive(Clone)]
    struct EventsTestState {
        auth: AuthDeps,
        events: EventsDeps,
        dev_media_storage: DevMediaStorage,
    }
    impl axum::extract::FromRef<EventsTestState> for AuthDeps {
        fn from_ref(s: &EventsTestState) -> Self {
            s.auth.clone()
        }
    }
    impl axum::extract::FromRef<EventsTestState> for EventsDeps {
        fn from_ref(s: &EventsTestState) -> Self {
            s.events.clone()
        }
    }
    impl axum::extract::FromRef<EventsTestState> for DevMediaStorage {
        fn from_ref(s: &EventsTestState) -> Self {
            s.dev_media_storage.clone()
        }
    }
    Router::new()
        .route("/profile/me/events", get(list_own_events))
        .route("/users/{user_id}/events", get(list_user_events))
        .route("/events", get(list_events).post(create_event))
        .route("/events/count", get(count_events))
        .route("/events/cover/upload-url", post(issue_event_cover_upload_url))
        .route("/events/{event_id}", get(get_event_detail).put(update_event).delete(delete_event))
        .route("/events/{event_id}/cancel", post(cancel_event))
        .route("/events/{event_id}/like", post(toggle_event_like))
        .route("/events/{event_id}/share", post(toggle_event_share))
        .route("/events/{event_id}/participations", post(join_event))
        .route("/events/{event_id}/participations/me", delete(cancel_event_participation))
        .route("/events/{event_id}/announcements", post(create_event_announcement))
        .route("/events/{event_id}/questions", post(create_event_question))
        .route(
            "/events/{event_id}/questions/{question_id}/replies",
            post(create_event_question_reply),
        )
        .route("/events/{event_id}/questions/{question_id}", delete(delete_event_question))
        .route("/internal/jobs/events/day-before-reminders", post(run_day_before_reminders))
        .route(
            "/dev/media/upload/{token}",
            put(dev_media_upload).layer(DefaultBodyLimit::max(MAX_VIDEO_BYTES as usize + 1024)),
        )
        .route("/dev/media/files/{token}", get(dev_media_download))
        .with_state(EventsTestState { auth, events, dev_media_storage })
}

/// 投稿機能と認証だけで組み立てるルータ(投稿の統合テスト用)。
pub fn posts_router(
    auth: AuthDeps,
    posts: PostsDeps,
    dev_media_storage: DevMediaStorage,
) -> Router {
    #[derive(Clone)]
    struct PostsTestState {
        auth: AuthDeps,
        posts: PostsDeps,
        dev_media_storage: DevMediaStorage,
    }
    impl axum::extract::FromRef<PostsTestState> for AuthDeps {
        fn from_ref(s: &PostsTestState) -> Self {
            s.auth.clone()
        }
    }
    impl axum::extract::FromRef<PostsTestState> for PostsDeps {
        fn from_ref(s: &PostsTestState) -> Self {
            s.posts.clone()
        }
    }
    impl axum::extract::FromRef<PostsTestState> for DevMediaStorage {
        fn from_ref(s: &PostsTestState) -> Self {
            s.dev_media_storage.clone()
        }
    }
    Router::new()
        .route("/departments", get(list_department_options))
        .route("/posts", get(list_timeline).post(create_post))
        .route("/posts/following", get(list_following_timeline))
        .route("/posts/count", get(count_posts))
        .route("/posts/drafts", get(list_drafts).post(save_draft))
        .route("/posts/media/upload-urls", post(issue_upload_urls))
        .route("/posts/{post_id}", get(get_post_detail).delete(delete_post))
        .route("/posts/{post_id}/comments", post(create_comment))
        .route("/posts/{post_id}/like", post(toggle_like))
        .route("/posts/{post_id}/share", post(toggle_share))
        .route("/posts/{post_id}/poll/vote", post(vote_poll))
        .route(
            "/dev/media/upload/{token}",
            put(dev_media_upload).layer(DefaultBodyLimit::max(MAX_VIDEO_BYTES as usize + 1024)),
        )
        .route("/dev/media/files/{token}", get(dev_media_download))
        .with_state(PostsTestState { auth, posts, dev_media_storage })
}

/// 認証の依存だけで組み立てるルータ(sd01 の統合テスト用)。
pub fn router_with_deps(deps: AuthDeps) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/auth/login", post(login))
        .route("/auth/session", get(session))
        .with_state(deps)
}

/// 管理の通報と閲覧(sd25〜28・sd36・sd38)と sd41 投稿削除をまとめて検証する統合テスト用ルータ。
pub fn admin_reports_router(
    auth: AuthDeps,
    posts: PostsDeps,
    admin_reports: AdminReportsDeps,
    admin_browsing: AdminBrowsingDeps,
    admin_events: AdminEventsDeps,
) -> Router {
    #[derive(Clone)]
    struct AdminReportsTestState {
        auth: AuthDeps,
        posts: PostsDeps,
        admin_reports: AdminReportsDeps,
        admin_browsing: AdminBrowsingDeps,
        admin_events: AdminEventsDeps,
    }
    impl axum::extract::FromRef<AdminReportsTestState> for AuthDeps {
        fn from_ref(s: &AdminReportsTestState) -> Self {
            s.auth.clone()
        }
    }
    impl axum::extract::FromRef<AdminReportsTestState> for PostsDeps {
        fn from_ref(s: &AdminReportsTestState) -> Self {
            s.posts.clone()
        }
    }
    impl axum::extract::FromRef<AdminReportsTestState> for AdminReportsDeps {
        fn from_ref(s: &AdminReportsTestState) -> Self {
            s.admin_reports.clone()
        }
    }
    impl axum::extract::FromRef<AdminReportsTestState> for AdminBrowsingDeps {
        fn from_ref(s: &AdminReportsTestState) -> Self {
            s.admin_browsing.clone()
        }
    }
    impl axum::extract::FromRef<AdminReportsTestState> for AdminEventsDeps {
        fn from_ref(s: &AdminReportsTestState) -> Self {
            s.admin_events.clone()
        }
    }
    Router::new()
        .route("/posts/{post_id}", delete(delete_post))
        .route("/admin/reports", get(admin_list_reports))
        .route("/admin/reports/{report_id}", get(admin_get_report_detail))
        .route("/admin/reports/{report_id}/close", post(admin_close_report))
        .route("/admin/reports/{report_id}/resolve", post(admin_resolve_report))
        .route("/admin/reports/{report_id}/suspend-user", post(admin_suspend_user_from_report))
        .route("/admin/search/users", get(admin_search_users))
        .route("/admin/search/posts", get(admin_search_posts))
        .route("/admin/posts", get(admin_list_timeline))
        .route("/admin/posts/{post_id}", get(admin_get_post_detail))
        .route("/admin/events", get(admin_list_events))
        .route("/admin/events/calendar", get(admin_list_event_calendar))
        .route("/admin/events/{event_id}", get(admin_get_event_detail))
        .with_state(AdminReportsTestState {
            auth,
            posts,
            admin_reports,
            admin_browsing,
            admin_events,
        })
}

/// カレンダー・予定機能と認証だけで組み立てるルータ(sd11・sd12 の統合テスト用)。
pub fn calendar_router(
    auth: AuthDeps,
    calendar: CalendarDeps,
    schedule_editor: ScheduleEditorDeps,
) -> Router {
    #[derive(Clone)]
    struct CalendarTestState {
        auth: AuthDeps,
        calendar: CalendarDeps,
        schedule_editor: ScheduleEditorDeps,
    }
    impl axum::extract::FromRef<CalendarTestState> for AuthDeps {
        fn from_ref(s: &CalendarTestState) -> Self {
            s.auth.clone()
        }
    }
    impl axum::extract::FromRef<CalendarTestState> for CalendarDeps {
        fn from_ref(s: &CalendarTestState) -> Self {
            s.calendar.clone()
        }
    }
    impl axum::extract::FromRef<CalendarTestState> for ScheduleEditorDeps {
        fn from_ref(s: &CalendarTestState) -> Self {
            s.schedule_editor.clone()
        }
    }
    Router::new()
        .route("/calendar/personal", get(get_personal_calendar))
        .route("/calendar/all", get(get_all_calendar))
        .route("/calendar/schedules", post(create_schedule))
        .route(
            "/calendar/schedules/{schedule_id}",
            get(get_schedule).put(update_schedule).delete(delete_schedule),
        )
        .with_state(CalendarTestState { auth, calendar, schedule_editor })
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

/// sd35-14〜16: 自分の管理者プロフィール画像の一時アップロード URL を発行する(JPG/PNG・5 MB 以下)。
async fn admin_issue_profile_image_upload_url(
    auth: AuthenticatedAdmin,
    State(deps): State<AdminProfileDeps>,
    Json(req): Json<UploadFileSpec>,
) -> ApiResult<Json<IssuedUploadUrl>> {
    let issued =
        app::admin_profile::issue_profile_image_upload_url(&deps, auth.admin_id(), &req).await?;
    Ok(Json(issued))
}

#[derive(Deserialize)]
struct UpdateAdminProfileRequest {
    image_url: Option<String>,
}

/// sd35-18〜25: 自分の管理者プロフィール画像更新・削除。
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

// === 投稿機能(sd03・sd04・sd05・sd10・sd39・sd41) ========================================

/// sd04・sd10: 公開先・絞り込み用のカレッジ・学科・学年一覧を取得する。
async fn list_department_options(
    auth: Authenticated,
    State(deps): State<PostsDeps>,
) -> ApiResult<Json<DepartmentOptions>> {
    let _user_id = require_user(auth)?;
    Ok(Json(app::posts::list_department_options(&deps).await?))
}

#[derive(Deserialize)]
struct TimelineQuery {
    college: Option<String>,
    department_id: Option<i64>,
    grade: Option<i32>,
    limit: Option<i64>,
    offset: Option<i64>,
}

/// sd03-2〜9: 全体タイムラインを取得する。
async fn list_timeline(
    auth: Authenticated,
    State(deps): State<PostsDeps>,
    Query(q): Query<TimelineQuery>,
) -> ApiResult<Json<TimelineOutcome>> {
    let user_id = require_user(auth)?;
    let filter = PostFilter::normalized(q.college.as_deref(), q.department_id, q.grade)?;
    Ok(Json(app::posts::list_timeline(&deps, user_id, filter, q.limit, q.offset).await?))
}

/// sd03-13〜20: フォロー中タイムラインを取得する。
async fn list_following_timeline(
    auth: Authenticated,
    State(deps): State<PostsDeps>,
    Query(q): Query<TimelineQuery>,
) -> ApiResult<Json<FollowingTimelineOutcome>> {
    let user_id = require_user(auth)?;
    let filter = PostFilter::normalized(q.college.as_deref(), q.department_id, q.grade)?;
    Ok(Json(app::posts::list_following_timeline(&deps, user_id, filter, q.limit, q.offset).await?))
}

#[derive(Deserialize)]
struct PostCountQuery {
    tab: Option<String>,
    college: Option<String>,
    department_id: Option<i64>,
    grade: Option<i32>,
}

/// sd10-8〜11: 絞り込み条件に該当する投稿件数を取得する。
async fn count_posts(
    auth: Authenticated,
    State(deps): State<PostsDeps>,
    Query(q): Query<PostCountQuery>,
) -> ApiResult<Json<PostCountOutcome>> {
    let user_id = require_user(auth)?;
    let tab = match q.tab.as_deref().unwrap_or("all") {
        "all" => TimelineTab::All,
        "following" => TimelineTab::Following,
        other => return Err(DomainError::Invalid(format!("tab が不正: {other}")).into()),
    };
    let filter = PostFilter::normalized(q.college.as_deref(), q.department_id, q.grade)?;
    Ok(Json(app::posts::count_posts(&deps, user_id, tab, filter).await?))
}

#[derive(Serialize)]
struct DraftListResponse {
    drafts: Vec<DraftItem>,
}

/// sd04-8〜14: 自分の下書き一覧を取得する。
async fn list_drafts(
    auth: Authenticated,
    State(deps): State<PostsDeps>,
) -> ApiResult<Json<DraftListResponse>> {
    let user_id = require_user(auth)?;
    let drafts = app::posts::list_drafts(&deps, user_id).await?;
    Ok(Json(DraftListResponse { drafts }))
}

#[derive(Deserialize)]
struct SaveDraftRequest {
    draft_id: Option<PostId>,
    #[serde(default)]
    body: String,
    visibility: PostVisibility,
    #[serde(default)]
    department_ids: Vec<DepartmentId>,
    place: Option<String>,
    #[serde(default)]
    poll_options: Vec<String>,
}

/// sd04-56〜62: 下書きを保存する。
async fn save_draft(
    auth: Authenticated,
    State(deps): State<PostsDeps>,
    Json(req): Json<SaveDraftRequest>,
) -> ApiResult<(StatusCode, Json<DraftItem>)> {
    let user_id = require_user(auth)?;
    let saved = app::posts::save_draft(
        &deps,
        user_id,
        SaveDraftCommand {
            draft_id: req.draft_id,
            body: req.body,
            visibility: req.visibility,
            department_ids: req.department_ids,
            place: req.place,
            poll_options: req.poll_options,
        },
    )
    .await?;
    Ok((StatusCode::CREATED, Json(saved)))
}

#[derive(Deserialize)]
struct UploadUrlsRequest {
    file_kind: MediaKind,
    files: Vec<UploadFileSpec>,
}

#[derive(Serialize)]
struct UploadUrlsResponse {
    uploads: Vec<IssuedUploadUrl>,
}

/// sd04-20〜22: 写真・動画の一時アップロード URL を発行する(ADR-0016)。
async fn issue_upload_urls(
    auth: Authenticated,
    State(deps): State<PostsDeps>,
    Json(req): Json<UploadUrlsRequest>,
) -> ApiResult<Json<UploadUrlsResponse>> {
    let user_id = require_user(auth)?;
    let uploads = app::posts::issue_upload_urls(&deps, user_id, req.file_kind, &req.files).await?;
    Ok(Json(UploadUrlsResponse { uploads }))
}

#[derive(Deserialize)]
struct PostMediaRequest {
    file_kind: MediaKind,
    storage_paths: Vec<String>,
}

#[derive(Deserialize)]
struct CreatePostRequest {
    draft_id: Option<PostId>,
    body: String,
    visibility: PostVisibility,
    #[serde(default)]
    department_ids: Vec<DepartmentId>,
    place: Option<String>,
    media: Option<PostMediaRequest>,
    #[serde(default)]
    poll_options: Vec<String>,
}

/// sd04-24〜49: 投稿を公開する(新規投稿・下書き公開)。
async fn create_post(
    auth: Authenticated,
    State(deps): State<PostsDeps>,
    Json(req): Json<CreatePostRequest>,
) -> ApiResult<(StatusCode, Json<PostItem>)> {
    let user_id = require_user(auth)?;
    let post = app::posts::create_post(
        &deps,
        user_id,
        CreatePostCommand {
            draft_id: req.draft_id,
            body: req.body,
            visibility: req.visibility,
            department_ids: req.department_ids,
            place: req.place,
            media: req
                .media
                .map(|m| NewPostMedia { file_kind: m.file_kind, storage_paths: m.storage_paths }),
            poll_options: req.poll_options,
        },
    )
    .await?;
    Ok((StatusCode::CREATED, Json(post)))
}

/// sd05-2〜10: 投稿詳細とコメント一覧を取得する。
async fn get_post_detail(
    auth: Authenticated,
    State(deps): State<PostsDeps>,
    Path(post_id): Path<i64>,
) -> ApiResult<Json<PostDetailOutcome>> {
    let user_id = require_user(auth)?;
    Ok(Json(app::posts::get_post_detail(&deps, user_id, PostId(post_id)).await?))
}

#[derive(Deserialize)]
struct CreateCommentRequest {
    body: String,
}

/// sd05-12〜22: コメントを登録する。
async fn create_comment(
    auth: Authenticated,
    State(deps): State<PostsDeps>,
    Path(post_id): Path<i64>,
    Json(req): Json<CreateCommentRequest>,
) -> ApiResult<(StatusCode, Json<PostItem>)> {
    let user_id = require_user(auth)?;
    let comment = app::posts::create_comment(&deps, user_id, PostId(post_id), &req.body).await?;
    Ok((StatusCode::CREATED, Json(comment)))
}

/// sd39-2〜17: いいねを切り替える。
async fn toggle_like(
    auth: Authenticated,
    State(deps): State<PostsDeps>,
    Path(post_id): Path<i64>,
) -> ApiResult<Json<LikeToggleOutcome>> {
    let user_id = require_user(auth)?;
    Ok(Json(app::posts::toggle_like(&deps, user_id, PostId(post_id)).await?))
}

/// sd39-19〜34: 共有を切り替える。
async fn toggle_share(
    auth: Authenticated,
    State(deps): State<PostsDeps>,
    Path(post_id): Path<i64>,
) -> ApiResult<Json<ShareToggleOutcome>> {
    let user_id = require_user(auth)?;
    Ok(Json(app::posts::toggle_share(&deps, user_id, PostId(post_id)).await?))
}

#[derive(Deserialize)]
struct PollVoteRequest {
    sort_order: i32,
}

/// sd39-36〜46: アンケートに投票する。
async fn vote_poll(
    auth: Authenticated,
    State(deps): State<PostsDeps>,
    Path(post_id): Path<i64>,
    Json(req): Json<PollVoteRequest>,
) -> ApiResult<Json<PollVoteOutcome>> {
    let user_id = require_user(auth)?;
    Ok(Json(app::posts::vote_poll(&deps, user_id, PostId(post_id), req.sort_order).await?))
}

/// sd41-4〜25: 投稿を論理削除する(本人または管理者)。
async fn delete_post(
    auth: Authenticated,
    State(deps): State<PostsDeps>,
    Path(post_id): Path<i64>,
) -> ApiResult<Json<DeletePostOutcome>> {
    Ok(Json(app::posts::delete_post(&deps, auth.principal(), PostId(post_id)).await?))
}

#[derive(Serialize)]
struct DevMediaUploadedResponse {
    status: &'static str,
}

/// 開発時(`KAMATTA_DEV_AUTH=1` かつ Supabase 未設定)専用の署名トークン付きアップロード先(ADR-0069)。
async fn dev_media_upload(
    State(dev_storage): State<DevMediaStorage>,
    Path(token): Path<String>,
    body: Bytes,
) -> ApiResult<Json<DevMediaUploadedResponse>> {
    let storage = dev_storage.0.ok_or(DomainError::NotFound)?;
    storage.accept_upload(&token, &body).await?;
    Ok(Json(DevMediaUploadedResponse { status: "uploaded" }))
}

/// 開発時専用の署名トークン付き閲覧先(ADR-0069)。
async fn dev_media_download(
    State(dev_storage): State<DevMediaStorage>,
    Path(token): Path<String>,
) -> ApiResult<impl IntoResponse> {
    let storage = dev_storage.0.ok_or(DomainError::NotFound)?;
    let (content_type, bytes) = storage.read_download(&token).await?;
    Ok(([(header::CONTENT_TYPE, content_type)], bytes))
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

// --- 検索・DM 関連(sd15・sd17・sd18) -----------------------------------------

/// 検索・DM と認証だけで組み立てるルータ(sd15・sd17・sd18 の統合テスト用)。
pub fn search_dm_router(
    auth: AuthDeps,
    search: SearchDeps,
    dm: DmDeps,
    dev_media_storage: DevMediaStorage,
) -> Router {
    #[derive(Clone)]
    struct SearchDmTestState {
        auth: AuthDeps,
        search: SearchDeps,
        dm: DmDeps,
        dev_media_storage: DevMediaStorage,
    }
    impl axum::extract::FromRef<SearchDmTestState> for AuthDeps {
        fn from_ref(s: &SearchDmTestState) -> Self {
            s.auth.clone()
        }
    }
    impl axum::extract::FromRef<SearchDmTestState> for SearchDeps {
        fn from_ref(s: &SearchDmTestState) -> Self {
            s.search.clone()
        }
    }
    impl axum::extract::FromRef<SearchDmTestState> for DmDeps {
        fn from_ref(s: &SearchDmTestState) -> Self {
            s.dm.clone()
        }
    }
    impl axum::extract::FromRef<SearchDmTestState> for DevMediaStorage {
        fn from_ref(s: &SearchDmTestState) -> Self {
            s.dev_media_storage.clone()
        }
    }
    Router::new()
        .route("/search/discover", get(search_discover))
        .route("/search", get(search_execute))
        .route("/dm/rooms", get(dm_list_rooms).post(dm_open_room))
        .route("/dm/rooms/{room_id}/messages", get(dm_list_messages).post(dm_send_message))
        .route("/dm/media/upload-urls", post(dm_issue_upload_urls))
        .route(
            "/dev/media/upload/{token}",
            put(dev_media_upload).layer(DefaultBodyLimit::max(MAX_VIDEO_BYTES as usize + 1024)),
        )
        .route("/dev/media/files/{token}", get(dev_media_download))
        .with_state(SearchDmTestState { auth, search, dm, dev_media_storage })
}

/// sd15-2〜15: 検索前の情報(最近の検索・話題・次の予定)を取得する。
async fn search_discover(
    auth: Authenticated,
    State(deps): State<SearchDeps>,
) -> ApiResult<Json<SearchDiscoverOutcome>> {
    let user_id = require_user(auth)?;
    Ok(Json(app::search::get_discover(&deps, user_id).await?))
}

#[derive(Deserialize)]
struct SearchQueryParams {
    q: String,
    tab: Option<String>,
    college: Option<String>,
    department_id: Option<i64>,
    grade: Option<i32>,
    record_history: Option<bool>,
    limit: Option<i64>,
    offset: Option<i64>,
}

/// sd15-16〜40: キーワード検索(投稿・施設・ユーザー・イベント)と検索履歴の登録。
async fn search_execute(
    auth: Authenticated,
    State(deps): State<SearchDeps>,
    Query(query): Query<SearchQueryParams>,
) -> ApiResult<Json<SearchOutcome>> {
    let user_id = require_user(auth)?;
    let tab = SearchTab::parse(query.tab.as_deref())?;
    let filter =
        PostFilter::normalized(query.college.as_deref(), query.department_id, query.grade)?;
    let out = app::search::search(
        &deps,
        user_id,
        SearchCommand {
            query: query.q,
            tab,
            filter,
            record_history: query.record_history.unwrap_or(true),
            limit: query.limit,
            offset: query.offset,
        },
    )
    .await?;
    Ok(Json(out))
}

/// sd17-2〜9: DM ルーム一覧と未読件数を取得する。
async fn dm_list_rooms(
    auth: Authenticated,
    State(deps): State<DmDeps>,
) -> ApiResult<Json<DmRoomListOutcome>> {
    let user_id = require_user(auth)?;
    Ok(Json(app::dm::list_rooms(&deps, user_id).await?))
}

#[derive(Deserialize)]
struct OpenDmRoomRequest {
    partner_user_id: i64,
}

/// sd18-1〜5: 相手ユーザーとの DM ルームを開く(初めての相手なら作成する)。
async fn dm_open_room(
    auth: Authenticated,
    State(deps): State<DmDeps>,
    Json(body): Json<OpenDmRoomRequest>,
) -> ApiResult<(StatusCode, Json<OpenDmRoomOutcome>)> {
    let user_id = require_user(auth)?;
    if body.partner_user_id <= 0 {
        return Err(DomainError::Invalid("partner_user_id は 1 以上にする".into()).into());
    }
    let out = app::dm::open_room(&deps, user_id, UserId(body.partner_user_id)).await?;
    let status = if out.created { StatusCode::CREATED } else { StatusCode::OK };
    Ok((status, Json(out)))
}

#[derive(Deserialize)]
struct DmMessagesQuery {
    after_id: Option<i64>,
    before_id: Option<i64>,
    limit: Option<i64>,
}

/// sd18-2・6〜12: DM トークのメッセージ一覧を取得し、初期取得・新着ポーリング時は相手の未読を既読にする。
async fn dm_list_messages(
    auth: Authenticated,
    State(deps): State<DmDeps>,
    Path(room_id): Path<i64>,
    Query(query): Query<DmMessagesQuery>,
) -> ApiResult<Json<DmMessagesOutcome>> {
    let user_id = require_user(auth)?;
    if room_id <= 0 {
        return Err(DomainError::NotFound.into());
    }
    let out = app::dm::list_messages(
        &deps,
        user_id,
        DirectMessageRoomId(room_id),
        query.after_id,
        query.before_id,
        query.limit,
    )
    .await?;
    Ok(Json(out))
}

#[derive(Deserialize)]
struct DmUploadUrlsRequest {
    file_kind: MediaKind,
    files: Vec<UploadFileSpec>,
}

#[derive(Serialize)]
struct DmUploadUrlsResponse {
    uploads: Vec<IssuedUploadUrl>,
}

/// sd18-16〜18: DM 添付の写真・動画の一時アップロード URL を発行する。
async fn dm_issue_upload_urls(
    auth: Authenticated,
    State(deps): State<DmDeps>,
    Json(body): Json<DmUploadUrlsRequest>,
) -> ApiResult<Json<DmUploadUrlsResponse>> {
    let user_id = require_user(auth)?;
    let uploads = app::dm::issue_upload_urls(&deps, user_id, body.file_kind, &body.files).await?;
    Ok(Json(DmUploadUrlsResponse { uploads }))
}

#[derive(Deserialize)]
struct DmMediaInput {
    file_kind: MediaKind,
    storage_paths: Vec<String>,
}

#[derive(Deserialize)]
struct SendDmRequest {
    body: Option<String>,
    media: Option<DmMediaInput>,
}

/// sd18-20〜31: DM を送信する。
async fn dm_send_message(
    auth: Authenticated,
    State(deps): State<DmDeps>,
    Path(room_id): Path<i64>,
    Json(body): Json<SendDmRequest>,
) -> ApiResult<(StatusCode, Json<DmMessageItem>)> {
    let user_id = require_user(auth)?;
    if room_id <= 0 {
        return Err(DomainError::NotFound.into());
    }
    let sent = app::dm::send_message(
        &deps,
        user_id,
        DirectMessageRoomId(room_id),
        SendDmCommand {
            body: body.body,
            media: body
                .media
                .map(|m| NewDmMedia { file_kind: m.file_kind, storage_paths: m.storage_paths }),
        },
    )
    .await?;
    Ok((StatusCode::CREATED, Json(sent)))
}

// === 管理の通報と閲覧(sd25〜28・sd36・sd38) ========================================

#[derive(Deserialize)]
struct AdminReportsQuery {
    status: Option<String>,
}

/// sd25-2〜12: 通報一覧とダッシュボード件数。既定は図(sd25-3・12)どおり未対応の通報だけ。
async fn admin_list_reports(
    _auth: AuthenticatedAdmin,
    State(deps): State<AdminReportsDeps>,
    Query(query): Query<AdminReportsQuery>,
) -> ApiResult<Json<ReportListOutcome>> {
    let status = match query.status.as_deref().unwrap_or("pending") {
        "all" => ReportStatusFilter::All,
        "pending" => ReportStatusFilter::Pending,
        "resolved" => ReportStatusFilter::Resolved,
        other => return Err(DomainError::Invalid(format!("status が不正: {other}")).into()),
    };
    let outcome = app::admin_reports::list_reports(&deps, status).await?;
    Ok(Json(outcome))
}

/// sd26-2〜15: 通報詳細。
async fn admin_get_report_detail(
    _auth: AuthenticatedAdmin,
    State(deps): State<AdminReportsDeps>,
    Path(report_id): Path<i64>,
) -> ApiResult<Json<ReportDetail>> {
    let detail = app::admin_reports::get_report_detail(&deps, ReportId(report_id)).await?;
    Ok(Json(detail))
}

/// sd26-39〜46: 問題なしとして通報を閉じる(管理者操作ログ種別 9 を同一 Tx で記録)。
async fn admin_close_report(
    auth: AuthenticatedAdmin,
    State(deps): State<AdminReportsDeps>,
    Path(report_id): Path<i64>,
) -> ApiResult<Json<ReportActionOutcome>> {
    let outcome =
        app::admin_reports::close_report(&deps, auth.admin_id(), ReportId(report_id)).await?;
    Ok(Json(outcome))
}

#[derive(Deserialize)]
struct ResolveReportRequest {
    action: ResolveReportAction,
}

/// sd26-16〜25: sd41(投稿削除)または sd40(イベント削除)の後、通報を対応済みにする。
async fn admin_resolve_report(
    _auth: AuthenticatedAdmin,
    State(deps): State<AdminReportsDeps>,
    Path(report_id): Path<i64>,
    Json(body): Json<ResolveReportRequest>,
) -> ApiResult<Json<ReportActionOutcome>> {
    let outcome =
        app::admin_reports::resolve_report(&deps, ReportId(report_id), body.action).await?;
    Ok(Json(outcome))
}

#[derive(Deserialize)]
struct SuspendUserFromReportRequest {
    reason: String,
}

/// sd26-27〜37: 通報対象のアカウントを利用停止にする(トークン失効・通報更新・ログ種別 7 を同一 Tx)。
async fn admin_suspend_user_from_report(
    auth: AuthenticatedAdmin,
    State(deps): State<AdminReportsDeps>,
    Path(report_id): Path<i64>,
    Json(body): Json<SuspendUserFromReportRequest>,
) -> ApiResult<Json<SuspendUserFromReportOutcome>> {
    let outcome = app::admin_reports::suspend_user_from_report(
        &deps,
        auth.admin_id(),
        ReportId(report_id),
        &body.reason,
    )
    .await?;
    Ok(Json(outcome))
}

#[derive(Deserialize)]
struct AdminSearchQuery {
    q: Option<String>,
    limit: Option<i64>,
    offset: Option<i64>,
}

#[derive(Serialize)]
struct AdminSearchUsersResponse {
    users: Vec<AdminSearchUserItem>,
}

/// sd27-4〜7: ユーザー検索(管理者)。
async fn admin_search_users(
    _auth: AuthenticatedAdmin,
    State(deps): State<AdminBrowsingDeps>,
    Query(query): Query<AdminSearchQuery>,
) -> ApiResult<Json<AdminSearchUsersResponse>> {
    let raw = query.q.as_deref().unwrap_or("");
    let users = app::admin_browsing::search_users(&deps, raw, query.limit, query.offset).await?;
    Ok(Json(AdminSearchUsersResponse { users }))
}

#[derive(Serialize)]
struct AdminSearchPostsResponse {
    posts: Vec<AdminPostItem>,
}

/// sd27-4・8〜10: 投稿検索(管理者)。
async fn admin_search_posts(
    _auth: AuthenticatedAdmin,
    State(deps): State<AdminBrowsingDeps>,
    Query(query): Query<AdminSearchQuery>,
) -> ApiResult<Json<AdminSearchPostsResponse>> {
    let raw = query.q.as_deref().unwrap_or("");
    let posts = app::admin_browsing::search_posts(&deps, raw, query.limit, query.offset).await?;
    Ok(Json(AdminSearchPostsResponse { posts }))
}

#[derive(Deserialize)]
struct AdminTimelineQuery {
    limit: Option<i64>,
    offset: Option<i64>,
}

/// sd28-2〜5: タイムライン(管理者・全投稿を新しい順・ページング)。
async fn admin_list_timeline(
    _auth: AuthenticatedAdmin,
    State(deps): State<AdminBrowsingDeps>,
    Query(query): Query<AdminTimelineQuery>,
) -> ApiResult<Json<AdminTimelineOutcome>> {
    let outcome = app::admin_browsing::list_timeline(&deps, query.limit, query.offset).await?;
    Ok(Json(outcome))
}

/// sd27-13〜14・sd28: 投稿詳細(管理者)。
async fn admin_get_post_detail(
    _auth: AuthenticatedAdmin,
    State(deps): State<AdminBrowsingDeps>,
    Path(post_id): Path<i64>,
) -> ApiResult<Json<AdminPostDetailOutcome>> {
    let outcome = app::admin_browsing::get_post_detail(&deps, PostId(post_id)).await?;
    Ok(Json(outcome))
}

#[derive(Deserialize)]
struct AdminEventsQuery {
    q: Option<String>,
    status: Option<String>,
}

#[derive(Serialize)]
struct AdminEventsResponse {
    events: Vec<AdminEventListItem>,
}

/// sd36-2〜24: イベント一覧(管理者)。
async fn admin_list_events(
    _auth: AuthenticatedAdmin,
    State(deps): State<AdminEventsDeps>,
    Query(query): Query<AdminEventsQuery>,
) -> ApiResult<Json<AdminEventsResponse>> {
    let status = match query.status.as_deref().unwrap_or("all") {
        "all" => AdminEventStatusFilter::All,
        "upcoming" => AdminEventStatusFilter::Upcoming,
        "canceled" => AdminEventStatusFilter::Canceled,
        "ended" => AdminEventStatusFilter::Ended,
        "reported" => AdminEventStatusFilter::Reported,
        other => return Err(DomainError::Invalid(format!("status が不正: {other}")).into()),
    };
    let events = app::admin_events::list_events(&deps, query.q.as_deref(), status).await?;
    Ok(Json(AdminEventsResponse { events }))
}

#[derive(Deserialize)]
struct AdminEventCalendarQuery {
    year: Option<i32>,
    month: Option<u32>,
}

/// sd38-2〜18: イベントカレンダー(管理者)。
async fn admin_list_event_calendar(
    _auth: AuthenticatedAdmin,
    State(deps): State<AdminEventsDeps>,
    Query(query): Query<AdminEventCalendarQuery>,
) -> ApiResult<Json<AdminEventCalendarOutcome>> {
    let outcome = app::admin_events::list_calendar_events(&deps, query.year, query.month).await?;
    Ok(Json(outcome))
}

/// sd36-25〜26・sd38-21〜22: イベント詳細(管理者)。
async fn admin_get_event_detail(
    _auth: AuthenticatedAdmin,
    State(deps): State<AdminEventsDeps>,
    Path(event_id): Path<i64>,
) -> ApiResult<Json<AdminEventDetail>> {
    let detail = app::admin_events::get_event_detail(&deps, AdminEventId(event_id)).await?;
    Ok(Json(detail))
}

// === イベント機能ハンドラ(sd07・sd08・sd09・sd40・sd42) =================================

#[derive(Deserialize)]
struct EventListQuery {
    sort: Option<EventSort>,
    participating: Option<bool>,
    college: Option<String>,
    department_id: Option<i64>,
    grade: Option<i32>,
    limit: Option<i64>,
    offset: Option<i64>,
}

/// sd07: 公開範囲内のイベント一覧を取得する。
async fn list_events(
    auth: Authenticated,
    State(deps): State<EventsDeps>,
    Query(query): Query<EventListQuery>,
) -> ApiResult<Json<EventListOutcome>> {
    let user_id = require_user(auth)?;
    let filter =
        EventFilter::normalized(query.college.as_deref(), query.department_id, query.grade)?;
    let outcome = app::events::list_events(
        &deps,
        user_id,
        filter,
        query.sort.unwrap_or_default(),
        query.participating.unwrap_or(false),
        query.limit,
        query.offset,
    )
    .await?;
    Ok(Json(outcome))
}

#[derive(Deserialize)]
struct EventCountQuery {
    participating: Option<bool>,
    college: Option<String>,
    department_id: Option<i64>,
    grade: Option<i32>,
}

/// sd10-8・12〜14: 絞り込み条件に該当する公開範囲内のイベント件数を取得する。
async fn count_events(
    auth: Authenticated,
    State(deps): State<EventsDeps>,
    Query(query): Query<EventCountQuery>,
) -> ApiResult<Json<EventCountOutcome>> {
    let user_id = require_user(auth)?;
    let filter =
        EventFilter::normalized(query.college.as_deref(), query.department_id, query.grade)?;
    let outcome =
        app::events::count_events(&deps, user_id, filter, query.participating.unwrap_or(false))
            .await?;
    Ok(Json(outcome))
}

#[derive(Deserialize)]
struct UserEventsQuery {
    limit: Option<i64>,
    offset: Option<i64>,
}

/// sd19-10〜18: 自分のプロフィールのイベントタブ(主催・参加中のイベント一覧)を取得する。
async fn list_own_events(
    auth: Authenticated,
    State(deps): State<EventsDeps>,
    Query(query): Query<UserEventsQuery>,
) -> ApiResult<Json<EventListOutcome>> {
    let user_id = require_user(auth)?;
    let outcome = app::events::list_own_events(&deps, user_id, query.limit, query.offset).await?;
    Ok(Json(outcome))
}

/// sd22-20〜25: 指定ユーザーのイベントタブ(公開範囲内の主催・参加中イベント一覧)を取得する。
async fn list_user_events(
    auth: Authenticated,
    State(deps): State<EventsDeps>,
    Path(target_user_id): Path<i64>,
    Query(query): Query<UserEventsQuery>,
) -> ApiResult<Json<EventListOutcome>> {
    let viewer_id = require_user(auth)?;
    let outcome = app::events::list_user_events(
        &deps,
        viewer_id,
        UserId(target_user_id),
        query.limit,
        query.offset,
    )
    .await?;
    Ok(Json(outcome))
}

/// sd09-29〜31: イベントのカバー画像一時アップロード URL を発行する。
async fn issue_event_cover_upload_url(
    auth: Authenticated,
    State(deps): State<EventsDeps>,
    Json(body): Json<UploadFileSpec>,
) -> ApiResult<Json<IssuedUploadUrl>> {
    let user_id = require_user(auth)?;
    let issued = app::events::issue_cover_upload_url(&deps, user_id, &body).await?;
    Ok(Json(issued))
}

#[derive(Deserialize)]
struct CreateEventRequest {
    title: String,
    organizer_display_name: Option<String>,
    cover_image_path: Option<String>,
    starts_at: DateTime<Utc>,
    ends_at: DateTime<Utc>,
    doors_open_at: Option<DateTime<Utc>>,
    venue_type: EventVenueType,
    facility_id: Option<i64>,
    place: Option<String>,
    visibility: EventVisibility,
    #[serde(default)]
    department_ids: Vec<i64>,
    has_capacity: bool,
    capacity: Option<i32>,
    entry_deadline: Option<DateTime<Utc>>,
    description: Option<String>,
}

/// sd09-33〜47: イベントを新規投稿する。
async fn create_event(
    auth: Authenticated,
    State(deps): State<EventsDeps>,
    Json(body): Json<CreateEventRequest>,
) -> ApiResult<(StatusCode, Json<EventDetail>)> {
    let user_id = require_user(auth)?;
    let cmd = CreateEventCommand {
        title: body.title,
        organizer_display_name: body.organizer_display_name,
        cover_image_path: body.cover_image_path,
        starts_at: body.starts_at,
        ends_at: body.ends_at,
        doors_open_at: body.doors_open_at,
        venue_type: body.venue_type,
        facility_id: body.facility_id.map(FacilityId),
        place: body.place,
        visibility: body.visibility,
        department_ids: body.department_ids.into_iter().map(DepartmentId).collect(),
        has_capacity: body.has_capacity,
        capacity: body.capacity,
        entry_deadline: body.entry_deadline,
        description: body.description,
    };
    let created = app::events::create_event(&deps, user_id, cmd).await?;
    Ok((StatusCode::CREATED, Json(created)))
}

/// sd08-2〜25: イベント詳細を取得する。
async fn get_event_detail(
    auth: Authenticated,
    State(deps): State<EventsDeps>,
    Path(event_id): Path<i64>,
) -> ApiResult<Json<EventDetail>> {
    let user_id = require_user(auth)?;
    let detail = app::events::get_event_detail(&deps, user_id, EventId(event_id)).await?;
    Ok(Json(detail))
}

#[derive(Deserialize)]
struct UpdateEventRequest {
    title: String,
    organizer_display_name: Option<String>,
    cover_image_path: Option<String>,
    #[serde(default)]
    clear_cover_image: bool,
    starts_at: DateTime<Utc>,
    ends_at: DateTime<Utc>,
    doors_open_at: Option<DateTime<Utc>>,
    venue_type: EventVenueType,
    facility_id: Option<i64>,
    place: Option<String>,
    visibility: EventVisibility,
    #[serde(default)]
    department_ids: Vec<i64>,
    capacity: Option<i32>,
    entry_deadline: Option<DateTime<Utc>>,
    description: Option<String>,
}

/// sd09-48〜64: イベントを編集更新する。
async fn update_event(
    auth: Authenticated,
    State(deps): State<EventsDeps>,
    Path(event_id): Path<i64>,
    Json(body): Json<UpdateEventRequest>,
) -> ApiResult<Json<EventDetail>> {
    let user_id = require_user(auth)?;
    let cmd = UpdateEventCommand {
        title: body.title,
        organizer_display_name: body.organizer_display_name,
        cover_image_path: body.cover_image_path,
        clear_cover_image: body.clear_cover_image,
        starts_at: body.starts_at,
        ends_at: body.ends_at,
        doors_open_at: body.doors_open_at,
        venue_type: body.venue_type,
        facility_id: body.facility_id.map(FacilityId),
        place: body.place,
        visibility: body.visibility,
        department_ids: body.department_ids.into_iter().map(DepartmentId).collect(),
        capacity: body.capacity,
        entry_deadline: body.entry_deadline,
        description: body.description,
    };
    let updated = app::events::update_event(&deps, user_id, EventId(event_id), cmd).await?;
    Ok(Json(updated))
}

/// sd40: イベントを論理削除する(主催者または管理者)。
async fn delete_event(
    auth: Authenticated,
    State(deps): State<EventsDeps>,
    Path(event_id): Path<i64>,
) -> ApiResult<Json<DeleteEventOutcome>> {
    let outcome = app::events::delete_event(&deps, auth.principal(), EventId(event_id)).await?;
    Ok(Json(outcome))
}

#[derive(Deserialize)]
struct CancelEventRequest {
    cancel_reason: String,
}

/// sd08-148〜164: 主催者がイベントを中止にする。
async fn cancel_event(
    auth: Authenticated,
    State(deps): State<EventsDeps>,
    Path(event_id): Path<i64>,
    Json(body): Json<CancelEventRequest>,
) -> ApiResult<Json<EventDetail>> {
    let user_id = require_user(auth)?;
    let detail =
        app::events::cancel_event(&deps, user_id, EventId(event_id), &body.cancel_reason).await?;
    Ok(Json(detail))
}

/// sd07-41〜56: イベントへのいいねを切り替える。
async fn toggle_event_like(
    auth: Authenticated,
    State(deps): State<EventsDeps>,
    Path(event_id): Path<i64>,
) -> ApiResult<Json<EventLikeToggleOutcome>> {
    let user_id = require_user(auth)?;
    let outcome = app::events::toggle_like(&deps, user_id, EventId(event_id)).await?;
    Ok(Json(outcome))
}

/// sd07-58〜73: イベントの共有を切り替える。
async fn toggle_event_share(
    auth: Authenticated,
    State(deps): State<EventsDeps>,
    Path(event_id): Path<i64>,
) -> ApiResult<Json<EventShareToggleOutcome>> {
    let user_id = require_user(auth)?;
    let outcome = app::events::toggle_share(&deps, user_id, EventId(event_id)).await?;
    Ok(Json(outcome))
}

/// sd08-27〜51: イベントへ参加登録する。
async fn join_event(
    auth: Authenticated,
    State(deps): State<EventsDeps>,
    Path(event_id): Path<i64>,
) -> ApiResult<Json<EventJoinOutcome>> {
    let user_id = require_user(auth)?;
    let outcome = app::events::join_event(&deps, user_id, EventId(event_id)).await?;
    Ok(Json(outcome))
}

/// sd08-55〜65: イベント参加を取り消す。
async fn cancel_event_participation(
    auth: Authenticated,
    State(deps): State<EventsDeps>,
    Path(event_id): Path<i64>,
) -> ApiResult<Json<EventCancelParticipationOutcome>> {
    let user_id = require_user(auth)?;
    let outcome = app::events::cancel_participation(&deps, user_id, EventId(event_id)).await?;
    Ok(Json(outcome))
}

#[derive(Deserialize)]
struct TextBodyRequest {
    body: String,
}

/// sd08-67〜85: イベントお知らせを投稿する。
async fn create_event_announcement(
    auth: Authenticated,
    State(deps): State<EventsDeps>,
    Path(event_id): Path<i64>,
    Json(body): Json<TextBodyRequest>,
) -> ApiResult<(StatusCode, Json<EventAnnouncementItem>)> {
    let user_id = require_user(auth)?;
    let created =
        app::events::create_announcement(&deps, user_id, EventId(event_id), &body.body).await?;
    Ok((StatusCode::CREATED, Json(created)))
}

/// sd08-89〜105: イベントへ質問を投稿する。
async fn create_event_question(
    auth: Authenticated,
    State(deps): State<EventsDeps>,
    Path(event_id): Path<i64>,
    Json(body): Json<TextBodyRequest>,
) -> ApiResult<(StatusCode, Json<EventQuestionItem>)> {
    let user_id = require_user(auth)?;
    let created =
        app::events::create_question(&deps, user_id, EventId(event_id), &body.body).await?;
    Ok((StatusCode::CREATED, Json(created)))
}

/// sd08-107〜125: イベント質問へ返信を投稿する。
async fn create_event_question_reply(
    auth: Authenticated,
    State(deps): State<EventsDeps>,
    Path((event_id, question_id)): Path<(i64, i64)>,
    Json(body): Json<TextBodyRequest>,
) -> ApiResult<(StatusCode, Json<EventQuestionReplyItem>)> {
    let user_id = require_user(auth)?;
    let created = app::events::create_question_reply(
        &deps,
        user_id,
        EventId(event_id),
        EventQuestionId(question_id),
        &body.body,
    )
    .await?;
    Ok((StatusCode::CREATED, Json(created)))
}

/// sd08-131〜138: 質問・回答を論理削除する。
async fn delete_event_question(
    auth: Authenticated,
    State(deps): State<EventsDeps>,
    Path((event_id, question_id)): Path<(i64, i64)>,
) -> ApiResult<Json<DeleteEventQuestionOutcome>> {
    let user_id = require_user(auth)?;
    let outcome = app::events::delete_question(
        &deps,
        user_id,
        EventId(event_id),
        EventQuestionId(question_id),
    )
    .await?;
    Ok(Json(outcome))
}

/// sd42: 翌日開催イベントの前日のお知らせを定期実行する(`X-Scheduler-Secret` 必須: ADR-0081)。
async fn run_day_before_reminders(
    State(deps): State<EventsDeps>,
    headers: HeaderMap,
) -> ApiResult<Json<DayBeforeRemindersOutcome>> {
    let provided = headers.get("x-scheduler-secret").and_then(|v| v.to_str().ok());
    let outcome = app::events::send_day_before_reminders(&deps, provided).await?;
    Ok(Json(outcome))
}

// === カレンダー・予定関連(sd11・sd12) ================================================

#[derive(Deserialize)]
struct CalendarPeriodQuery {
    from: Option<String>,
    to: Option<String>,
}

fn parse_period_query(q: &CalendarPeriodQuery) -> Result<(DateTime<Utc>, DateTime<Utc>), ApiError> {
    let raw_from = q
        .from
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| DomainError::Invalid("from は必須".to_string()))?;
    let raw_to =
        q.to.as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| DomainError::Invalid("to は必須".to_string()))?;
    let from = DateTime::parse_from_rfc3339(raw_from)
        .map_err(|_| DomainError::Invalid("from の日時形式が不正".to_string()))?
        .with_timezone(&Utc);
    let to = DateTime::parse_from_rfc3339(raw_to)
        .map_err(|_| DomainError::Invalid("to の日時形式が不正".to_string()))?
        .with_timezone(&Utc);
    Ok((from, to))
}

/// sd11-2〜12・23〜30: 個人カレンダー(自分の予定 + 参加中イベント)を取得する。
async fn get_personal_calendar(
    auth: Authenticated,
    State(deps): State<CalendarDeps>,
    Query(q): Query<CalendarPeriodQuery>,
) -> ApiResult<Json<PersonalCalendarResponse>> {
    let user_id = require_user(auth)?;
    let (from, to) = parse_period_query(&q)?;
    let res = app::calendar::get_personal_calendar(&deps, user_id, from, to).await?;
    Ok(Json(res))
}

/// sd11-14〜18・23〜30: 全体カレンダー(公開範囲内のイベント)を取得する。
async fn get_all_calendar(
    auth: Authenticated,
    State(deps): State<CalendarDeps>,
    Query(q): Query<CalendarPeriodQuery>,
) -> ApiResult<Json<AllCalendarResponse>> {
    let user_id = require_user(auth)?;
    let (from, to) = parse_period_query(&q)?;
    let res = app::calendar::get_all_calendar(&deps, user_id, from, to).await?;
    Ok(Json(res))
}

/// sd12-2〜5: 編集対象の個人予定を取得する(本人のみ)。
async fn get_schedule(
    auth: Authenticated,
    State(deps): State<ScheduleEditorDeps>,
    Path(schedule_id): Path<i64>,
) -> ApiResult<Json<UserScheduleItem>> {
    let user_id = require_user(auth)?;
    let item = app::schedule_editor::get_schedule(&deps, user_id, ScheduleId(schedule_id)).await?;
    Ok(Json(item))
}

#[derive(Deserialize)]
struct UpsertScheduleRequest {
    title: String,
    category: i32,
    starts_at: DateTime<Utc>,
    ends_at: DateTime<Utc>,
    all_day: bool,
    place: Option<String>,
    memo: Option<String>,
}

impl From<UpsertScheduleRequest> for UpsertScheduleCommand {
    fn from(r: UpsertScheduleRequest) -> Self {
        Self {
            title: r.title,
            category: r.category,
            starts_at: r.starts_at,
            ends_at: r.ends_at,
            all_day: r.all_day,
            place: r.place,
            memo: r.memo,
        }
    }
}

/// sd12-15〜19・23〜25: 個人予定を新規追加する。
async fn create_schedule(
    auth: Authenticated,
    State(deps): State<ScheduleEditorDeps>,
    Json(body): Json<UpsertScheduleRequest>,
) -> ApiResult<(StatusCode, Json<UserScheduleItem>)> {
    let user_id = require_user(auth)?;
    let created = app::schedule_editor::create_schedule(&deps, user_id, body.into()).await?;
    Ok((StatusCode::CREATED, Json(created)))
}

/// sd12-15〜16・20〜25: 個人予定を更新する(本人のみ)。
async fn update_schedule(
    auth: Authenticated,
    State(deps): State<ScheduleEditorDeps>,
    Path(schedule_id): Path<i64>,
    Json(body): Json<UpsertScheduleRequest>,
) -> ApiResult<Json<UserScheduleItem>> {
    let user_id = require_user(auth)?;
    let updated =
        app::schedule_editor::update_schedule(&deps, user_id, ScheduleId(schedule_id), body.into())
            .await?;
    Ok(Json(updated))
}

/// sd11-43〜49: 個人予定を削除する(本人のみ)。
async fn delete_schedule(
    auth: Authenticated,
    State(deps): State<CalendarDeps>,
    Path(schedule_id): Path<i64>,
) -> ApiResult<Json<DeleteScheduleOutcome>> {
    let user_id = require_user(auth)?;
    let out = app::calendar::delete_schedule(&deps, user_id, ScheduleId(schedule_id)).await?;
    Ok(Json(out))
}

/// 交流機能と認証だけで組み立てるルータ(交流の統合テスト用)。
pub fn social_router(
    auth: AuthDeps,
    social: SocialDeps,
    dev_media_storage: DevMediaStorage,
) -> Router {
    #[derive(Clone)]
    struct SocialTestState {
        auth: AuthDeps,
        social: SocialDeps,
        dev_media_storage: DevMediaStorage,
    }
    impl axum::extract::FromRef<SocialTestState> for AuthDeps {
        fn from_ref(s: &SocialTestState) -> Self {
            s.auth.clone()
        }
    }
    impl axum::extract::FromRef<SocialTestState> for SocialDeps {
        fn from_ref(s: &SocialTestState) -> Self {
            s.social.clone()
        }
    }
    impl axum::extract::FromRef<SocialTestState> for DevMediaStorage {
        fn from_ref(s: &SocialTestState) -> Self {
            s.dev_media_storage.clone()
        }
    }
    Router::new()
        .route("/profile/me", get(get_own_profile).patch(update_profile))
        .route("/profile/me/shares", get(list_own_shared_posts))
        .route("/profile/me/edit", get(get_editable_profile))
        .route("/profile/me/media/upload-url", post(issue_profile_image_upload_url))
        .route("/posts/{post_id}", patch(edit_post))
        .route("/posts/{post_id}/pin", post(toggle_pin_post))
        .route("/users/{user_id}/follows", get(list_follows))
        .route("/users/{user_id}/profile", get(get_user_profile))
        .route("/users/{user_id}/follow", post(toggle_follow))
        .route("/users/{user_id}/notification", post(toggle_user_notification))
        .route("/notifications", get(list_notifications))
        .route("/reports/target", get(get_report_target))
        .route("/reports", post(create_report))
        .route(
            "/dev/media/upload/{token}",
            put(dev_media_upload).layer(DefaultBodyLimit::max(MAX_VIDEO_BYTES as usize + 1024)),
        )
        .route("/dev/media/files/{token}", get(dev_media_download))
        .with_state(SocialTestState { auth, social, dev_media_storage })
}

#[derive(Deserialize)]
struct PageQuery {
    limit: Option<i64>,
    offset: Option<i64>,
}

/// sd19-2〜9: 自分のプロフィールと自分の投稿一覧。
async fn get_own_profile(
    auth: Authenticated,
    State(deps): State<SocialDeps>,
    Query(q): Query<PageQuery>,
) -> ApiResult<Json<OwnProfileOutcome>> {
    let user_id = require_user(auth)?;
    Ok(Json(app::social::get_own_profile(&deps, user_id, q.limit, q.offset).await?))
}

/// sd19-19〜24: 自分が共有した投稿一覧。
async fn list_own_shared_posts(
    auth: Authenticated,
    State(deps): State<SocialDeps>,
    Query(q): Query<PageQuery>,
) -> ApiResult<Json<SharedPostsOutcome>> {
    let user_id = require_user(auth)?;
    Ok(Json(app::social::list_own_shared_posts(&deps, user_id, q.limit, q.offset).await?))
}

#[derive(Deserialize)]
struct EditPostRequest {
    body: String,
}

/// sd19-28〜35: 自分の公開済み投稿本文を編集する。
async fn edit_post(
    auth: Authenticated,
    State(deps): State<SocialDeps>,
    Path(post_id): Path<i64>,
    Json(req): Json<EditPostRequest>,
) -> ApiResult<Json<PostItem>> {
    let user_id = require_user(auth)?;
    Ok(Json(app::social::edit_post(&deps, user_id, PostId(post_id), &req.body).await?))
}

/// sd19-37〜41: 自分のトップレベル投稿の固定状態を切り替える。
async fn toggle_pin_post(
    auth: Authenticated,
    State(deps): State<SocialDeps>,
    Path(post_id): Path<i64>,
) -> ApiResult<Json<PinPostOutcome>> {
    let user_id = require_user(auth)?;
    Ok(Json(app::social::toggle_pin_post(&deps, user_id, PostId(post_id)).await?))
}

/// sd20-2〜8: プロフィール編集画面の初期情報を取得する。
async fn get_editable_profile(
    auth: Authenticated,
    State(deps): State<SocialDeps>,
) -> ApiResult<Json<EditableProfile>> {
    let user_id = require_user(auth)?;
    Ok(Json(app::social::get_editable_profile(&deps, user_id).await?))
}

/// sd20-16〜18: プロフィール画像の一時アップロード URL を発行する。
async fn issue_profile_image_upload_url(
    auth: Authenticated,
    State(deps): State<SocialDeps>,
    Json(req): Json<UploadFileSpec>,
) -> ApiResult<Json<IssuedUploadUrl>> {
    let user_id = require_user(auth)?;
    Ok(Json(app::social::issue_profile_image_upload_url(&deps, user_id, &req).await?))
}

#[derive(Deserialize)]
struct UpdateProfileRequest {
    display_name: String,
    grade: Option<i32>,
    bio: Option<String>,
    icon_url: Option<String>,
    header_url: Option<String>,
}

/// sd20-20〜27: プロフィールを更新する。
async fn update_profile(
    auth: Authenticated,
    State(deps): State<SocialDeps>,
    Json(req): Json<UpdateProfileRequest>,
) -> ApiResult<Json<UserProfileDetail>> {
    let user_id = require_user(auth)?;
    let updated = app::social::update_profile(
        &deps,
        user_id,
        UpdateProfileCommand {
            display_name: req.display_name,
            grade: req.grade,
            bio: req.bio,
            icon_url: req.icon_url,
            header_url: req.header_url,
        },
    )
    .await?;
    Ok(Json(updated))
}

#[derive(Deserialize)]
struct FollowListQuery {
    tab: Option<String>,
    q: Option<String>,
    college: Option<String>,
    department_id: Option<i64>,
    grade: Option<i32>,
    limit: Option<i64>,
    offset: Option<i64>,
}

/// sd21-2〜27: 指定ユーザーのフォロー中・フォロワー一覧を取得する。
async fn list_follows(
    auth: Authenticated,
    State(deps): State<SocialDeps>,
    Path(user_id): Path<i64>,
    Query(q): Query<FollowListQuery>,
) -> ApiResult<Json<FollowListOutcome>> {
    let viewer_id = require_user(auth)?;
    let tab = match q.tab.as_deref().unwrap_or("following") {
        "following" => FollowTab::Following,
        "followers" => FollowTab::Followers,
        other => return Err(DomainError::Invalid(format!("tab が不正: {other}")).into()),
    };
    let filter =
        FollowFilter::normalized(q.q.as_deref(), q.college.as_deref(), q.department_id, q.grade)?;
    Ok(Json(
        app::social::list_follows(
            &deps,
            viewer_id,
            UserId(user_id),
            tab,
            filter,
            q.limit,
            q.offset,
        )
        .await?,
    ))
}

/// sd22-2〜19: 他ユーザーのプロフィールと公開範囲内投稿一覧を取得する。
async fn get_user_profile(
    auth: Authenticated,
    State(deps): State<SocialDeps>,
    Path(user_id): Path<i64>,
    Query(q): Query<PageQuery>,
) -> ApiResult<Json<OtherUserProfileOutcome>> {
    let viewer_id = require_user(auth)?;
    Ok(Json(
        app::social::get_user_profile(&deps, viewer_id, UserId(user_id), q.limit, q.offset).await?,
    ))
}

/// sd21-31〜46・sd22-27〜42: フォローを切り替える。
async fn toggle_follow(
    auth: Authenticated,
    State(deps): State<SocialDeps>,
    Path(user_id): Path<i64>,
) -> ApiResult<Json<FollowToggleOutcome>> {
    let viewer_id = require_user(auth)?;
    Ok(Json(app::social::toggle_follow(&deps, viewer_id, UserId(user_id)).await?))
}

/// sd22-44〜53: 相手別通知(ベル)を切り替える。
async fn toggle_user_notification(
    auth: Authenticated,
    State(deps): State<SocialDeps>,
    Path(user_id): Path<i64>,
) -> ApiResult<Json<UserNotificationToggleOutcome>> {
    let viewer_id = require_user(auth)?;
    Ok(Json(app::social::toggle_user_notification(&deps, viewer_id, UserId(user_id)).await?))
}

#[derive(Deserialize)]
struct NotificationQuery {
    filter: Option<String>,
    limit: Option<i64>,
    offset: Option<i64>,
}

/// sd16-2〜10: 自分宛ての通知一覧を取得し既読化する。
async fn list_notifications(
    auth: Authenticated,
    State(deps): State<SocialDeps>,
    Query(q): Query<NotificationQuery>,
) -> ApiResult<Json<NotificationListOutcome>> {
    let user_id = require_user(auth)?;
    let filter = match q.filter.as_deref().unwrap_or("all") {
        "all" => NotificationFilter::All,
        "posts" => NotificationFilter::Posts,
        "events" => NotificationFilter::Events,
        other => return Err(DomainError::Invalid(format!("filter が不正: {other}")).into()),
    };
    Ok(Json(app::social::list_notifications(&deps, user_id, filter, q.limit, q.offset).await?))
}

#[derive(Deserialize)]
struct ReportTargetQuery {
    target_type: String,
    target_id: i64,
}

/// sd06-2〜15: 通報対象の要約を取得する。
async fn get_report_target(
    auth: Authenticated,
    State(deps): State<SocialDeps>,
    Query(q): Query<ReportTargetQuery>,
) -> ApiResult<Json<ReportTargetPreview>> {
    let viewer_id = require_user(auth)?;
    let target_type = ReportTargetType::parse(&q.target_type)?;
    Ok(Json(app::social::get_report_target(&deps, viewer_id, target_type, q.target_id).await?))
}

#[derive(Deserialize)]
struct CreateReportRequest {
    target_type: ReportTargetType,
    target_id: i64,
    reason: i32,
    detail: Option<String>,
}

/// sd06-20〜28: 通報を登録する。
async fn create_report(
    auth: Authenticated,
    State(deps): State<SocialDeps>,
    Json(req): Json<CreateReportRequest>,
) -> ApiResult<(StatusCode, Json<CreateReportOutcome>)> {
    let reporter_id = require_user(auth)?;
    let outcome = app::social::create_report(
        &deps,
        reporter_id,
        CreateReportCommand {
            target_type: req.target_type,
            target_id: req.target_id,
            reason: req.reason,
            detail: req.detail,
        },
    )
    .await?;
    Ok((StatusCode::CREATED, Json(outcome)))
}
