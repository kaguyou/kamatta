//! 管理の通報と閲覧(sd25〜28・sd36・sd38)および sd41 再利用のルータ統合テスト(DB なし・インメモリ偽 DM)。

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use chrono::{DateTime, TimeZone, Utc};
use http_body_util::BodyExt;
use kamatta_backend::app::admin_browsing::AdminBrowsingDeps;
use kamatta_backend::app::admin_events::AdminEventsDeps;
use kamatta_backend::app::admin_reports::AdminReportsDeps;
use kamatta_backend::app::auth::AuthDeps;
use kamatta_backend::app::posts::PostsDeps;
use kamatta_backend::domain::admin::{Admin, AdminRepo, AdminStatus};
use kamatta_backend::domain::admin_browsing::{
    AdminBrowsingRepo, AdminSearchUserItem, AdminUserState, StoredAdminPostItem,
};
use kamatta_backend::domain::admin_event::{
    AdminEventCalendarItem, AdminEventDetail, AdminEventDisplayStatus, AdminEventId,
    AdminEventListItem, AdminEventStatusFilter,
};
use kamatta_backend::domain::admin_operation_log::{
    AdminOperation, AdminOperationLogEntry, AdminOperationLogRepo,
};
use kamatta_backend::domain::auth::{IdTokenVerifier, IdentityClaims};
use kamatta_backend::domain::auto_login_token::{
    AdminId, AutoLoginToken, AutoLoginTokenRepo, Principal, RawToken, TokenGenerator, TokenHash,
    TokenHasher,
};
use kamatta_backend::domain::clock::Clock;
use kamatta_backend::domain::department::{Department, DepartmentId, DepartmentRepo};
use kamatta_backend::domain::error::{DomainError, DomainResult};
use kamatta_backend::domain::event::EventQueryRepo;
use kamatta_backend::domain::google_account::{
    GoogleAccount, GoogleAccountId, GoogleAccountRepo, UserStatus,
};
use kamatta_backend::domain::media::{IssuedUploadUrl, MediaStorage, StoredObjectInfo};
use kamatta_backend::domain::post::{
    CreatePostInput, DirectMessageUnreadRepo, DraftItem, FollowQueryRepo, LikeToggleOutcome,
    PostAuthor, PostDeleteTarget, PostFilter, PostId, PostNotificationRepo, PostPoll, PostRepo,
    PostViewer, PostVisibility, SaveDraftInput, ShareToggleOutcome, StoredPostItem,
    VisiblePostMeta,
};
use kamatta_backend::domain::report::{
    LockedReportForAction, ReportActionTx, ReportId, ReportListItem, ReportRepo,
    ReportReporterInfo, ReportStatus, ReportStatusFilter, ReportTargetType, StoredReportDetail,
    StoredReportPostTarget, StoredReportTargetDetail,
};
use kamatta_backend::domain::user::{
    NewUser, SuspendedUserAccount, UserAccount, UserAccountState, UserId, UserRecord, UserRepo,
    UserType,
};
use kamatta_backend::domain::user_operation_log::{
    UserOperation, UserOperationLogEntry, UserOperationLogRepo,
};
use kamatta_backend::entry::admin_reports_router;
use kamatta_backend::infra::crypto::Sha256TokenHasher;
use serde_json::{Value, json};
use tower::ServiceExt;

fn fixed_now() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 17, 12, 0, 0).single().expect("valid")
}

struct FixedClock(DateTime<Utc>);
impl Clock for FixedClock {
    fn now(&self) -> DateTime<Utc> {
        self.0
    }
}

struct UnusedVerifier;
#[async_trait]
impl IdTokenVerifier for UnusedVerifier {
    async fn verify(&self, _id_token: &str) -> DomainResult<IdentityClaims> {
        Err(DomainError::Unauthorized)
    }
}

struct UnusedTokenGen;
impl TokenGenerator for UnusedTokenGen {
    fn generate(&self) -> DomainResult<RawToken> {
        RawToken::new("0".repeat(64))
    }
}

#[derive(Default)]
struct MemStore {
    tokens: HashMap<String, AutoLoginToken>,
    admins: HashMap<AdminId, AdminStatus>,
    user_states: HashMap<UserId, UserAccountState>,
    posts_deleted: HashMap<PostId, bool>,
    reports_status: HashMap<ReportId, (ReportStatus, Option<String>)>,
    google_status: HashMap<GoogleAccountId, UserStatus>,
    revoked_google_accounts: Vec<GoogleAccountId>,
    admin_logs: Vec<(AdminId, AdminOperation, i64, Option<String>)>,
    requested_report_filters: Vec<ReportStatusFilter>,
}

#[derive(Clone)]
struct MemRepos(Arc<Mutex<MemStore>>);

