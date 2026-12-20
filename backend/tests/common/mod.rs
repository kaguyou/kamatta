//! 複数の統合テストから共有する未接続のスタブ依存(他機能の統合テストが `AppState` を組み立てる用)。
use std::collections::HashMap;
use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use kamatta_backend::app::admin_browsing::AdminBrowsingDeps;
use kamatta_backend::app::admin_events::AdminEventsDeps;
use kamatta_backend::app::admin_reports::AdminReportsDeps;
use kamatta_backend::app::calendar::CalendarDeps;
use kamatta_backend::app::dm::DmDeps;
use kamatta_backend::app::events::EventsDeps;
use kamatta_backend::app::posts::PostsDeps;
use kamatta_backend::app::schedule_editor::ScheduleEditorDeps;
use kamatta_backend::app::search::SearchDeps;
use kamatta_backend::app::social::SocialDeps;
use kamatta_backend::domain::admin_browsing::{
    AdminBrowsingRepo, AdminSearchUserItem, StoredAdminPostItem,
};
use kamatta_backend::domain::admin_event::{
    AdminEventCalendarItem, AdminEventDetail, AdminEventId, AdminEventListItem,
    AdminEventStatusFilter,
};
use kamatta_backend::domain::admin_operation_log::AdminOperationLogRepo;
use kamatta_backend::domain::auto_login_token::TokenGenerator;
use kamatta_backend::domain::calendar::{
    CalendarEventItem, CalendarPeriod, ScheduleId, UserScheduleItem, UserScheduleRepo,
    ValidatedScheduleInput,
};
use kamatta_backend::domain::clock::Clock;
use kamatta_backend::domain::department::{DepartmentId, DepartmentRepo};
use kamatta_backend::domain::dm::{
    DirectMessageRepo, DirectMessageRoomId, DirectMessageRoomRepo, DmMessageCursor, DmPartner,
    DmRoomAccess, DmRoomSummary, NewDmMedia, RoomMembers, StoredDmMessage, StoredDmMessagesPage,
};
use kamatta_backend::domain::error::{DomainError, DomainResult};
use kamatta_backend::domain::event::{
    CreateEventData, EventAnnouncementItem, EventDeleteTarget, EventEditTx, EventFilter, EventId,
    EventJoinTx, EventLikeToggleOutcome, EventNotificationRepo, EventQueryRepo, EventQuestionId,
    EventQuestionMeta, EventRepo, EventShareToggleOutcome, EventSort, EventViewer, EventVisibility,
    StoredEventDetail, StoredEventListItem, StoredEventQuestion, TomorrowEventTarget,
    VisibleEventMeta,
};
use kamatta_backend::domain::facility::{
    Building, BuildingId, Facility, FacilityId, FacilityRepo, FloorEventItem,
};
use kamatta_backend::domain::media::{IssuedUploadUrl, MediaStorage, StoredObjectInfo};
use kamatta_backend::domain::post::{
    CreatePostInput, DirectMessageUnreadRepo, DraftItem, FollowQueryRepo, LikeToggleOutcome,
    PostDeleteTarget, PostFilter, PostId, PostNotificationRepo, PostPoll, PostRepo, PostViewer,
    PostVisibility, SaveDraftInput, ShareToggleOutcome, StoredPostItem, VisiblePostMeta,
};
use kamatta_backend::domain::report::{
    ReportActionTx, ReportId, ReportListItem, ReportRepo, ReportStatusFilter, ReportTargetType,
    StoredReportDetail,
};
use kamatta_backend::domain::search::{
    NextScheduleCandidate, SearchEventItem, SearchFacilityItem, SearchFacilityQueryRepo,
    SearchHistoryRepo, SearchPostQueryRepo, SearchPostSort, SearchUserItem, SearchUserQueryRepo,
};
use kamatta_backend::domain::social::{
    CreateReportInput, FollowFilter, FollowRepo, FollowTab, FollowToggleOutcome,
    NotificationFilter, NotificationRepo, PostAuthorActionTarget, ReportRepo as SocialReportRepo,
    ReportTargetPreview, SocialProfileRepo, StoredFollowUser, StoredNotificationItem,
    StoredUserProfile, UpdateProfileInput, UserNotificationSettingRepo,
};
use kamatta_backend::domain::user::UserId;
use kamatta_backend::domain::user_operation_log::UserOperationLogRepo;

struct NoopPosts;

