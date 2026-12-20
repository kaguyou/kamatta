//! 入口から通す交流機能(sd19・20・21・22・16・06)の全 14 エンドポイント統合テスト。
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use chrono::{DateTime, TimeDelta, TimeZone, Utc};
use http_body_util::BodyExt;
use kamatta_backend::app::auth::AuthDeps;
use kamatta_backend::app::social::SocialDeps;
use kamatta_backend::domain::admin::{Admin, AdminRepo, AdminStatus};
use kamatta_backend::domain::auth::{IdTokenVerifier, IdentityClaims};
use kamatta_backend::domain::auto_login_token::{
    AdminId, AutoLoginToken, AutoLoginTokenRepo, Principal, TokenHash, TokenHasher,
};
use kamatta_backend::domain::clock::Clock;
use kamatta_backend::domain::department::DepartmentId;
use kamatta_backend::domain::error::{DomainError, DomainResult};
use kamatta_backend::domain::google_account::{GoogleAccount, GoogleAccountId, GoogleAccountRepo};
use kamatta_backend::domain::post::{
    CreatePostInput, DraftItem, LikeToggleOutcome, PostAuthor, PostDeleteTarget, PostFilter,
    PostId, PostPoll, PostRepo, PostViewer, PostVisibility, SaveDraftInput, ShareToggleOutcome,
    StoredPostItem, VisiblePostMeta,
};
use kamatta_backend::domain::report::{ReportId, ReportTargetType};
use kamatta_backend::domain::social::{
    CreateReportInput, FOLLOW_NOTIFICATION_DETAIL, FollowFilter, FollowRepo, FollowTab,
    FollowToggleOutcome, NotificationActor, NotificationFilter, NotificationId, NotificationRepo,
    PostAuthorActionTarget, ReportRepo, ReportTargetPreview, SocialProfileRepo, StoredFollowUser,
    StoredNotificationItem, StoredUserProfile, UpdateProfileInput, UserNotificationSettingRepo,
    follow_log_detail, report_log_detail,
};
use kamatta_backend::domain::user::{
    NewUser, SuspendedUserAccount, UserAccount, UserAccountState, UserId, UserRecord, UserRepo,
    UserType,
};
use kamatta_backend::domain::user_operation_log::{
    UserOperation, UserOperationLogEntry, UserOperationLogRepo,
};
use kamatta_backend::entry::{DevMediaStorage, social_router};
use kamatta_backend::infra::crypto::{CsprngTokenGenerator, Sha256TokenHasher};
use kamatta_backend::infra::local_storage::LocalDiskMediaStorage;
use serde_json::{Value, json};
use tower::ServiceExt;

fn fixed_now() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 17, 14, 0, 0).single().expect("valid time")
}

struct FixedClock(DateTime<Utc>);
impl Clock for FixedClock {
    fn now(&self) -> DateTime<Utc> {
        self.0
    }
}

struct NoopVerifier;
#[async_trait]
impl IdTokenVerifier for NoopVerifier {
    async fn verify(&self, _id_token: &str) -> DomainResult<IdentityClaims> {
        Err(DomainError::Unauthorized)
    }
}

#[derive(Default)]
struct Store {
    tokens: HashMap<TokenHash, AutoLoginToken>,
    viewers: HashMap<UserId, PostViewer>,
    profiles: HashMap<UserId, StoredUserProfile>,
    posts: HashMap<PostId, StoredPostItem>,
    shares: HashMap<UserId, Vec<PostId>>,
    follows: HashSet<(UserId, UserId)>,
    user_notifs: HashSet<(UserId, UserId)>,
    notifications: Vec<StoredNotificationItem>,
    reports: Vec<(UserId, ReportTargetType, i64, i32, Option<String>)>,
    logs: Vec<(UserId, UserOperation, Option<String>)>,
}

struct MemRepos(Arc<Mutex<Store>>);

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
        let s = self.0.lock().expect("lock");
        Ok(s.viewers.contains_key(&user_id).then_some(UserAccountState::Active))
    }
    async fn find_latest_by_google_account(
        &self,
        _google_account_id: GoogleAccountId,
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
        Ok(Vec::new())
    }
    async fn unsuspend_by_user_id(&self, _user_id: UserId) -> DomainResult<bool> {
        Ok(false)
    }
}