#[async_trait]
impl GoogleAccountRepo for MemRepos {
    async fn find_by_id(&self, _id: GoogleAccountId) -> DomainResult<Option<GoogleAccount>> {
        Ok(None)
    }
    async fn find_by_sub(&self, _sub: &str) -> DomainResult<Option<GoogleAccount>> {
        Ok(None)
    }
    async fn insert(&self, _sub: &str, _email: &str) -> DomainResult<GoogleAccountId> {
        Ok(GoogleAccountId(101))
    }
    async fn insert_if_absent(&self, _sub: &str, _email: &str) -> DomainResult<GoogleAccountId> {
        Ok(GoogleAccountId(101))
    }
}

#[async_trait]
impl UserRepo for MemRepos {
    async fn find_state(&self, user_id: UserId) -> DomainResult<Option<UserAccountState>> {
        Ok(self.0.lock().expect("lock").user_states.get(&user_id).copied())
    }
    async fn find_latest_by_google_account(
        &self,
        _sub: GoogleAccountId,
    ) -> DomainResult<Option<UserAccount>> {
        Ok(None)
    }
    async fn find_by_id(&self, _user_id: UserId) -> DomainResult<Option<UserRecord>> {
        Ok(None)
    }
    async fn insert(&self, _new_user: &NewUser) -> DomainResult<UserId> {
        Ok(UserId(1))
    }
    async fn update_notify_on(&self, _user_id: UserId, _notify_on: bool) -> DomainResult<()> {
        Ok(())
    }
    async fn list_suspended(&self) -> DomainResult<Vec<SuspendedUserAccount>> {
        Ok(vec![])
    }
    async fn unsuspend_by_user_id(&self, _user_id: UserId) -> DomainResult<bool> {
        Ok(false)
    }
}

#[async_trait]
impl AdminRepo for MemRepos {
    async fn find_by_google_account(&self, _sub: GoogleAccountId) -> DomainResult<Option<Admin>> {
        Ok(None)
    }
    async fn find_unlinked_by_email(&self, _email: &str) -> DomainResult<Option<Admin>> {
        Ok(None)
    }
    async fn link_google_account(&self, _id: AdminId, _sub: GoogleAccountId) -> DomainResult<()> {
        Ok(())
    }
    async fn update_last_login_at(&self, _id: AdminId, _at: DateTime<Utc>) -> DomainResult<()> {
        Ok(())
    }
    async fn find_status(&self, admin_id: AdminId) -> DomainResult<Option<AdminStatus>> {
        Ok(self.0.lock().expect("lock").admins.get(&admin_id).copied())
    }
    async fn list_all(&self) -> DomainResult<Vec<Admin>> {
        Ok(vec![])
    }
    async fn find_by_id(&self, _id: AdminId) -> DomainResult<Option<Admin>> {
        Ok(None)
    }
    async fn exists_by_email(&self, _email: &str) -> DomainResult<bool> {
        Ok(false)
    }
    async fn update_image_url(
        &self,
        _id: AdminId,
        _url: Option<&str>,
    ) -> DomainResult<Option<Admin>> {
        Ok(None)
    }
}

#[async_trait]
impl AutoLoginTokenRepo for MemRepos {
    async fn find_by_hash(&self, token_hash: &TokenHash) -> DomainResult<Option<AutoLoginToken>> {
        Ok(self.0.lock().expect("lock").tokens.get(token_hash.as_str()).cloned())
    }
    async fn insert(&self, record: &AutoLoginToken) -> DomainResult<()> {
        self.0
            .lock()
            .expect("lock")
            .tokens
            .insert(record.token_hash.as_str().to_string(), record.clone());
        Ok(())
    }
    async fn delete_by_hash(&self, token_hash: &TokenHash) -> DomainResult<()> {
        self.0.lock().expect("lock").tokens.remove(token_hash.as_str());
        Ok(())
    }
    async fn delete_all_by_user(&self, _user_id: UserId) -> DomainResult<()> {
        Ok(())
    }
}

#[async_trait]
impl UserOperationLogRepo for MemRepos {
    async fn record(
        &self,
        _user_id: UserId,
        _operation: UserOperation,
        _detail: Option<&str>,
        _logged_at: DateTime<Utc>,
    ) -> DomainResult<()> {
        Ok(())
    }
    async fn list_recent(
        &self,
        _limit: i64,
        _offset: i64,
    ) -> DomainResult<Vec<UserOperationLogEntry>> {
        Ok(vec![])
    }
}

#[async_trait]
impl AdminOperationLogRepo for MemRepos {
    async fn record(
        &self,
        admin_id: AdminId,
        operation: AdminOperation,
        target_id: i64,
        detail: Option<&str>,
        _logged_at: DateTime<Utc>,
    ) -> DomainResult<()> {
        self.0.lock().expect("lock").admin_logs.push((
            admin_id,
            operation,
            target_id,
            detail.map(String::from),
        ));
        Ok(())
    }
    async fn list_recent(
        &self,
        _limit: i64,
        _offset: i64,
    ) -> DomainResult<Vec<AdminOperationLogEntry>> {
        Ok(vec![])
    }
}