#[async_trait]
impl PostRepo for NoopPosts {
    async fn find_viewer(&self, _user_id: UserId) -> DomainResult<Option<PostViewer>> {
        Ok(None)
    }
    async fn list_timeline(
        &self,
        _viewer: &PostViewer,
        _filter: &PostFilter,
        _limit: i64,
        _offset: i64,
    ) -> DomainResult<Vec<StoredPostItem>> {
        Ok(Vec::new())
    }
    async fn list_following_timeline(
        &self,
        _viewer: &PostViewer,
        _followee_ids: &[UserId],
        _filter: &PostFilter,
        _limit: i64,
        _offset: i64,
    ) -> DomainResult<Vec<StoredPostItem>> {
        Ok(Vec::new())
    }
    async fn count_timeline(
        &self,
        _viewer: &PostViewer,
        _followee_ids: Option<&[UserId]>,
        _filter: &PostFilter,
    ) -> DomainResult<i64> {
        Ok(0)
    }
    async fn list_drafts(&self, _author_id: UserId) -> DomainResult<Vec<DraftItem>> {
        Ok(Vec::new())
    }
    async fn save_draft(
        &self,
        _author_id: UserId,
        _input: &SaveDraftInput,
        _now: DateTime<Utc>,
    ) -> DomainResult<Option<DraftItem>> {
        Ok(None)
    }
    async fn publish_new_post(
        &self,
        _author_id: UserId,
        _input: &CreatePostInput,
        _now: DateTime<Utc>,
    ) -> DomainResult<PostId> {
        Err(DomainError::Internal("unused in this test".into()))
    }
    async fn publish_draft_post(
        &self,
        _author_id: UserId,
        _draft_id: PostId,
        _input: &CreatePostInput,
        _now: DateTime<Utc>,
    ) -> DomainResult<Option<PostId>> {
        Ok(None)
    }
    async fn find_visible_post(
        &self,
        _post_id: PostId,
        _viewer: &PostViewer,
    ) -> DomainResult<Option<StoredPostItem>> {
        Ok(None)
    }
    async fn list_visible_comments(
        &self,
        _parent_post_id: PostId,
        _viewer: &PostViewer,
    ) -> DomainResult<Vec<StoredPostItem>> {
        Ok(Vec::new())
    }
    async fn find_visible_post_meta(
        &self,
        _post_id: PostId,
        _viewer: &PostViewer,
    ) -> DomainResult<Option<VisiblePostMeta>> {
        Ok(None)
    }
    async fn create_comment(
        &self,
        _author_id: UserId,
        _parent: &VisiblePostMeta,
        _body: &str,
        _now: DateTime<Utc>,
    ) -> DomainResult<PostId> {
        Err(DomainError::Internal("unused in this test".into()))
    }
    async fn toggle_like(
        &self,
        _user_id: UserId,
        _post_id: PostId,
        _now: DateTime<Utc>,
    ) -> DomainResult<LikeToggleOutcome> {
        Err(DomainError::Internal("unused in this test".into()))
    }
    async fn toggle_share(
        &self,
        _user_id: UserId,
        _post_id: PostId,
        _now: DateTime<Utc>,
    ) -> DomainResult<ShareToggleOutcome> {
        Err(DomainError::Internal("unused in this test".into()))
    }
    async fn has_poll_option(&self, _post_id: PostId, _sort_order: i32) -> DomainResult<bool> {
        Ok(false)
    }
    async fn vote_poll(
        &self,
        _user_id: UserId,
        _post_id: PostId,
        _sort_order: i32,
        _now: DateTime<Utc>,
    ) -> DomainResult<(bool, PostPoll)> {
        Err(DomainError::Internal("unused in this test".into()))
    }
    async fn find_post_for_delete(
        &self,
        _post_id: PostId,
    ) -> DomainResult<Option<PostDeleteTarget>> {
        Ok(None)
    }
    async fn soft_delete_post(
        &self,
        _post_id: PostId,
        _caller: kamatta_backend::domain::auto_login_token::Principal,
        _deleted_at: DateTime<Utc>,
    ) -> DomainResult<bool> {
        Ok(false)
    }
}

#[async_trait]
impl FollowQueryRepo for NoopPosts {
    async fn list_followee_ids(&self, _follower_id: UserId) -> DomainResult<Vec<UserId>> {
        Ok(Vec::new())
    }
}

#[async_trait]
impl DirectMessageUnreadRepo for NoopPosts {
    async fn has_unread(&self, _user_id: UserId) -> DomainResult<bool> {
        Ok(false)
    }
}