#[async_trait]
impl AdminRepo for MemRepos {
    async fn find_status(&self, _admin_id: AdminId) -> DomainResult<Option<AdminStatus>> {
        Ok(None)
    }
    async fn find_by_id(&self, _admin_id: AdminId) -> DomainResult<Option<Admin>> {
        Ok(None)
    }
    async fn find_by_google_account(&self, _id: GoogleAccountId) -> DomainResult<Option<Admin>> {
        Ok(None)
    }
    async fn find_unlinked_by_email(&self, _email: &str) -> DomainResult<Option<Admin>> {
        Ok(None)
    }
    async fn exists_by_email(&self, _email: &str) -> DomainResult<bool> {
        Ok(false)
    }
    async fn list_all(&self) -> DomainResult<Vec<Admin>> {
        Ok(Vec::new())
    }
    async fn link_google_account(&self, _id: AdminId, _ga: GoogleAccountId) -> DomainResult<()> {
        Ok(())
    }
    async fn update_last_login_at(&self, _id: AdminId, _at: DateTime<Utc>) -> DomainResult<()> {
        Ok(())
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
    async fn find_by_hash(&self, hash: &TokenHash) -> DomainResult<Option<AutoLoginToken>> {
        Ok(self.0.lock().expect("lock").tokens.get(hash).cloned())
    }
    async fn insert(&self, token: &AutoLoginToken) -> DomainResult<()> {
        self.0.lock().expect("lock").tokens.insert(token.token_hash.clone(), token.clone());
        Ok(())
    }
    async fn delete_by_hash(&self, hash: &TokenHash) -> DomainResult<()> {
        self.0.lock().expect("lock").tokens.remove(hash);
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
        user_id: UserId,
        operation: UserOperation,
        detail: Option<&str>,
        _logged_at: DateTime<Utc>,
    ) -> DomainResult<()> {
        self.0.lock().expect("lock").logs.push((user_id, operation, detail.map(String::from)));
        Ok(())
    }
    async fn list_recent(
        &self,
        _limit: i64,
        _offset: i64,
    ) -> DomainResult<Vec<UserOperationLogEntry>> {
        Ok(Vec::new())
    }
}

#[async_trait]
impl PostRepo for MemRepos {
    async fn find_viewer(&self, user_id: UserId) -> DomainResult<Option<PostViewer>> {
        Ok(self.0.lock().expect("lock").viewers.get(&user_id).cloned())
    }
    async fn list_timeline(
        &self,
        _v: &PostViewer,
        _f: &PostFilter,
        _l: i64,
        _o: i64,
    ) -> DomainResult<Vec<StoredPostItem>> {
        Ok(Vec::new())
    }
    async fn list_following_timeline(
        &self,
        _v: &PostViewer,
        _ids: &[UserId],
        _f: &PostFilter,
        _l: i64,
        _o: i64,
    ) -> DomainResult<Vec<StoredPostItem>> {
        Ok(Vec::new())
    }
    async fn count_timeline(
        &self,
        _v: &PostViewer,
        _ids: Option<&[UserId]>,
        _f: &PostFilter,
    ) -> DomainResult<i64> {
        Ok(0)
    }
    async fn list_drafts(&self, _id: UserId) -> DomainResult<Vec<DraftItem>> {
        Ok(Vec::new())
    }
    async fn save_draft(
        &self,
        _id: UserId,
        _in: &SaveDraftInput,
        _now: DateTime<Utc>,
    ) -> DomainResult<Option<DraftItem>> {
        Ok(None)
    }
    async fn publish_new_post(
        &self,
        _id: UserId,
        _in: &CreatePostInput,
        _now: DateTime<Utc>,
    ) -> DomainResult<PostId> {
        Ok(PostId(1))
    }
    async fn publish_draft_post(
        &self,
        _id: UserId,
        _d: PostId,
        _in: &CreatePostInput,
        _now: DateTime<Utc>,
    ) -> DomainResult<Option<PostId>> {
        Ok(None)
    }
    async fn find_visible_post(
        &self,
        post_id: PostId,
        _viewer: &PostViewer,
    ) -> DomainResult<Option<StoredPostItem>> {
        Ok(self.0.lock().expect("lock").posts.get(&post_id).cloned())
    }
    async fn list_visible_comments(
        &self,
        _p: PostId,
        _v: &PostViewer,
    ) -> DomainResult<Vec<StoredPostItem>> {
        Ok(Vec::new())
    }
    async fn find_visible_post_meta(
        &self,
        _p: PostId,
        _v: &PostViewer,
    ) -> DomainResult<Option<VisiblePostMeta>> {
        Ok(None)
    }
    async fn create_comment(
        &self,
        _a: UserId,
        _p: &VisiblePostMeta,
        _b: &str,
        _now: DateTime<Utc>,
    ) -> DomainResult<PostId> {
        Ok(PostId(1))
    }
    async fn toggle_like(
        &self,
        _u: UserId,
        post_id: PostId,
        _now: DateTime<Utc>,
    ) -> DomainResult<LikeToggleOutcome> {
        Ok(LikeToggleOutcome { post_id, liked: true, like_count: 1 })
    }
    async fn toggle_share(
        &self,
        _u: UserId,
        post_id: PostId,
        _now: DateTime<Utc>,
    ) -> DomainResult<ShareToggleOutcome> {
        Ok(ShareToggleOutcome { post_id, shared: true, share_count: 1 })
    }
    async fn has_poll_option(&self, _p: PostId, _s: i32) -> DomainResult<bool> {
        Ok(false)
    }
    async fn vote_poll(
        &self,
        _u: UserId,
        _p: PostId,
        _s: i32,
        _now: DateTime<Utc>,
    ) -> DomainResult<(bool, PostPoll)> {
        Ok((false, PostPoll { options: vec![], total_votes: 0, my_vote: None }))
    }
    async fn find_post_for_delete(&self, _p: PostId) -> DomainResult<Option<PostDeleteTarget>> {
        Ok(None)
    }
    async fn soft_delete_post(
        &self,
        _p: PostId,
        _caller: Principal,
        _d: DateTime<Utc>,
    ) -> DomainResult<bool> {
        Ok(false)
    }
}

#[async_trait]
impl SocialProfileRepo for MemRepos {
    async fn find_active_profile(
        &self,
        user_id: UserId,
    ) -> DomainResult<Option<StoredUserProfile>> {
        Ok(self.0.lock().expect("lock").profiles.get(&user_id).cloned())
    }
    async fn list_author_posts(
        &self,
        author_id: UserId,
        viewer: &PostViewer,
        _limit: i64,
        _offset: i64,
    ) -> DomainResult<Vec<StoredPostItem>> {
        let s = self.0.lock().expect("lock");
        let mut items: Vec<StoredPostItem> = s
            .posts
            .values()
            .filter(|p| {
                p.author.user_id == author_id
                    && p.reply_to_id.is_none()
                    && viewer.can_view(
                        p.author.user_id,
                        p.visibility,
                        &p.visibility_department_ids,
                        None,
                    )
            })
            .cloned()
            .collect();
        items.sort_by(|a, b| b.is_pinned.cmp(&a.is_pinned).then(b.posted_at.cmp(&a.posted_at)));
        Ok(items)
    }
    async fn count_author_posts(
        &self,
        author_id: UserId,
        viewer: &PostViewer,
    ) -> DomainResult<i64> {
        Ok(self.list_author_posts(author_id, viewer, 100, 0).await?.len() as i64)
    }
    async fn list_shared_posts(
        &self,
        user_id: UserId,
        _viewer: &PostViewer,
        _limit: i64,
        _offset: i64,
    ) -> DomainResult<Vec<StoredPostItem>> {
        let s = self.0.lock().expect("lock");
        let ids = s.shares.get(&user_id).cloned().unwrap_or_default();
        Ok(ids.into_iter().filter_map(|id| s.posts.get(&id).cloned()).collect())
    }
    async fn find_post_for_author_action(
        &self,
        post_id: PostId,
        viewer: &PostViewer,
    ) -> DomainResult<Option<PostAuthorActionTarget>> {
        let s = self.0.lock().expect("lock");
        Ok(s.posts
            .get(&post_id)
            .filter(|p| {
                viewer.can_view(p.author.user_id, p.visibility, &p.visibility_department_ids, None)
            })
            .map(|p| PostAuthorActionTarget {
                post_id: p.post_id,
                author_id: p.author.user_id,
                reply_to_id: p.reply_to_id,
                is_pinned: p.is_pinned,
            }))
    }
    async fn update_post_body(
        &self,
        post_id: PostId,
        body: &str,
        updated_at: DateTime<Utc>,
    ) -> DomainResult<bool> {
        let mut s = self.0.lock().expect("lock");
        if let Some(p) = s.posts.get_mut(&post_id) {
            p.body = body.to_string();
            p.updated_at = Some(updated_at);
            return Ok(true);
        }
        Ok(false)
    }
    async fn toggle_post_pin(&self, post_id: PostId) -> DomainResult<Option<bool>> {
        let mut s = self.0.lock().expect("lock");
        if let Some(p) = s.posts.get_mut(&post_id) {
            p.is_pinned = !p.is_pinned;
            return Ok(Some(p.is_pinned));
        }
        Ok(None)
    }
    async fn update_profile(
        &self,
        user_id: UserId,
        input: &UpdateProfileInput,
    ) -> DomainResult<bool> {
        let mut s = self.0.lock().expect("lock");
        if let Some(pr) = s.profiles.get_mut(&user_id) {
            pr.display_name = input.display_name.clone();
            pr.grade = input.grade;
            pr.bio = input.bio.clone();
            pr.icon_url = input.icon_url.clone();
            pr.header_url = input.header_url.clone();
            return Ok(true);
        }
        Ok(false)
    }
}

#[async_trait]
impl FollowRepo for MemRepos {
    async fn list_follows(
        &self,
        target_user_id: UserId,
        viewer_id: UserId,
        tab: FollowTab,
        _filter: &FollowFilter,
        _limit: i64,
        _offset: i64,
    ) -> DomainResult<Vec<StoredFollowUser>> {
        let s = self.0.lock().expect("lock");
        let ids: Vec<UserId> = match tab {
            FollowTab::Following => {
                s.follows.iter().filter(|(f, _)| *f == target_user_id).map(|(_, t)| *t).collect()
            }
            FollowTab::Followers => {
                s.follows.iter().filter(|(_, t)| *t == target_user_id).map(|(f, _)| *f).collect()
            }
        };
        Ok(ids
            .into_iter()
            .filter_map(|id| s.profiles.get(&id))
            .map(|pr| StoredFollowUser {
                user_id: pr.user_id,
                display_name: pr.display_name.clone(),
                user_type: pr.user_type,
                college: pr.college.clone(),
                department_name: pr.department_name.clone(),
                grade: pr.grade,
                icon_url: pr.icon_url.clone(),
                is_following: s.follows.contains(&(viewer_id, pr.user_id)),
                is_followed_by: s.follows.contains(&(pr.user_id, viewer_id)),
            })
            .collect())
    }
    async fn find_relationship(
        &self,
        viewer_id: UserId,
        target_user_id: UserId,
    ) -> DomainResult<(bool, bool)> {
        let s = self.0.lock().expect("lock");
        Ok((
            s.follows.contains(&(viewer_id, target_user_id)),
            s.follows.contains(&(target_user_id, viewer_id)),
        ))
    }
    async fn toggle_follow(
        &self,
        follower_id: UserId,
        followee_id: UserId,
        now: DateTime<Utc>,
    ) -> DomainResult<FollowToggleOutcome> {
        let mut s = self.0.lock().expect("lock");
        let following = if s.follows.remove(&(follower_id, followee_id)) {
            if let Some(m) = s.profiles.get_mut(&follower_id) {
                m.following_count = (m.following_count - 1).max(0);
            }
            if let Some(o) = s.profiles.get_mut(&followee_id) {
                o.follower_count = (o.follower_count - 1).max(0);
            }
            false
        } else {
            s.follows.insert((follower_id, followee_id));
            if let Some(m) = s.profiles.get_mut(&follower_id) {
                m.following_count += 1;
            }
            if let Some(o) = s.profiles.get_mut(&followee_id) {
                o.follower_count += 1;
            }
            true
        };
        let follower_count = s.profiles.get(&followee_id).map(|p| p.follower_count).unwrap_or(0);
        // 実装と同じく、新規フォローの通知と操作ログも同じ呼び出しの中で書く(ADR-0086 の形 1)
        if following {
            let next_id = (s.notifications.len() + 1) as i64;
            let actor_name =
                s.profiles.get(&follower_id).map(|p| p.display_name.clone()).unwrap_or_default();
            s.notifications.push(StoredNotificationItem {
                notification_id: NotificationId(next_id),
                notification_kind: 4,
                detail: FOLLOW_NOTIFICATION_DETAIL.to_string(),
                was_read: false,
                created_at: now,
                actor: Some(NotificationActor {
                    user_id: follower_id,
                    display_name: actor_name,
                    user_type: UserType::Student,
                    icon_url: None,
                }),
                post_id: None,
                target_post_id: None,
                target_post_preview: None,
                reply_body: None,
                event_id: None,
                event_title: None,
            });
        }
        s.logs.push((
            follower_id,
            UserOperation::ToggleFollow,
            Some(follow_log_detail(following, followee_id)),
        ));
        Ok(FollowToggleOutcome { user_id: followee_id, following, follower_count })
    }
}

#[async_trait]
impl UserNotificationSettingRepo for MemRepos {
    async fn is_enabled(&self, setter_id: UserId, target_user_id: UserId) -> DomainResult<bool> {
        Ok(self.0.lock().expect("lock").user_notifs.contains(&(setter_id, target_user_id)))
    }
    async fn toggle(
        &self,
        setter_id: UserId,
        target_user_id: UserId,
        _now: DateTime<Utc>,
    ) -> DomainResult<bool> {
        let mut s = self.0.lock().expect("lock");
        if s.user_notifs.remove(&(setter_id, target_user_id)) {
            Ok(false)
        } else {
            s.user_notifs.insert((setter_id, target_user_id));
            Ok(true)
        }
    }
}

#[async_trait]
impl NotificationRepo for MemRepos {
    async fn list_and_mark_read(
        &self,
        _user_id: UserId,
        _filter: NotificationFilter,
        _limit: i64,
        _offset: i64,
    ) -> DomainResult<(Vec<StoredNotificationItem>, u64)> {
        let mut s = self.0.lock().expect("lock");
        let mut marked = 0u64;
        let mut out = Vec::new();
        for n in &mut s.notifications {
            out.push(n.clone());
            if !n.was_read {
                n.was_read = true;
                marked += 1;
            }
        }
        Ok((out, marked))
    }
}

#[async_trait]
impl ReportRepo for MemRepos {
    async fn find_target_preview(
        &self,
        viewer: &PostViewer,
        target_type: ReportTargetType,
        target_id: i64,
    ) -> DomainResult<Option<ReportTargetPreview>> {
        let s = self.0.lock().expect("lock");
        let already = s
            .reports
            .iter()
            .any(|(r, t, id, _, _)| *r == viewer.user_id && *t == target_type && *id == target_id);
        match target_type {
            ReportTargetType::Post => {
                Ok(s.posts.get(&PostId(target_id)).map(|p| ReportTargetPreview {
                    target_type,
                    target_id,
                    display_name: p.author.display_name.clone(),
                    user_type: Some(p.author.user_type),
                    summary: p.body.clone(),
                    occurred_at: Some(p.posted_at),
                    already_reported: already,
                }))
            }
            ReportTargetType::User => {
                Ok(s.profiles.get(&UserId(target_id)).map(|pr| ReportTargetPreview {
                    target_type,
                    target_id,
                    display_name: pr.display_name.clone(),
                    user_type: Some(pr.user_type),
                    summary: pr.department_name.clone().unwrap_or_default(),
                    occurred_at: None,
                    already_reported: already,
                }))
            }
            _ => Ok(None),
        }
    }
    async fn create_report(
        &self,
        reporter_id: UserId,
        input: &CreateReportInput,
        _reported_at: DateTime<Utc>,
    ) -> DomainResult<ReportId> {
        let mut s = self.0.lock().expect("lock");
        if s.reports.iter().any(|(r, t, id, _, _)| {
            *r == reporter_id && *t == input.target_type && *id == input.target_id
        }) {
            return Err(DomainError::Conflict("すでに通報済みです".into()));
        }
        let id = ReportId((s.reports.len() + 1) as i64);
        s.reports.push((
            reporter_id,
            input.target_type,
            input.target_id,
            input.reason.code(),
            input.detail.clone(),
        ));
        // 実装と同じく、操作ログも同じ呼び出しの中で書く(ADR-0086 の形 1)
        s.logs.push((reporter_id, UserOperation::CreateReport, Some(report_log_detail(id, input))));
        Ok(id)
    }
}

fn setup_router() -> (Router, String, String, std::path::PathBuf) {
    let store = Arc::new(Mutex::new(Store::default()));
    let hasher = Sha256TokenHasher;
    let tok1 = "u1-token-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    let tok2 = "u2-token-bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    let now = fixed_now();

    {
        let mut s = store.lock().expect("lock");
        for (uid, tok) in [(UserId(1), tok1), (UserId(2), tok2)] {
            let hash = hasher.hash(tok);
            s.tokens.insert(
                hash.clone(),
                AutoLoginToken {
                    token_hash: hash,
                    owner: Principal::User(uid),
                    logged_in_at: now,
                    expires_at: now + TimeDelta::days(30),
                },
            );
        }
        s.viewers.insert(
            UserId(1),
            PostViewer {
                user_id: UserId(1),
                user_type: UserType::Student,
                department_id: Some(DepartmentId(1)),
            },
        );
        s.viewers.insert(
            UserId(2),
            PostViewer {
                user_id: UserId(2),
                user_type: UserType::Student,
                department_id: Some(DepartmentId(2)),
            },
        );
        s.profiles.insert(
            UserId(1),
            StoredUserProfile {
                user_id: UserId(1),
                display_name: "田中 太郎".into(),
                user_type: UserType::Student,
                college: Some("ITカレッジ".into()),
                department_name: Some("AIシステム科".into()),
                grade: Some(2),
                bio: Some("よろしく".into()),
                icon_url: None,
                header_url: None,
                following_count: 0,
                follower_count: 0,
            },
        );
        s.profiles.insert(
            UserId(2),
            StoredUserProfile {
                user_id: UserId(2),
                display_name: "山田 花子".into(),
                user_type: UserType::Student,
                college: Some("デザインカレッジ".into()),
                department_name: Some("デザイン科".into()),
                grade: Some(1),
                bio: None,
                icon_url: None,
                header_url: None,
                following_count: 0,
                follower_count: 0,
            },
        );
        s.posts.insert(
            PostId(100),
            StoredPostItem {
                post_id: PostId(100),
                reply_to_id: None,
                author: PostAuthor {
                    user_id: UserId(1),
                    display_name: "田中 太郎".into(),
                    user_type: UserType::Student,
                    college: Some("ITカレッジ".into()),
                    department_name: Some("AIシステム科".into()),
                    grade: Some(2),
                    icon_url: None,
                },
                body: "テスト投稿".into(),
                place: None,
                visibility: PostVisibility::WholeCampus,
                visibility_department_ids: vec![],
                posted_at: now,
                updated_at: None,
                is_pinned: false,
                like_count: 0,
                share_count: 0,
                comment_count: 0,
                liked_by_me: false,
                shared_by_me: false,
                shared_by_display_name: None,
                media: vec![],
                poll: None,
            },
        );
        s.shares.insert(UserId(1), vec![PostId(100)]);
    }

    let repos = Arc::new(MemRepos(store));
    let clock = Arc::new(FixedClock(now));
    let token_gen = Arc::new(CsprngTokenGenerator);
    // テストごとに別のフォルダにする(並行に走るほかのテストの後片付けで消されないように)
    static NEXT_DIR: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let media_dir = std::env::temp_dir().join(format!(
        "kamatta-social-router-test-{}-{}",
        std::process::id(),
        NEXT_DIR.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    let local_storage =
        Arc::new(LocalDiskMediaStorage::new(media_dir.clone(), token_gen.clone(), clock.clone()));

    let auth = AuthDeps {
        verifier: Arc::new(NoopVerifier),
        google_accounts: repos.clone(),
        users: repos.clone(),
        admins: repos.clone(),
        auto_login_tokens: repos.clone(),
        user_operation_logs: repos.clone(),
        clock: clock.clone(),
        token_generator: token_gen.clone(),
        token_hasher: Arc::new(Sha256TokenHasher),
        allowed_hd: "g.neec.ac.jp".into(),
    };
    let social = SocialDeps {
        posts: repos.clone(),
        profiles: repos.clone(),
        follows: repos.clone(),
        user_notifications: repos.clone(),
        notifications: repos.clone(),
        reports: repos.clone(),
        media_storage: local_storage.clone(),
        token_generator: token_gen,
        user_operation_logs: repos,
        clock,
    };

    (
        social_router(auth, social, DevMediaStorage(Some(local_storage))),
        tok1.into(),
        tok2.into(),
        media_dir,
    )
}

async fn send_json(
    app: &Router,
    method: Method,
    uri: &str,
    token: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let builder = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::AUTHORIZATION, format!("Bearer {token}"));
    let req = match body {
        Some(v) => builder
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(v.to_string()))
            .expect("req"),
        None => builder.body(Body::empty()).expect("req"),
    };
    let res = app.clone().oneshot(req).await.expect("oneshot");
    let status = res.status();
    let bytes = res.into_body().collect().await.expect("body").to_bytes();
    let val = serde_json::from_slice(&bytes).unwrap_or_else(|_| json!({}));
    (status, val)
}

#[tokio::test]
async fn 交流機能の全14エンドポイントを入口から通して検証できる() {
    let (app, tok1, tok2, media_dir) = setup_router();

    // 1. GET /profile/me (sd19)
    let (st, me) = send_json(&app, Method::GET, "/profile/me", &tok1, None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(me["profile"]["display_name"], "田中 太郎");
    assert_eq!(me["posts"].as_array().expect("arr").len(), 1);

    // 2. GET /profile/me/shares (sd19)
    let (st, shares) = send_json(&app, Method::GET, "/profile/me/shares", &tok1, None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(shares["posts"].as_array().expect("arr").len(), 1);

    // 3. PATCH /posts/{id} (sd19)
    let (st, edited) = send_json(
        &app,
        Method::PATCH,
        "/posts/100",
        &tok1,
        Some(json!({ "body": "編集後の本文" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(edited["body"], "編集後の本文");
    assert_eq!(edited["is_edited"], true);

    // 4. POST /posts/{id}/pin (sd19)
    let (st, pinned) = send_json(&app, Method::POST, "/posts/100/pin", &tok1, None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(pinned["is_pinned"], true);

    // 5. GET /profile/me/edit (sd20)
    let (st, edit_info) = send_json(&app, Method::GET, "/profile/me/edit", &tok1, None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(edit_info["available_grades"], json!([1, 2, 3, 4]));

    // 6. POST /profile/me/media/upload-url + PUT /dev/media/upload/{token} (sd20)
    let (st, issued) = send_json(
        &app,
        Method::POST,
        "/profile/me/media/upload-url",
        &tok1,
        Some(json!({ "content_type": "image/png", "size_bytes": 12 })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let upload_url = issued["upload_url"].as_str().expect("upload_url");
    let storage_path = issued["storage_path"].as_str().expect("storage_path");
    let put_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PUT)
                .uri(upload_url)
                .header(header::CONTENT_TYPE, "image/png")
                .body(Body::from(b"png-12-bytes".to_vec()))
                .expect("put req"),
        )
        .await
        .expect("put res");
    assert_eq!(put_res.status(), StatusCode::OK);

    // 7. PATCH /profile/me (sd20)。画像はアップロードした保存先だけで、外の URL は 400
    let (st, _) = send_json(
        &app,
        Method::PATCH,
        "/profile/me",
        &tok1,
        Some(json!({
            "display_name": "田中 太郎改",
            "grade": 3,
            "bio": "写真サークルです",
            "icon_url": storage_path,
            "header_url": "https://example.com/h.jpg"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let (st, updated) = send_json(
        &app,
        Method::PATCH,
        "/profile/me",
        &tok1,
        Some(json!({
            "display_name": "田中 太郎改",
            "grade": 3,
            "bio": "写真サークルです",
            "icon_url": storage_path,
            "header_url": null
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(updated["display_name"], "田中 太郎改");
    assert_eq!(updated["grade"], 3);
    assert!(updated["icon_url"].as_str().expect("str").starts_with("/dev/media/files/"));

    // 8. POST /users/{id}/follow (sd21・sd22)
    let (st, fol) = send_json(&app, Method::POST, "/users/2/follow", &tok1, None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(fol["following"], true);
    assert_eq!(fol["follower_count"], 1);

    // 9. GET /users/{id}/follows (sd21)
    let (st, flist) =
        send_json(&app, Method::GET, "/users/1/follows?tab=following", &tok1, None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(flist["users"].as_array().expect("arr").len(), 1);
    assert_eq!(flist["users"][0]["user_id"], 2);

    // 10. POST /users/{id}/notification (sd22)
    let (st, bell) = send_json(&app, Method::POST, "/users/2/notification", &tok1, None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(bell["notify_enabled"], true);

    // 11. GET /users/{id}/profile (sd22)
    let (st, other) = send_json(&app, Method::GET, "/users/2/profile", &tok1, None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(other["is_following"], true);
    assert_eq!(other["notify_enabled"], true);

    // 12. GET /notifications (sd16)
    let (st, notifs) = send_json(&app, Method::GET, "/notifications?filter=all", &tok2, None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(notifs["notifications"].as_array().expect("arr").len(), 1);
    assert_eq!(notifs["marked_read_count"], 1);

    // 13. GET /reports/target (sd06)
    let (st, target) =
        send_json(&app, Method::GET, "/reports/target?target_type=post&target_id=100", &tok2, None)
            .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(target["already_reported"], false);

    // 14. POST /reports (sd06) + 重複 409
    let (st, rep) = send_json(
        &app,
        Method::POST,
        "/reports",
        &tok2,
        Some(json!({ "target_type": "post", "target_id": 100, "reason": 6, "detail": null })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    assert_eq!(rep["status"], "pending");

    let (st_dup, dup_body) = send_json(
        &app,
        Method::POST,
        "/reports",
        &tok2,
        Some(json!({ "target_type": "post", "target_id": 100, "reason": 1, "detail": null })),
    )
    .await;
    assert_eq!(st_dup, StatusCode::CONFLICT);
    assert!(dup_body["error"].as_str().expect("str").contains("すでに通報済みです"));

    let _ = std::fs::remove_dir_all(&media_dir);
}

#[tokio::test]
async fn 交流機能の入口は未ログイン401_自分自身400_見つからない404_他人の投稿403_不正な入力400を返す()
 {
    let (app, tok1, tok2, media_dir) = setup_router();

    // 未ログイン(トークンなし・不正トークン)は 401
    let req = Request::builder().uri("/profile/me").body(Body::empty()).expect("req");
    assert_eq!(app.clone().oneshot(req).await.expect("res").status(), StatusCode::UNAUTHORIZED);
    let (st, _) = send_json(&app, Method::GET, "/notifications", "bad-token", None).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);

    // 自分自身へのフォロー・ベル・ユーザー通報は 400(product-specs)
    let (st, _) = send_json(&app, Method::POST, "/users/1/follow", &tok1, None).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let (st, _) = send_json(&app, Method::POST, "/users/1/notification", &tok1, None).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let (st, _) =
        send_json(&app, Method::GET, "/reports/target?target_type=user&target_id=1", &tok1, None)
            .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    // いないユーザーは 404
    let (st, _) = send_json(&app, Method::GET, "/users/999/profile", &tok1, None).await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    let (st, _) = send_json(&app, Method::GET, "/users/999/follows", &tok1, None).await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    let (st, _) = send_json(&app, Method::POST, "/users/999/follow", &tok1, None).await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    let (st, _) =
        send_json(&app, Method::GET, "/reports/target?target_type=post&target_id=999", &tok1, None)
            .await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    // 他人の投稿の編集・固定は 403
    let (st, _) =
        send_json(&app, Method::PATCH, "/posts/100", &tok2, Some(json!({ "body": "乗っ取り" })))
            .await;
    assert_eq!(st, StatusCode::FORBIDDEN);
    let (st, _) = send_json(&app, Method::POST, "/posts/100/pin", &tok2, None).await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    // 不正な入力は 400: タブ・絞り込みの値、通報理由の範囲外、「その他」の詳細なし、名前が空
    let (st, _) = send_json(&app, Method::GET, "/users/1/follows?tab=bad", &tok1, None).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let (st, _) = send_json(&app, Method::GET, "/notifications?filter=bad", &tok1, None).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let (st, _) = send_json(
        &app,
        Method::POST,
        "/reports",
        &tok2,
        Some(json!({ "target_type": "post", "target_id": 100, "reason": 8 })),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let (st, _) = send_json(
        &app,
        Method::POST,
        "/reports",
        &tok2,
        Some(
            json!({ "target_type": "post", "target_id": 100, "reason": 7, "detail": " \u{3000}" }),
        ),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let (st, _) =
        send_json(&app, Method::PATCH, "/profile/me", &tok1, Some(json!({ "display_name": "  " })))
            .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    // 未アップロードの保存先は 400(ADR-0069 の stat で確かめる)
    let (st, _) = send_json(
        &app,
        Method::PATCH,
        "/profile/me",
        &tok1,
        Some(json!({ "display_name": "田中", "icon_url": "profiles/1/missing.png" })),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    let _ = std::fs::remove_dir_all(&media_dir);
}