#[async_trait]
impl DepartmentRepo for MemRepos {
    async fn find_by_student_number(
        &self,
        _student_number: &str,
    ) -> DomainResult<Option<DepartmentId>> {
        Ok(None)
    }
    async fn list_all(&self) -> DomainResult<Vec<Department>> {
        Ok(vec![])
    }
    async fn existing_ids(&self, _ids: &[DepartmentId]) -> DomainResult<Vec<DepartmentId>> {
        Ok(vec![])
    }
}

#[async_trait]
impl PostRepo for MemRepos {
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
        Ok(vec![])
    }
    async fn list_following_timeline(
        &self,
        _viewer: &PostViewer,
        _followee_ids: &[UserId],
        _filter: &PostFilter,
        _limit: i64,
        _offset: i64,
    ) -> DomainResult<Vec<StoredPostItem>> {
        Ok(vec![])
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
        Ok(vec![])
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
        unreachable!()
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
        Ok(vec![])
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
        unreachable!()
    }
    async fn toggle_like(
        &self,
        _user_id: UserId,
        _post_id: PostId,
        _now: DateTime<Utc>,
    ) -> DomainResult<LikeToggleOutcome> {
        unreachable!()
    }
    async fn toggle_share(
        &self,
        _user_id: UserId,
        _post_id: PostId,
        _now: DateTime<Utc>,
    ) -> DomainResult<ShareToggleOutcome> {
        unreachable!()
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
        unreachable!()
    }
    async fn find_post_for_delete(
        &self,
        post_id: PostId,
    ) -> DomainResult<Option<PostDeleteTarget>> {
        let deleted = self.0.lock().expect("lock").posts_deleted.get(&post_id).copied();
        match deleted {
            Some(false) => Ok(Some(PostDeleteTarget {
                post_id,
                author_id: UserId(5),
                visibility: PostVisibility::SelectedDepartments,
                visibility_department_ids: vec![DepartmentId(1)],
                parent_author_id: None,
                is_draft: false,
            })),
            _ => Ok(None),
        }
    }
    async fn soft_delete_post(
        &self,
        post_id: PostId,
        caller: Principal,
        _deleted_at: DateTime<Utc>,
    ) -> DomainResult<bool> {
        let mut s = self.0.lock().expect("lock");
        if let Some(deleted) = s.posts_deleted.get_mut(&post_id)
            && !*deleted
        {
            *deleted = true;
            if let Principal::Admin(admin_id) = caller {
                s.admin_logs.push((admin_id, AdminOperation::DeletePost, post_id.0, None));
            }
            return Ok(true);
        }
        Ok(false)
    }
}

#[async_trait]
impl FollowQueryRepo for MemRepos {
    async fn list_followee_ids(&self, _follower_id: UserId) -> DomainResult<Vec<UserId>> {
        Ok(vec![])
    }
}

#[async_trait]
impl DirectMessageUnreadRepo for MemRepos {
    async fn has_unread(&self, _user_id: UserId) -> DomainResult<bool> {
        Ok(false)
    }
}