#[async_trait]
impl PostNotificationRepo for NoopPosts {
    async fn list_bell_subscribers_in_scope(
        &self,
        _author_id: UserId,
        _visibility: PostVisibility,
        _target_department_ids: &[DepartmentId],
    ) -> DomainResult<Vec<UserId>> {
        Ok(Vec::new())
    }
    async fn notify_users_if_enabled(
        &self,
        _recipient_ids: &[UserId],
        _actor_user_id: UserId,
        _post_id: PostId,
        _kind: i32,
        _detail: &str,
        _created_at: DateTime<Utc>,
    ) -> DomainResult<u64> {
        Ok(0)
    }
}

#[async_trait]
impl MediaStorage for NoopPosts {
    async fn issue_upload_url(
        &self,
        _storage_path: &str,
        _content_type: &str,
        _max_bytes: u64,
    ) -> DomainResult<IssuedUploadUrl> {
        Err(DomainError::Internal("unused in this test".into()))
    }
    async fn issue_download_urls(
        &self,
        _storage_paths: &[String],
    ) -> DomainResult<Vec<Option<String>>> {
        Err(DomainError::Internal("unused in this test".into()))
    }
    async fn stat(&self, _storage_path: &str) -> DomainResult<Option<StoredObjectInfo>> {
        Err(DomainError::Internal("unused in this test".into()))
    }
}

#[allow(dead_code)]
pub fn noop_media_storage() -> Arc<dyn MediaStorage> {
    Arc::new(NoopPosts)
}

pub fn noop_posts_deps(
    departments: Arc<dyn DepartmentRepo>,
    token_generator: Arc<dyn TokenGenerator>,
    user_operation_logs: Arc<dyn UserOperationLogRepo>,
    clock: Arc<dyn Clock>,
) -> PostsDeps {
    let noop = Arc::new(NoopPosts);
    PostsDeps {
        posts: noop.clone(),
        departments,
        follows: noop.clone(),
        direct_messages: noop.clone(),
        notifications: noop.clone(),
        media_storage: noop,
        token_generator,
        user_operation_logs,
        clock,
    }
}

#[async_trait]
impl SearchHistoryRepo for NoopPosts {
    async fn list_recent(&self, _user_id: UserId, _limit: i64) -> DomainResult<Vec<String>> {
        Ok(Vec::new())
    }
    async fn upsert(
        &self,
        _user_id: UserId,
        _keyword: &str,
        _searched_at: DateTime<Utc>,
    ) -> DomainResult<()> {
        Ok(())
    }
}

#[async_trait]
impl SearchPostQueryRepo for NoopPosts {
    async fn find_viewer(&self, _user_id: UserId) -> DomainResult<Option<PostViewer>> {
        Ok(None)
    }
    async fn list_recent_visible_post_texts(
        &self,
        _viewer: &PostViewer,
        _since: DateTime<Utc>,
        _limit: i64,
    ) -> DomainResult<Vec<(String, Option<String>)>> {
        Ok(Vec::new())
    }
    async fn search_visible_posts(
        &self,
        _viewer: &PostViewer,
        _keyword: &str,
        _sort: SearchPostSort,
        _filter: &PostFilter,
        _limit: i64,
        _offset: i64,
    ) -> DomainResult<Vec<StoredPostItem>> {
        Ok(Vec::new())
    }
}

#[async_trait]
impl SearchFacilityQueryRepo for NoopPosts {
    async fn search_facilities(
        &self,
        _keyword: &str,
        _viewer_id: UserId,
        _congestion_since: DateTime<Utc>,
        _limit: i64,
    ) -> DomainResult<Vec<SearchFacilityItem>> {
        Ok(Vec::new())
    }
}

#[async_trait]
impl SearchUserQueryRepo for NoopPosts {
    async fn search_active_users(
        &self,
        _keyword: &str,
        _filter: &PostFilter,
        _limit: i64,
        _offset: i64,
    ) -> DomainResult<Vec<SearchUserItem>> {
        Ok(Vec::new())
    }
}

