//! 複数の統合テストから共有する未接続のスタブ依存(他機能の統合テストが `AppState` を組み立てる用)。
use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use kamatta_backend::app::posts::PostsDeps;
use kamatta_backend::app::social::SocialDeps;
use kamatta_backend::domain::admin_operation_log::AdminOperationLogRepo;
use kamatta_backend::domain::auto_login_token::TokenGenerator;
use kamatta_backend::domain::clock::Clock;
use kamatta_backend::domain::department::{DepartmentId, DepartmentRepo};
use kamatta_backend::domain::error::{DomainError, DomainResult};
use kamatta_backend::domain::media::{IssuedUploadUrl, MediaStorage, StoredObjectInfo};
use kamatta_backend::domain::post::{
    CreatePostInput, DirectMessageUnreadRepo, DraftItem, FollowQueryRepo, LikeToggleOutcome,
    PostDeleteTarget, PostFilter, PostId, PostNotificationRepo, PostPoll, PostRepo, PostViewer,
    PostVisibility, SaveDraftInput, ShareToggleOutcome, StoredPostItem, VisiblePostMeta,
};
use kamatta_backend::domain::social::{
    CreateReportInput, FollowFilter, FollowRepo, FollowTab, FollowToggleOutcome,
    NotificationFilter, NotificationRepo, PostAuthorActionTarget, ReportId, ReportRepo,
    ReportTargetPreview, ReportTargetType, SocialProfileRepo, StoredFollowUser,
    StoredNotificationItem, StoredUserProfile, UpdateProfileInput, UserNotificationSettingRepo,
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
    async fn notify_follow_if_enabled(
        &self,
        _recipient_id: UserId,
        _actor_user_id: UserId,
        _detail: &str,
        _created_at: DateTime<Utc>,
    ) -> DomainResult<u64> {
        Ok(0)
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
impl ReportRepo for NoopPosts {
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