#[async_trait]
impl PostNotificationRepo for MemRepos {
    async fn list_bell_subscribers_in_scope(
        &self,
        _author_id: UserId,
        _visibility: PostVisibility,
        _target_department_ids: &[DepartmentId],
    ) -> DomainResult<Vec<UserId>> {
        Ok(vec![])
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
impl MediaStorage for MemRepos {
    async fn issue_upload_url(
        &self,
        _storage_path: &str,
        _content_type: &str,
        _max_bytes: u64,
    ) -> DomainResult<IssuedUploadUrl> {
        unreachable!()
    }
    async fn issue_download_urls(
        &self,
        storage_paths: &[String],
    ) -> DomainResult<Vec<Option<String>>> {
        Ok(storage_paths.iter().map(|p| Some(format!("https://signed/{p}"))).collect())
    }
    async fn stat(&self, _storage_path: &str) -> DomainResult<Option<StoredObjectInfo>> {
        unreachable!()
    }
}

struct MemReportTx(Arc<Mutex<MemStore>>);

#[async_trait]
impl ReportActionTx for MemReportTx {
    async fn lock_report(
        &mut self,
        report_id: ReportId,
    ) -> DomainResult<Option<LockedReportForAction>> {
        let s = self.0.lock().expect("lock");
        let Some((status, _)) = s.reports_status.get(&report_id).cloned() else {
            return Ok(None);
        };
        let (target_type, target_id, target_is_deleted, target_user_id, google_id) =
            match report_id.0 {
                10 => (
                    ReportTargetType::Post,
                    50,
                    s.posts_deleted.get(&PostId(50)).copied().unwrap_or(false),
                    UserId(5),
                    GoogleAccountId(105),
                ),
                11 => (ReportTargetType::User, 6, false, UserId(6), GoogleAccountId(106)),
                12 => (ReportTargetType::DirectMessage, 70, false, UserId(5), GoogleAccountId(105)),
                _ => return Ok(None),
            };
        let target_user_status =
            s.google_status.get(&google_id).copied().unwrap_or(UserStatus::Active);
        Ok(Some(LockedReportForAction {
            report_id,
            status,
            target_type,
            target_id,
            target_is_deleted,
            target_user_id,
            target_google_account_id: google_id,
            target_user_status,
        }))
    }
    async fn suspend_google_account(
        &mut self,
        google_account_id: GoogleAccountId,
        _reason: &str,
        _suspended_at: DateTime<Utc>,
    ) -> DomainResult<bool> {
        let mut s = self.0.lock().expect("lock");
        let entry = s.google_status.entry(google_account_id).or_insert(UserStatus::Active);
        if *entry == UserStatus::Suspended {
            return Ok(false);
        }
        *entry = UserStatus::Suspended;
        Ok(true)
    }
    async fn revoke_user_tokens(
        &mut self,
        google_account_id: GoogleAccountId,
    ) -> DomainResult<u64> {
        self.0.lock().expect("lock").revoked_google_accounts.push(google_account_id);
        Ok(1)
    }
    async fn mark_report_resolved(
        &mut self,
        report_id: ReportId,
        action_detail: &str,
    ) -> DomainResult<bool> {
        let mut s = self.0.lock().expect("lock");
        if let Some((status, detail)) = s.reports_status.get_mut(&report_id)
            && *status == ReportStatus::Pending
        {
            *status = ReportStatus::Resolved;
            *detail = Some(action_detail.into());
            return Ok(true);
        }
        Ok(false)
    }
    async fn record_admin_log(
        &mut self,
        admin_id: AdminId,
        operation: AdminOperation,
        target_id: i64,
        detail: Option<&str>,
        _logged_at: DateTime<Utc>,
    ) -> DomainResult<()> {
        self.0.lock().expect("lock").admin_logs.push((
            admin_id,
            operation,
            target_id,
            detail.map(String::from),
        ));
        Ok(())
    }
    async fn commit(self: Box<Self>) -> DomainResult<()> {
        Ok(())
    }
}

#[async_trait]
impl ReportRepo for MemRepos {
    async fn list_reports(&self, status: ReportStatusFilter) -> DomainResult<Vec<ReportListItem>> {
        self.0.lock().expect("lock").requested_report_filters.push(status);
        Ok(vec![ReportListItem {
            report_id: ReportId(10),
            target_type: ReportTargetType::Post,
            target_id: 50,
            target_summary: "問題の投稿".into(),
            target_user_id: UserId(5),
            target_user_display_name: Some("投稿者".into()),
            reporter_id: UserId(2),
            reporter_display_name: Some("通報者".into()),
            reason: 1,
            reason_label: "嫌がらせ・誹謗中傷".into(),
            detail: None,
            reported_at: fixed_now(),
            status: ReportStatus::Pending,
            action_detail: None,
        }])
    }
    async fn count_pending_reports(&self) -> DomainResult<i64> {
        Ok(self
            .0
            .lock()
            .expect("lock")
            .reports_status
            .values()
            .filter(|(s, _)| *s == ReportStatus::Pending)
            .count() as i64)
    }
    async fn count_suspended_users(&self) -> DomainResult<i64> {
        Ok(self
            .0
            .lock()
            .expect("lock")
            .google_status
            .values()
            .filter(|s| **s == UserStatus::Suspended)
            .count() as i64)
    }
    async fn count_pending_permission_requests(&self) -> DomainResult<i64> {
        Ok(2)
    }
    async fn find_report_detail(
        &self,
        report_id: ReportId,
    ) -> DomainResult<Option<StoredReportDetail>> {
        let s = self.0.lock().expect("lock");
        let Some((status, action_detail)) = s.reports_status.get(&report_id).cloned() else {
            return Ok(None);
        };
        if report_id != ReportId(10) {
            return Ok(None);
        }
        Ok(Some(StoredReportDetail {
            report_id,
            target_type: ReportTargetType::Post,
            target_id: 50,
            reason: 1,
            reason_label: "嫌がらせ・誹謗中傷".into(),
            detail: Some("詳細".into()),
            reporter: ReportReporterInfo {
                user_id: UserId(2),
                display_name: Some("通報者".into()),
                email: "a024c0002@g.neec.ac.jp".into(),
            },
            reported_at: fixed_now(),
            status,
            action_detail,
            target_user_id: UserId(5),
            target_user_state: AdminUserState::Active,
            target: StoredReportTargetDetail::Post(StoredReportPostTarget {
                post_id: PostId(50),
                reply_to_id: None,
                author_id: UserId(5),
                author_display_name: Some("投稿者".into()),
                body: "問題の投稿".into(),
                place: None,
                visibility: PostVisibility::SelectedDepartments,
                posted_at: fixed_now(),
                updated_at: None,
                is_deleted: s.posts_deleted.get(&PostId(50)).copied().unwrap_or(false),
                deleted_at: None,
                media: vec![],
            }),
        }))
    }
    async fn begin_action(&self) -> DomainResult<Box<dyn ReportActionTx>> {
        Ok(Box::new(MemReportTx(self.0.clone())))
    }
}

fn sample_admin_post(id: i64) -> StoredAdminPostItem {
    StoredAdminPostItem {
        post_id: PostId(id),
        reply_to_id: None,
        author: PostAuthor {
            user_id: UserId(5),
            display_name: "山田".into(),
            user_type: UserType::Student,
            college: Some("ITカレッジ".into()),
            department_name: Some("情報処理科".into()),
            grade: Some(2),
            icon_url: None,
        },
        author_email: "a024c0005@g.neec.ac.jp".into(),
        author_state: AdminUserState::Active,
        body: "学科限定投稿".into(),
        place: None,
        visibility: PostVisibility::SelectedDepartments,
        visibility_department_names: vec!["情報処理科".into()],
        posted_at: fixed_now(),
        updated_at: None,
        is_pinned: false,
        like_count: 0,
        share_count: 0,
        comment_count: 0,
        media: vec![],
        poll: None,
    }
}

#[async_trait]
impl AdminBrowsingRepo for MemRepos {
    async fn search_users(
        &self,
        _keyword: &str,
        _limit: i64,
        _offset: i64,
    ) -> DomainResult<Vec<AdminSearchUserItem>> {
        Ok(vec![AdminSearchUserItem {
            user_id: UserId(5),
            display_name: Some("山田".into()),
            email: "a024c0005@g.neec.ac.jp".into(),
            user_type: UserType::Student,
            student_number: Some("a024c0005".into()),
            generation: 1,
            college: Some("ITカレッジ".into()),
            department_name: Some("情報処理科".into()),
            grade: Some(2),
            bio: None,
            state: AdminUserState::Active,
            suspend_reason: None,
            suspended_at: None,
            created_at: fixed_now(),
        }])
    }
    async fn search_posts(
        &self,
        _keyword: &str,
        _limit: i64,
        _offset: i64,
    ) -> DomainResult<Vec<StoredAdminPostItem>> {
        Ok(vec![sample_admin_post(50)])
    }
    async fn list_all_posts(
        &self,
        _limit: i64,
        _offset: i64,
    ) -> DomainResult<Vec<StoredAdminPostItem>> {
        Ok(vec![sample_admin_post(50)])
    }
    async fn count_all_posts(&self) -> DomainResult<i64> {
        Ok(1)
    }
    async fn find_post_by_id(&self, post_id: PostId) -> DomainResult<Option<StoredAdminPostItem>> {
        if post_id == PostId(50) { Ok(Some(sample_admin_post(50))) } else { Ok(None) }
    }
    async fn list_comments_by_post_id(
        &self,
        _post_id: PostId,
    ) -> DomainResult<Vec<StoredAdminPostItem>> {
        Ok(vec![])
    }
}

#[async_trait]
impl EventQueryRepo for MemRepos {
    async fn list_visible_by_floor(
        &self,
        _building_id: kamatta_backend::domain::facility::BuildingId,
        _floor_number: i32,
        _viewer_id: UserId,
        _now: DateTime<Utc>,
    ) -> DomainResult<Vec<kamatta_backend::domain::facility::FloorEventItem>> {
        Ok(vec![])
    }
    async fn list_visible_outdoor(
        &self,
        _viewer_id: UserId,
        _now: DateTime<Utc>,
    ) -> DomainResult<Vec<kamatta_backend::domain::facility::FloorEventItem>> {
        Ok(vec![])
    }
    async fn list_admin_events(
        &self,
        _keyword: Option<&str>,
        _status: AdminEventStatusFilter,
        _now: DateTime<Utc>,
    ) -> DomainResult<Vec<AdminEventListItem>> {
        Ok(vec![AdminEventListItem {
            event_id: AdminEventId(100),
            event_title: "学園祭".into(),
            organizer_id: UserId(5),
            organizer_display_name: "実行委".into(),
            starts_at: fixed_now(),
            ends_at: fixed_now(),
            venue_type: 1,
            place_display: "3号館 1F ホール".into(),
            visibility: 1,
            has_capacity: true,
            capacity: Some(100),
            participant_count: 10,
            event_status: 1,
            display_status: AdminEventDisplayStatus::Upcoming,
            cancel_reason: None,
            report_count: 1,
            pending_report_count: 1,
        }])
    }
    async fn find_admin_event_detail(
        &self,
        event_id: AdminEventId,
        _now: DateTime<Utc>,
    ) -> DomainResult<Option<AdminEventDetail>> {
        if event_id != AdminEventId(100) {
            return Ok(None);
        }
        Ok(Some(AdminEventDetail {
            event_id,
            event_title: "学園祭".into(),
            organizer_id: UserId(5),
            organizer_display_name: "実行委".into(),
            starts_at: fixed_now(),
            ends_at: fixed_now(),
            doors_open_at: None,
            entry_deadline: None,
            venue_type: 1,
            place_display: "3号館 1F ホール".into(),
            visibility: 1,
            visibility_department_names: vec![],
            has_capacity: true,
            capacity: Some(100),
            participant_count: 10,
            description: Some("説明".into()),
            event_status: 1,
            display_status: AdminEventDisplayStatus::Upcoming,
            cancel_reason: None,
            canceled_at: None,
            like_count: 3,
            share_count: 1,
            posted_at: fixed_now(),
            report_count: 1,
            pending_report_count: 1,
        }))
    }
    async fn list_admin_calendar_events(
        &self,
        _range_start: DateTime<Utc>,
        _range_end: DateTime<Utc>,
        _now: DateTime<Utc>,
    ) -> DomainResult<Vec<AdminEventCalendarItem>> {
        Ok(vec![AdminEventCalendarItem {
            event_id: AdminEventId(100),
            event_title: "学園祭".into(),
            organizer_id: UserId(5),
            organizer_display_name: "実行委".into(),
            starts_at: fixed_now(),
            ends_at: fixed_now(),
            venue_type: 1,
            place_display: "3号館 1F ホール".into(),
            has_capacity: true,
            capacity: Some(60),
            participant_count: 56,
            event_status: 1,
            display_status: AdminEventDisplayStatus::Upcoming,
            cancel_reason: None,
            report_count: 1,
            pending_report_count: 1,
        }])
    }
    async fn list_participating_event_ids(&self, _user_id: UserId) -> DomainResult<Vec<i64>> {
        Ok(vec![])
    }
    async fn list_calendar_visible_by_ids_in_period(
        &self,
        _event_ids: &[i64],
        _viewer_id: UserId,
        _period: kamatta_backend::domain::calendar::CalendarPeriod,
        _now: DateTime<Utc>,
    ) -> DomainResult<Vec<kamatta_backend::domain::calendar::CalendarEventItem>> {
        Ok(vec![])
    }
    async fn list_calendar_visible_in_period(
        &self,
        _viewer_id: UserId,
        _period: kamatta_backend::domain::calendar::CalendarPeriod,
        _now: DateTime<Utc>,
    ) -> DomainResult<Vec<kamatta_backend::domain::calendar::CalendarEventItem>> {
        Ok(vec![])
    }
    async fn list_upcoming_user_events(
        &self,
        _viewer: &PostViewer,
        _now: DateTime<Utc>,
    ) -> DomainResult<Vec<kamatta_backend::domain::search::NextScheduleCandidate>> {
        Ok(vec![])
    }
    async fn search_visible_events(
        &self,
        _viewer: &PostViewer,
        _keyword: &str,
        _limit: i64,
        _offset: i64,
    ) -> DomainResult<Vec<kamatta_backend::domain::search::SearchEventItem>> {
        Ok(vec![])
    }
    async fn count_today_visible_events_by_facility(
        &self,
        _viewer: &PostViewer,
        _facility_ids: &[kamatta_backend::domain::facility::FacilityId],
        _day_start_utc: DateTime<Utc>,
        _day_end_utc: DateTime<Utc>,
    ) -> DomainResult<HashMap<kamatta_backend::domain::facility::FacilityId, i64>> {
        Ok(HashMap::new())
    }
}

fn setup() -> (Router, Arc<Mutex<MemStore>>, String, String) {
    let now = fixed_now();
    let hasher = Sha256TokenHasher;
    let admin_tok = "a".repeat(64);
    let user_tok = "u".repeat(64);
    let mut store = MemStore::default();
    store.admins.insert(AdminId(1), AdminStatus::Active);
    store.user_states.insert(UserId(2), UserAccountState::Active);
    store.posts_deleted.insert(PostId(50), false);
    store.reports_status.insert(ReportId(10), (ReportStatus::Pending, None));
    store.reports_status.insert(ReportId(11), (ReportStatus::Pending, None));
    store.reports_status.insert(ReportId(12), (ReportStatus::Pending, None));
    store.tokens.insert(
        hasher.hash(&admin_tok).as_str().to_string(),
        AutoLoginToken::issue(hasher.hash(&admin_tok), Principal::Admin(AdminId(1)), now),
    );
    store.tokens.insert(
        hasher.hash(&user_tok).as_str().to_string(),
        AutoLoginToken::issue(hasher.hash(&user_tok), Principal::User(UserId(2)), now),
    );

    let store = Arc::new(Mutex::new(store));
    let repos = Arc::new(MemRepos(store.clone()));
    let clock = Arc::new(FixedClock(now));
    let auth = AuthDeps {
        verifier: Arc::new(UnusedVerifier),
        google_accounts: repos.clone(),
        users: repos.clone(),
        admins: repos.clone(),
        auto_login_tokens: repos.clone(),
        user_operation_logs: repos.clone(),
        clock: clock.clone(),
        token_generator: Arc::new(UnusedTokenGen),
        token_hasher: Arc::new(Sha256TokenHasher),
        allowed_hd: "g.neec.ac.jp".into(),
    };
    let posts = PostsDeps {
        posts: repos.clone(),
        departments: repos.clone(),
        follows: repos.clone(),
        direct_messages: repos.clone(),
        notifications: repos.clone(),
        media_storage: repos.clone(),
        token_generator: Arc::new(UnusedTokenGen),
        user_operation_logs: repos.clone(),
        clock: clock.clone(),
    };
    let admin_reports = AdminReportsDeps {
        reports: repos.clone(),
        media_storage: repos.clone(),
        clock: clock.clone(),
    };
    let admin_browsing =
        AdminBrowsingDeps { browsing: repos.clone(), media_storage: repos.clone() };
    let admin_events = AdminEventsDeps { events: repos, clock };

    let app = admin_reports_router(auth, posts, admin_reports, admin_browsing, admin_events);
    (app, store, admin_tok, user_tok)
}

async fn send(
    app: &Router,
    method: Method,
    uri: &str,
    bearer: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut b = Request::builder().method(method).uri(uri);
    if let Some(tok) = bearer {
        b = b.header(header::AUTHORIZATION, format!("Bearer {tok}"));
    }
    let req = if let Some(v) = body {
        b.header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(v.to_string()))
            .expect("req")
    } else {
        b.body(Body::empty()).expect("req")
    };
    let res = app.clone().oneshot(req).await.expect("oneshot");
    let status = res.status();
    let bytes = res.into_body().collect().await.expect("body").to_bytes();
    let json: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, json)
}