#[async_trait]
impl EventQueryRepo for NoopPosts {
    async fn list_visible_by_floor(
        &self,
        _building_id: BuildingId,
        _floor_number: i32,
        _viewer_id: UserId,
        _now: DateTime<Utc>,
    ) -> DomainResult<Vec<FloorEventItem>> {
        Ok(Vec::new())
    }
    async fn list_visible_outdoor(
        &self,
        _viewer_id: UserId,
        _now: DateTime<Utc>,
    ) -> DomainResult<Vec<FloorEventItem>> {
        Ok(Vec::new())
    }
    async fn list_admin_events(
        &self,
        _keyword: Option<&str>,
        _status: AdminEventStatusFilter,
        _now: DateTime<Utc>,
    ) -> DomainResult<Vec<AdminEventListItem>> {
        Ok(Vec::new())
    }
    async fn find_admin_event_detail(
        &self,
        _event_id: AdminEventId,
        _now: DateTime<Utc>,
    ) -> DomainResult<Option<AdminEventDetail>> {
        Ok(None)
    }
    async fn list_admin_calendar_events(
        &self,
        _range_start: DateTime<Utc>,
        _range_end: DateTime<Utc>,
        _now: DateTime<Utc>,
    ) -> DomainResult<Vec<AdminEventCalendarItem>> {
        Ok(Vec::new())
    }
    async fn list_participating_event_ids(&self, _user_id: UserId) -> DomainResult<Vec<i64>> {
        Ok(Vec::new())
    }
    async fn list_calendar_visible_by_ids_in_period(
        &self,
        _event_ids: &[i64],
        _viewer_id: UserId,
        _period: CalendarPeriod,
        _now: DateTime<Utc>,
    ) -> DomainResult<Vec<CalendarEventItem>> {
        Ok(Vec::new())
    }
    async fn list_calendar_visible_in_period(
        &self,
        _viewer_id: UserId,
        _period: CalendarPeriod,
        _now: DateTime<Utc>,
    ) -> DomainResult<Vec<CalendarEventItem>> {
        Ok(Vec::new())
    }
    async fn list_upcoming_user_events(
        &self,
        _viewer: &PostViewer,
        _now: DateTime<Utc>,
    ) -> DomainResult<Vec<NextScheduleCandidate>> {
        Ok(Vec::new())
    }
    async fn search_visible_events(
        &self,
        _viewer: &PostViewer,
        _keyword: &str,
        _limit: i64,
        _offset: i64,
    ) -> DomainResult<Vec<SearchEventItem>> {
        Ok(Vec::new())
    }
    async fn count_today_visible_events_by_facility(
        &self,
        _viewer: &PostViewer,
        _facility_ids: &[FacilityId],
        _day_start_utc: DateTime<Utc>,
        _day_end_utc: DateTime<Utc>,
    ) -> DomainResult<HashMap<FacilityId, i64>> {
        Ok(HashMap::new())
    }
}

#[async_trait]
impl DirectMessageRoomRepo for NoopPosts {
    async fn list_rooms_for_user(&self, _user_id: UserId) -> DomainResult<Vec<DmRoomSummary>> {
        Ok(Vec::new())
    }
    async fn find_room_for_member(
        &self,
        _room_id: DirectMessageRoomId,
        _viewer_id: UserId,
    ) -> DomainResult<Option<DmRoomAccess>> {
        Ok(None)
    }
    async fn find_room_by_members(
        &self,
        _members: RoomMembers,
        _viewer_id: UserId,
    ) -> DomainResult<Option<DmRoomAccess>> {
        Ok(None)
    }
    async fn find_partner_profile(&self, _partner_id: UserId) -> DomainResult<Option<DmPartner>> {
        Ok(None)
    }
    async fn create_room(
        &self,
        _members: RoomMembers,
        _viewer_id: UserId,
        _created_at: DateTime<Utc>,
    ) -> DomainResult<(DmRoomAccess, bool)> {
        Err(DomainError::Internal("unused in this test".into()))
    }
}

#[async_trait]
impl DirectMessageRepo for NoopPosts {
    async fn list_messages(
        &self,
        _room_id: DirectMessageRoomId,
        _cursor: DmMessageCursor,
        _limit: i64,
    ) -> DomainResult<StoredDmMessagesPage> {
        Ok(StoredDmMessagesPage { messages: Vec::new(), has_more: false })
    }
    async fn mark_partner_messages_read(
        &self,
        _room_id: DirectMessageRoomId,
        _reader_id: UserId,
    ) -> DomainResult<u64> {
        Ok(0)
    }
    async fn create_message(
        &self,
        _room_id: DirectMessageRoomId,
        _sender_id: UserId,
        _body: Option<&str>,
        _media: Option<&NewDmMedia>,
        _sent_at: DateTime<Utc>,
    ) -> DomainResult<StoredDmMessage> {
        Err(DomainError::Internal("unused in this test".into()))
    }
}

