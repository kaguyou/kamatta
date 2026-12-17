//! 複数の統合テストから共有する未接続のスタブ依存(他機能の統合テストが `AppState` を組み立てる用)。
use std::collections::HashMap;
use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use kamatta_backend::app::dm::DmDeps;
use kamatta_backend::app::posts::PostsDeps;
use kamatta_backend::app::search::SearchDeps;
use kamatta_backend::domain::admin_operation_log::AdminOperationLogRepo;
use kamatta_backend::domain::auto_login_token::TokenGenerator;
use kamatta_backend::domain::clock::Clock;
use kamatta_backend::domain::department::{DepartmentId, DepartmentRepo};
use kamatta_backend::domain::dm::{
    DirectMessageId, DirectMessageRepo, DirectMessageRoomId, DirectMessageRoomRepo, DmPartner,
    DmRoomAccess, DmRoomSummary, NewDmMedia, RoomMembers, StoredDmMessage,
};
use kamatta_backend::domain::error::{DomainError, DomainResult};
use kamatta_backend::domain::facility::FacilityId;
use kamatta_backend::domain::media::{IssuedUploadUrl, MediaStorage, StoredObjectInfo};
use kamatta_backend::domain::post::{
    CreatePostInput, DirectMessageUnreadRepo, DraftItem, FollowQueryRepo, LikeToggleOutcome,
    PostDeleteTarget, PostFilter, PostId, PostNotificationRepo, PostPoll, PostRepo, PostViewer,
    PostVisibility, SaveDraftInput, ShareToggleOutcome, StoredPostItem, VisiblePostMeta,
};
use kamatta_backend::domain::search::{
    NextScheduleCandidate, SearchEventItem, SearchEventQueryRepo, SearchFacilityItem,
    SearchFacilityQueryRepo, SearchHistoryRepo, SearchPostQueryRepo, SearchPostSort,
    SearchUserItem, SearchUserQueryRepo,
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

pub fn noop_posts_deps(
    departments: Arc<dyn DepartmentRepo>,
    token_generator: Arc<dyn TokenGenerator>,
    user_operation_logs: Arc<dyn UserOperationLogRepo>,
    admin_operation_logs: Arc<dyn AdminOperationLogRepo>,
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
        admin_operation_logs,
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
impl SearchEventQueryRepo for NoopPosts {
    async fn list_upcoming_user_schedules(
        &self,
        _user_id: UserId,
        _jst_today_start_utc: DateTime<Utc>,
    ) -> DomainResult<Vec<NextScheduleCandidate>> {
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
        _after_id: Option<DirectMessageId>,
        _limit: i64,
    ) -> DomainResult<Vec<StoredDmMessage>> {
        Ok(Vec::new())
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
        events: noop.clone(),
        media_storage: noop,
        clock,
    }
}

pub fn noop_dm_deps(
    token_generator: Arc<dyn TokenGenerator>,
    user_operation_logs: Arc<dyn UserOperationLogRepo>,
    clock: Arc<dyn Clock>,
) -> DmDeps {
    let noop = Arc::new(NoopPosts);
    DmDeps {
        rooms: noop.clone(),
        messages: noop.clone(),
        media_storage: noop,
        token_generator,
        user_operation_logs,
        clock,
    }
}