#[tokio::test]
async fn 管理者専用エンドポイントは未認証401と一般ユーザー403を返す() {
    let (app, _, _, user_tok) = setup();
    for path in [
        "/admin/reports",
        "/admin/reports/10",
        "/admin/search/users?q=山田",
        "/admin/search/posts?q=投稿",
        "/admin/posts",
        "/admin/posts/50",
        "/admin/events",
        "/admin/events/calendar",
        "/admin/events/100",
    ] {
        let (st_unauth, _) = send(&app, Method::GET, path, None, None).await;
        assert_eq!(st_unauth, StatusCode::UNAUTHORIZED, "{path}");
        let (st_user, _) = send(&app, Method::GET, path, Some(&user_tok), None).await;
        assert_eq!(st_user, StatusCode::FORBIDDEN, "{path}");
    }
}

#[tokio::test]
async fn sd25_sd26_通報一覧と詳細と閉じる・投稿削除再利用・ユーザー停止がルータ経由で通る() {
    let (app, store, admin_tok, _) = setup();

    // sd25: 通報一覧と件数
    let (st, list) = send(&app, Method::GET, "/admin/reports", Some(&admin_tok), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(list["counts"]["pending_reports"], 3);
    assert_eq!(list["counts"]["pending_permission_requests"], 2);
    assert_eq!(list["reports"].as_array().expect("arr").len(), 1);

    let (st_bad, _) =
        send(&app, Method::GET, "/admin/reports?status=invalid", Some(&admin_tok), None).await;
    assert_eq!(st_bad, StatusCode::BAD_REQUEST);

    // 既定は図(sd25-3)どおり未対応だけ。all・resolved は指定したときだけ
    let (st_all, _) =
        send(&app, Method::GET, "/admin/reports?status=all", Some(&admin_tok), None).await;
    assert_eq!(st_all, StatusCode::OK);
    assert_eq!(
        store.lock().expect("lock").requested_report_filters,
        vec![ReportStatusFilter::Pending, ReportStatusFilter::All]
    );

    // sd26: 通報詳細
    let (st, detail) = send(&app, Method::GET, "/admin/reports/10", Some(&admin_tok), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(detail["target"]["kind"], "post");
    assert_eq!(detail["target"]["post_id"], 50);

    let (st_404, _) = send(&app, Method::GET, "/admin/reports/999", Some(&admin_tok), None).await;
    assert_eq!(st_404, StatusCode::NOT_FOUND);

    // sd26: 投稿削除前の resolve は 409
    let (st_before, _) = send(
        &app,
        Method::POST,
        "/admin/reports/10/resolve",
        Some(&admin_tok),
        Some(json!({ "action": "post_deleted" })),
    )
    .await;
    assert_eq!(st_before, StatusCode::CONFLICT);

    // sd41 再利用: DELETE /posts/50 → その後 resolve で対応済みにする
    let (st_del, _) = send(&app, Method::DELETE, "/posts/50", Some(&admin_tok), None).await;
    assert_eq!(st_del, StatusCode::OK);

    let (st_res, res_json) = send(
        &app,
        Method::POST,
        "/admin/reports/10/resolve",
        Some(&admin_tok),
        Some(json!({ "action": "post_deleted" })),
    )
    .await;
    assert_eq!(st_res, StatusCode::OK);
    assert_eq!(res_json["action_detail"], "投稿を削除");

    // sd26: ユーザー停止(空理由は 400、正常は 200、再実行は 409)
    let (st_empty, _) = send(
        &app,
        Method::POST,
        "/admin/reports/11/suspend-user",
        Some(&admin_tok),
        Some(json!({ "reason": "  " })),
    )
    .await;
    assert_eq!(st_empty, StatusCode::BAD_REQUEST);

    let (st_susp, susp_json) = send(
        &app,
        Method::POST,
        "/admin/reports/11/suspend-user",
        Some(&admin_tok),
        Some(json!({ "reason": "スパム行為" })),
    )
    .await;
    assert_eq!(st_susp, StatusCode::OK);
    assert_eq!(susp_json["suspended_user_id"], 6);

    let (st_dup, _) = send(
        &app,
        Method::POST,
        "/admin/reports/11/suspend-user",
        Some(&admin_tok),
        Some(json!({ "reason": "スパム行為" })),
    )
    .await;
    assert_eq!(st_dup, StatusCode::CONFLICT);

    // sd26: 問題なしとして閉じる(200、再実行は 409)
    let (st_close, close_json) =
        send(&app, Method::POST, "/admin/reports/12/close", Some(&admin_tok), None).await;
    assert_eq!(st_close, StatusCode::OK);
    assert_eq!(close_json["action_detail"], "問題なし");

    let (st_close_dup, _) =
        send(&app, Method::POST, "/admin/reports/12/close", Some(&admin_tok), None).await;
    assert_eq!(st_close_dup, StatusCode::CONFLICT);

    // 管理者操作ログが DeletePost(10)・SuspendUser(7)・CloseReport(9) の 3 件
    let s = store.lock().expect("lock");
    assert_eq!(s.revoked_google_accounts, vec![GoogleAccountId(106)]);
    assert_eq!(s.admin_logs.len(), 3);
    assert_eq!(s.admin_logs[0].1, AdminOperation::DeletePost);
    assert_eq!(s.admin_logs[1].1, AdminOperation::SuspendUser);
    assert_eq!(s.admin_logs[2].1, AdminOperation::CloseReport);
}

#[tokio::test]
async fn sd27_sd28_sd36_sd38_管理者検索とタイムラインとイベント読み取りがルータ経由で通る() {
    let (app, _, admin_tok, _) = setup();

    // sd27: 空キーワードは 400
    let (st, _) =
        send(&app, Method::GET, "/admin/search/users?q=%20", Some(&admin_tok), None).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let (st, users) =
        send(&app, Method::GET, "/admin/search/users?q=山田", Some(&admin_tok), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(users["users"].as_array().expect("arr").len(), 1);

    let (st, posts) =
        send(&app, Method::GET, "/admin/search/posts?q=限定", Some(&admin_tok), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(posts["posts"].as_array().expect("arr").len(), 1);

    // sd28: タイムラインと詳細
    let (st, tl) =
        send(&app, Method::GET, "/admin/posts?limit=10&offset=0", Some(&admin_tok), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(tl["total_count"], 1);
    assert_eq!(tl["posts"].as_array().expect("arr").len(), 1);

    let (st, pdetail) = send(&app, Method::GET, "/admin/posts/50", Some(&admin_tok), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(pdetail["post"]["post_id"], 50);

    let (st_404, _) = send(&app, Method::GET, "/admin/posts/999", Some(&admin_tok), None).await;
    assert_eq!(st_404, StatusCode::NOT_FOUND);

    // sd36: イベント一覧・詳細(読み取り専用)
    let (st, evs) =
        send(&app, Method::GET, "/admin/events?status=reported", Some(&admin_tok), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(evs["events"][0]["event_title"], "学園祭");

    let (st_bad, _) =
        send(&app, Method::GET, "/admin/events?status=unknown", Some(&admin_tok), None).await;
    assert_eq!(st_bad, StatusCode::BAD_REQUEST);

    let (st, evd) = send(&app, Method::GET, "/admin/events/100", Some(&admin_tok), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(evd["participant_count"], 10);

    // sd38: イベントカレンダー
    let (st, cal) = send(
        &app,
        Method::GET,
        "/admin/events/calendar?year=2026&month=12",
        Some(&admin_tok),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(cal["year"], 2026);
    assert_eq!(cal["month"], 12);
    assert_eq!(cal["events"].as_array().expect("arr").len(), 1);
    // 右欄の「56 / 60人」のために参加人数と定員も返す(管理 Web のデザイン P2-Admin-Calendar)
    assert_eq!(cal["events"][0]["participant_count"], 56);
    assert_eq!(cal["events"][0]["has_capacity"], true);
    assert_eq!(cal["events"][0]["capacity"], 60);

    let (st_bad_cal, _) = send(
        &app,
        Method::GET,
        "/admin/events/calendar?year=2026&month=99",
        Some(&admin_tok),
        None,
    )
    .await;
    assert_eq!(st_bad_cal, StatusCode::BAD_REQUEST);
}