pub fn noop_search_deps(clock: Arc<dyn Clock>) -> SearchDeps {
    let noop = Arc::new(NoopPosts);
    SearchDeps {
        search_histories: noop.clone(),
        posts: noop.clone(),
        facilities: noop.clone(),
        users: noop.clone(),
        schedules: Arc::new(NoopCalendar),
        events: noop.clone(),
        media_storage: noop,
        clock,
    }
}

pub fn noop_dm_deps(token_generator: Arc<dyn TokenGenerator>, clock: Arc<dyn Clock>) -> DmDeps {
    let noop = Arc::new(NoopPosts);
    DmDeps {
        rooms: noop.clone(),
        messages: noop.clone(),
        media_storage: noop,
        token_generator,
        clock,
    }
}

#[async_trait]
impl ReportRepo for NoopPosts {
    async fn list_reports(&self, _status: ReportStatusFilter) -> DomainResult<Vec<ReportListItem>> {
        Ok(Vec::new())
    }
    async fn count_pending_reports(&self) -> DomainResult<i64> {
        Ok(0)
    }
    async fn count_suspended_users(&self) -> DomainResult<i64> {
        Ok(0)
    }
    async fn count_pending_permission_requests(&self) -> DomainResult<i64> {
        Ok(0)
    }
    async fn find_report_detail(
        &self,
        _report_id: ReportId,
    ) -> DomainResult<Option<StoredReportDetail>> {
        Ok(None)
    }
    async fn begin_action(&self) -> DomainResult<Box<dyn ReportActionTx>> {
        Err(DomainError::Internal("unused in this test".into()))
    }
}

#[async_trait]
impl AdminBrowsingRepo for NoopPosts {
    async fn search_users(
        &self,
        _keyword: &str,
        _limit: i64,
        _offset: i64,
    ) -> DomainResult<Vec<AdminSearchUserItem>> {
        Ok(Vec::new())
    }
    async fn search_posts(
        &self,
        _keyword: &str,
        _limit: i64,
        _offset: i64,
    ) -> DomainResult<Vec<StoredAdminPostItem>> {
        Ok(Vec::new())
    }
    async fn list_all_posts(
        &self,
        _limit: i64,
        _offset: i64,
    ) -> DomainResult<Vec<StoredAdminPostItem>> {
        Ok(Vec::new())
    }
    async fn count_all_posts(&self) -> DomainResult<i64> {
        Ok(0)
    }
    async fn find_post_by_id(&self, _post_id: PostId) -> DomainResult<Option<StoredAdminPostItem>> {
        Ok(None)
    }
    async fn list_comments_by_post_id(
        &self,
        _post_id: PostId,
    ) -> DomainResult<Vec<StoredAdminPostItem>> {
        Ok(Vec::new())
    }
}

#[allow(dead_code)]
pub fn noop_admin_reports_deps(clock: Arc<dyn Clock>) -> AdminReportsDeps {
    let noop = Arc::new(NoopPosts);
    AdminReportsDeps { reports: noop.clone(), media_storage: noop, clock }
}

#[allow(dead_code)]
pub fn noop_admin_browsing_deps() -> AdminBrowsingDeps {
    let noop = Arc::new(NoopPosts);
    AdminBrowsingDeps { browsing: noop.clone(), media_storage: noop }
}

#[allow(dead_code)]
pub fn noop_admin_events_deps(clock: Arc<dyn Clock>) -> AdminEventsDeps {
    AdminEventsDeps { events: Arc::new(NoopPosts), clock }
}

struct NoopCalendar;

#[async_trait]
impl UserScheduleRepo for NoopCalendar {
    async fn list_by_period(
        &self,
        _user_id: UserId,
        _period: CalendarPeriod,
    ) -> DomainResult<Vec<UserScheduleItem>> {
        Ok(Vec::new())
    }
    async fn list_upcoming(
        &self,
        _user_id: UserId,
        _jst_today_start_utc: DateTime<Utc>,
    ) -> DomainResult<Vec<UserScheduleItem>> {
        Ok(Vec::new())
    }
    async fn find_owned(
        &self,
        _user_id: UserId,
        _schedule_id: ScheduleId,
    ) -> DomainResult<Option<UserScheduleItem>> {
        Ok(None)
    }
    async fn create(
        &self,
        _user_id: UserId,
        _input: &ValidatedScheduleInput,
        _now: DateTime<Utc>,
    ) -> DomainResult<UserScheduleItem> {
        Err(DomainError::Internal("unused in this test".into()))
    }
    async fn update(
        &self,
        _user_id: UserId,
        _schedule_id: ScheduleId,
        _input: &ValidatedScheduleInput,
        _now: DateTime<Utc>,
    ) -> DomainResult<Option<UserScheduleItem>> {
        Ok(None)
    }
    async fn delete(
        &self,
        _user_id: UserId,
        _schedule_id: ScheduleId,
        _now: DateTime<Utc>,
    ) -> DomainResult<bool> {
        Ok(false)
    }
}

pub fn noop_calendar_deps(clock: Arc<dyn Clock>) -> (CalendarDeps, ScheduleEditorDeps) {
    let noop = Arc::new(NoopCalendar);
    (
        CalendarDeps { schedules: noop.clone(), events: Arc::new(NoopPosts), clock: clock.clone() },
        ScheduleEditorDeps { schedules: noop, clock },
    )
}

#[async_trait]
impl EventRepo for NoopPosts {
    async fn find_viewer(&self, _user_id: UserId) -> DomainResult<Option<EventViewer>> {
        Ok(None)
    }
    async fn is_active_user(&self, _user_id: UserId) -> DomainResult<bool> {
        Ok(false)
    }
    async fn list_events(
        &self,
        _viewer: &EventViewer,
        _filter: &EventFilter,
        _sort: EventSort,
        _participating_only: bool,
        _now: DateTime<Utc>,
        _limit: i64,
        _offset: i64,
    ) -> DomainResult<Vec<StoredEventListItem>> {
        Ok(Vec::new())
    }
    async fn count_events(
        &self,
        _viewer: &EventViewer,
        _filter: &EventFilter,
        _participating_only: bool,
        _now: DateTime<Utc>,
    ) -> DomainResult<i64> {
        Ok(0)
    }
    async fn list_user_events(
        &self,
        _target_user_id: UserId,
        _viewer: &EventViewer,
        _now: DateTime<Utc>,
        _limit: i64,
        _offset: i64,
    ) -> DomainResult<Vec<StoredEventListItem>> {
        Ok(Vec::new())
    }
    async fn find_visible_event_detail(
        &self,
        _event_id: EventId,
        _viewer: &EventViewer,
    ) -> DomainResult<Option<StoredEventDetail>> {
        Ok(None)
    }
    async fn find_visible_event_meta(
        &self,
        _event_id: EventId,
        _viewer: &EventViewer,
    ) -> DomainResult<Option<VisibleEventMeta>> {
        Ok(None)
    }
    async fn create_event(
        &self,
        _organizer_id: UserId,
        _input: &CreateEventData,
        _now: DateTime<Utc>,
    ) -> DomainResult<EventId> {
        Err(DomainError::Internal("unused in this test".into()))
    }
    async fn begin_join(&self) -> DomainResult<Box<dyn EventJoinTx>> {
        Err(DomainError::Internal("unused in this test".into()))
    }
    async fn begin_edit(&self) -> DomainResult<Box<dyn EventEditTx>> {
        Err(DomainError::Internal("unused in this test".into()))
    }
    async fn cancel_participation(
        &self,
        _event_id: EventId,
        _user_id: UserId,
    ) -> DomainResult<(bool, i64)> {
        Ok((false, 0))
    }
    async fn toggle_like(
        &self,
        _user_id: UserId,
        _event_id: EventId,
        _now: DateTime<Utc>,
    ) -> DomainResult<EventLikeToggleOutcome> {
        Err(DomainError::Internal("unused in this test".into()))
    }
    async fn toggle_share(
        &self,
        _user_id: UserId,
        _event_id: EventId,
        _now: DateTime<Utc>,
    ) -> DomainResult<EventShareToggleOutcome> {
        Err(DomainError::Internal("unused in this test".into()))
    }
    async fn create_announcement(
        &self,
        _event_id: EventId,
        _author_id: UserId,
        _body: &str,
        _now: DateTime<Utc>,
    ) -> DomainResult<EventAnnouncementItem> {
        Err(DomainError::Internal("unused in this test".into()))
    }
    async fn list_active_participant_ids(&self, _event_id: EventId) -> DomainResult<Vec<UserId>> {
        Ok(Vec::new())
    }
    async fn create_question(
        &self,
        _event_id: EventId,
        _author_id: UserId,
        _reply_to_id: Option<EventQuestionId>,
        _body: &str,
        _now: DateTime<Utc>,
    ) -> DomainResult<StoredEventQuestion> {
        Err(DomainError::Internal("unused in this test".into()))
    }
    async fn find_question(
        &self,
        _event_id: EventId,
        _question_id: EventQuestionId,
    ) -> DomainResult<Option<EventQuestionMeta>> {
        Ok(None)
    }
    async fn soft_delete_question(
        &self,
        _event_id: EventId,
        _question_id: EventQuestionId,
        _deleted_at: DateTime<Utc>,
    ) -> DomainResult<bool> {
        Ok(false)
    }
    async fn cancel_event(
        &self,
        _event_id: EventId,
        _organizer_id: UserId,
        _cancel_reason: &str,
        _canceled_at: DateTime<Utc>,
    ) -> DomainResult<bool> {
        Ok(false)
    }
    async fn find_event_for_delete(
        &self,
        _event_id: EventId,
    ) -> DomainResult<Option<EventDeleteTarget>> {
        Ok(None)
    }
    async fn soft_delete_event(
        &self,
        _event_id: EventId,
        _deleted_at: DateTime<Utc>,
    ) -> DomainResult<Option<Vec<UserId>>> {
        Ok(None)
    }
    async fn list_tomorrow_active_events(
        &self,
        _now: DateTime<Utc>,
    ) -> DomainResult<Vec<TomorrowEventTarget>> {
        Ok(Vec::new())
    }
}

#[async_trait]
impl EventNotificationRepo for NoopPosts {
    async fn list_bell_subscribers_in_scope(
        &self,
        _organizer_id: UserId,
        _visibility: EventVisibility,
        _target_department_ids: &[DepartmentId],
    ) -> DomainResult<Vec<UserId>> {
        Ok(Vec::new())
    }
    async fn notify_users_if_enabled(
        &self,
        _recipient_ids: &[UserId],
        _actor_user_id: Option<UserId>,
        _event_id: EventId,
        _kind: i32,
        _detail: &str,
        _created_at: DateTime<Utc>,
    ) -> DomainResult<u64> {
        Ok(0)
    }
    async fn notify_users_always(
        &self,
        _recipient_ids: &[UserId],
        _actor_user_id: Option<UserId>,
        _event_id: EventId,
        _kind: i32,
        _detail: &str,
        _created_at: DateTime<Utc>,
    ) -> DomainResult<u64> {
        Ok(0)
    }
    async fn notify_day_before_if_unsent(
        &self,
        _recipient_ids: &[UserId],
        _event_id: EventId,
        _detail: &str,
        _created_at: DateTime<Utc>,
    ) -> DomainResult<u64> {
        Ok(0)
    }
}

#[async_trait]
impl FacilityRepo for NoopPosts {
    async fn list_buildings(&self) -> DomainResult<Vec<Building>> {
        Ok(Vec::new())
    }
    async fn find_building(&self, _id: BuildingId) -> DomainResult<Option<Building>> {
        Ok(None)
    }
    async fn list_floors(&self, _id: BuildingId) -> DomainResult<Vec<i32>> {
        Ok(Vec::new())
    }
    async fn floor_exists(&self, _id: BuildingId, _f: i32) -> DomainResult<bool> {
        Ok(false)
    }
    async fn list_shared_facilities(&self, _id: BuildingId) -> DomainResult<Vec<Facility>> {
        Ok(Vec::new())
    }
    async fn list_floor_use_plan_facilities(
        &self,
        _id: BuildingId,
        _f: i32,
    ) -> DomainResult<Vec<Facility>> {
        Ok(Vec::new())
    }
    async fn list_outdoor_facilities(&self) -> DomainResult<Vec<Facility>> {
        Ok(Vec::new())
    }
    async fn find_facility(&self, _id: FacilityId) -> DomainResult<Option<Facility>> {
        Ok(None)
    }
}

pub fn noop_events_deps(
    departments: Arc<dyn DepartmentRepo>,
    token_generator: Arc<dyn TokenGenerator>,
    user_operation_logs: Arc<dyn UserOperationLogRepo>,
    admin_operation_logs: Arc<dyn AdminOperationLogRepo>,
    clock: Arc<dyn Clock>,
) -> EventsDeps {
    let noop = Arc::new(NoopPosts);
    EventsDeps {
        events: noop.clone(),
        facilities: noop.clone(),
        departments,
        notifications: noop.clone(),
        media_storage: noop,
        token_generator,
        user_operation_logs,
        admin_operation_logs,
        clock,
        scheduler_secret: None,
    }
}

#[async_trait]
impl SocialProfileRepo for NoopPosts {
    async fn find_active_profile(
        &self,
        _user_id: UserId,
    ) -> DomainResult<Option<StoredUserProfile>> {
        Ok(None)
    }
    async fn list_author_posts(
        &self,
        _author_id: UserId,
        _viewer: &PostViewer,
        _limit: i64,
        _offset: i64,
    ) -> DomainResult<Vec<StoredPostItem>> {
        Ok(Vec::new())
    }
    async fn count_author_posts(
        &self,
        _author_id: UserId,
        _viewer: &PostViewer,
    ) -> DomainResult<i64> {
        Ok(0)
    }
    async fn list_shared_posts(
        &self,
        _user_id: UserId,
        _viewer: &PostViewer,
        _limit: i64,
        _offset: i64,
    ) -> DomainResult<Vec<StoredPostItem>> {
        Ok(Vec::new())
    }
    async fn find_post_for_author_action(
        &self,
        _post_id: PostId,
        _viewer: &PostViewer,
    ) -> DomainResult<Option<PostAuthorActionTarget>> {
        Ok(None)
    }
    async fn update_post_body(
        &self,
        _post_id: PostId,
        _body: &str,
        _updated_at: DateTime<Utc>,
    ) -> DomainResult<bool> {
        Ok(false)
    }
    async fn toggle_post_pin(&self, _post_id: PostId) -> DomainResult<Option<bool>> {
        Ok(None)
    }
    async fn update_profile(
        &self,
        _user_id: UserId,
        _input: &UpdateProfileInput,
    ) -> DomainResult<bool> {
        Ok(false)
    }
}

#[async_trait]
impl FollowRepo for NoopPosts {
    async fn list_follows(
        &self,
        _target_user_id: UserId,
        _viewer_id: UserId,
        _tab: FollowTab,
        _filter: &FollowFilter,
        _limit: i64,
        _offset: i64,
    ) -> DomainResult<Vec<StoredFollowUser>> {
        Ok(Vec::new())
    }
    async fn find_relationship(
        &self,
        _viewer_id: UserId,
        _target_user_id: UserId,
    ) -> DomainResult<(bool, bool)> {
        Ok((false, false))
    }
    async fn toggle_follow(
        &self,
        _follower_id: UserId,
        _followee_id: UserId,
        _now: DateTime<Utc>,
    ) -> DomainResult<FollowToggleOutcome> {
        Err(DomainError::Internal("unused in this test".into()))
    }
}

#[async_trait]
impl UserNotificationSettingRepo for NoopPosts {
    async fn is_enabled(&self, _setter_id: UserId, _target_user_id: UserId) -> DomainResult<bool> {
        Ok(false)
    }
    async fn toggle(
        &self,
        _setter_id: UserId,
        _target_user_id: UserId,
        _now: DateTime<Utc>,
    ) -> DomainResult<bool> {
        Ok(false)
    }
}

#[async_trait]
impl NotificationRepo for NoopPosts {
    async fn list_and_mark_read(
        &self,
        _user_id: UserId,
        _filter: NotificationFilter,
        _limit: i64,
        _offset: i64,
    ) -> DomainResult<(Vec<StoredNotificationItem>, u64)> {
        Ok((Vec::new(), 0))
    }
}

#[async_trait]
impl SocialReportRepo for NoopPosts {
    async fn find_target_preview(
        &self,
        _viewer: &PostViewer,
        _target_type: ReportTargetType,
        _target_id: i64,
    ) -> DomainResult<Option<ReportTargetPreview>> {
        Ok(None)
    }
    async fn create_report(
        &self,
        _reporter_id: UserId,
        _input: &CreateReportInput,
        _reported_at: DateTime<Utc>,
    ) -> DomainResult<ReportId> {
        Err(DomainError::Internal("unused in this test".into()))
    }
}

pub fn noop_social_deps(
    token_generator: Arc<dyn TokenGenerator>,
    user_operation_logs: Arc<dyn UserOperationLogRepo>,
    clock: Arc<dyn Clock>,
) -> SocialDeps {
    let noop = Arc::new(NoopPosts);
    SocialDeps {
        posts: noop.clone(),
        profiles: noop.clone(),
        follows: noop.clone(),
        user_notifications: noop.clone(),
        notifications: noop.clone(),
        reports: noop.clone(),
        media_storage: noop,
        token_generator,
        user_operation_logs,
        clock,
    }
}
