//! 入口から通す投稿機能(sd03・04・05・10・39・41)と開発専用ローカルメディア保存の全エンドポイント統合テスト。
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use chrono::{DateTime, TimeDelta, TimeZone, Utc};
use http_body_util::BodyExt;
use kamatta_backend::app::auth::AuthDeps;
use kamatta_backend::app::posts::PostsDeps;
use kamatta_backend::domain::admin::{Admin, AdminRepo, AdminStatus};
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
use kamatta_backend::domain::google_account::{GoogleAccount, GoogleAccountId, GoogleAccountRepo};
use kamatta_backend::domain::post::{
    CreatePostInput, DirectMessageUnreadRepo, DraftItem, FollowQueryRepo, LikeToggleOutcome,
    PollOptionItem, PostAuthor, PostDeleteTarget, PostFilter, PostId, PostNotificationRepo,
    PostPoll, PostRepo, PostViewer, PostVisibility, SaveDraftInput, ShareToggleOutcome,
    StoredPostItem, StoredPostMedia, VisiblePostMeta,
};
use kamatta_backend::domain::user::{
    NewUser, SuspendedUserAccount, UserAccount, UserAccountState, UserId, UserRecord, UserRepo,
    UserType,
};
use kamatta_backend::domain::user_operation_log::{
    UserOperation, UserOperationLogEntry, UserOperationLogRepo,
};
use kamatta_backend::entry::{DevMediaStorage, posts_router};
use kamatta_backend::infra::crypto::{CsprngTokenGenerator, Sha256TokenHasher};
use kamatta_backend::infra::local_storage::LocalDiskMediaStorage;
use serde_json::{Value, json};
use tower::ServiceExt;

fn fixed_now() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 17, 13, 0, 0).single().expect("valid time")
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

#[derive(Clone)]
struct MemPost {
    post_id: PostId,
    author_id: UserId,
    reply_to_id: Option<PostId>,
    body: String,
    place: Option<String>,
    visibility: PostVisibility,
    dept_ids: Vec<DepartmentId>,
    is_draft: bool,
    is_deleted: bool,
    posted_at: DateTime<Utc>,
    updated_at: Option<DateTime<Utc>>,
    like_count: i32,
    share_count: i32,
    media: Vec<StoredPostMedia>,
    poll_options: Vec<String>,
}

struct Store {
    tokens: HashMap<TokenHash, AutoLoginToken>,
    viewers: HashMap<UserId, (PostViewer, String, Option<i32>)>,
    departments: Vec<Department>,
    follows: HashMap<UserId, Vec<UserId>>,
    unread_dm: HashSet<UserId>,
    posts: Vec<MemPost>,
    likes: HashSet<(UserId, PostId)>,
    shares: HashSet<(UserId, PostId)>,
    votes: HashMap<(UserId, PostId), i32>,
    next_post_id: i64,
    user_logs: Vec<(UserId, UserOperation, Option<String>)>,
    admin_logs: Vec<(AdminId, AdminOperation, i64)>,
}

struct MemRepos(Arc<Mutex<Store>>);

impl MemRepos {
    fn parent_author(posts: &[MemPost], p: &MemPost) -> Option<UserId> {
        p.reply_to_id.and_then(|pid| {
            posts.iter().find(|x| x.post_id == pid && !x.is_deleted).map(|x| x.author_id)
        })
    }

    fn matches_filter(s: &Store, author_id: UserId, filter: &PostFilter) -> bool {
        let Some((v, _, grade)) = s.viewers.get(&author_id) else {
            return false;
        };
        if let Some(did) = filter.department_id
            && v.department_id != Some(did)
        {
            return false;
        }
        if let Some(g) = filter.grade
            && *grade != Some(g)
        {
            return false;
        }
        if let Some(col) = filter.college.as_deref() {
            let author_col = v.department_id.and_then(|did| {
                s.departments.iter().find(|d| d.department_id == did).map(|d| d.college.as_str())
            });
            if author_col != Some(col) {
                return false;
            }
        }
        true
    }

    fn to_stored(
        s: &Store,
        p: &MemPost,
        viewer: &PostViewer,
        shared_by: Option<String>,
    ) -> StoredPostItem {
        let comment_count = s
            .posts
            .iter()
            .filter(|c| c.reply_to_id == Some(p.post_id) && !c.is_deleted && !c.is_draft)
            .count() as i64;
        let poll = if p.poll_options.is_empty() {
            None
        } else {
            let mut total = 0i64;
            let options = p
                .poll_options
                .iter()
                .enumerate()
                .map(|(idx, text)| {
                    let so = (idx + 1) as i32;
                    let cnt = s
                        .votes
                        .iter()
                        .filter(|((_, pid), v)| *pid == p.post_id && **v == so)
                        .count() as i64;
                    total += cnt;
                    PollOptionItem { sort_order: so, option_text: text.clone(), vote_count: cnt }
                })
                .collect();
            Some(PostPoll {
                options,
                total_votes: total,
                my_vote: s.votes.get(&(viewer.user_id, p.post_id)).copied(),
            })
        };
        let (author_type, author_name, author_grade, author_dept) = s
            .viewers
            .get(&p.author_id)
            .map(|(v, name, g)| (v.user_type, name.clone(), *g, v.department_id))
            .unwrap_or((UserType::Student, "不明".into(), None, None));
        let dept_info =
            author_dept.and_then(|did| s.departments.iter().find(|d| d.department_id == did));
        StoredPostItem {
            post_id: p.post_id,
            reply_to_id: p.reply_to_id,
            author: PostAuthor {
                user_id: p.author_id,
                display_name: author_name,
                user_type: author_type,
                college: dept_info.map(|d| d.college.clone()),
                department_name: dept_info.map(|d| d.department_name.clone()),
                grade: author_grade,
                icon_url: None,
            },
            body: p.body.clone(),
            place: p.place.clone(),
            visibility: p.visibility,
            visibility_department_ids: p.dept_ids.clone(),
            posted_at: p.posted_at,
            updated_at: p.updated_at,
            is_pinned: false,
            like_count: p.like_count,
            share_count: p.share_count,
            comment_count,
            liked_by_me: s.likes.contains(&(viewer.user_id, p.post_id)),
            shared_by_me: s.shares.contains(&(viewer.user_id, p.post_id)),
            shared_by_display_name: shared_by,
            media: p.media.clone(),
            poll,
        }
    }
}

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
    async fn find_status(&self, admin_id: AdminId) -> DomainResult<Option<AdminStatus>> {
        Ok((admin_id == AdminId(99)).then_some(AdminStatus::Active))
    }
    async fn find_by_id(&self, admin_id: AdminId) -> DomainResult<Option<Admin>> {
        if admin_id == AdminId(99) {
            return Ok(Some(Admin {
                admin_id,
                google_account_id: Some(GoogleAccountId(101)),
                admin_email: "dev-admin@g.neec.ac.jp".into(),
                admin_name: "管理者".into(),
                image_url: None,
                admin_status: AdminStatus::Active,
                created_at: fixed_now(),
                last_login_at: None,
            }));
        }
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
impl DepartmentRepo for MemRepos {
    async fn find_by_student_number(
        &self,
        _student_number: &str,
    ) -> DomainResult<Option<DepartmentId>> {
        Ok(None)
    }
    async fn list_all(&self) -> DomainResult<Vec<Department>> {
        Ok(self.0.lock().expect("lock").departments.clone())
    }
    async fn existing_ids(&self, ids: &[DepartmentId]) -> DomainResult<Vec<DepartmentId>> {
        let s = self.0.lock().expect("lock");
        let valid: HashSet<DepartmentId> = s.departments.iter().map(|d| d.department_id).collect();
        Ok(ids.iter().copied().filter(|id| valid.contains(id)).collect())
    }
}

#[async_trait]
impl FollowQueryRepo for MemRepos {
    async fn list_followee_ids(&self, follower_id: UserId) -> DomainResult<Vec<UserId>> {
        Ok(self.0.lock().expect("lock").follows.get(&follower_id).cloned().unwrap_or_default())
    }
}

#[async_trait]
impl DirectMessageUnreadRepo for MemRepos {
    async fn has_unread(&self, user_id: UserId) -> DomainResult<bool> {
        Ok(self.0.lock().expect("lock").unread_dm.contains(&user_id))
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
impl UserOperationLogRepo for MemRepos {
    async fn record(
        &self,
        user_id: UserId,
        operation: UserOperation,
        detail: Option<&str>,
        _logged_at: DateTime<Utc>,
    ) -> DomainResult<()> {
        self.0.lock().expect("lock").user_logs.push((user_id, operation, detail.map(String::from)));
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
impl AdminOperationLogRepo for MemRepos {
    async fn record(
        &self,
        admin_id: AdminId,
        operation: AdminOperation,
        target_id: i64,
        _detail: Option<&str>,
        _logged_at: DateTime<Utc>,
    ) -> DomainResult<()> {
        self.0.lock().expect("lock").admin_logs.push((admin_id, operation, target_id));
        Ok(())
    }
    async fn list_recent(
        &self,
        _limit: i64,
        _offset: i64,
    ) -> DomainResult<Vec<AdminOperationLogEntry>> {
        Ok(Vec::new())
    }
}

#[async_trait]
impl PostRepo for MemRepos {
    async fn find_viewer(&self, user_id: UserId) -> DomainResult<Option<PostViewer>> {
        Ok(self.0.lock().expect("lock").viewers.get(&user_id).map(|(v, _, _)| v.clone()))
    }
    async fn list_timeline(
        &self,
        viewer: &PostViewer,
        filter: &PostFilter,
        limit: i64,
        offset: i64,
    ) -> DomainResult<Vec<StoredPostItem>> {
        let s = self.0.lock().expect("lock");
        Ok(s.posts
            .iter()
            .rev()
            .filter(|p| {
                !p.is_deleted
                    && !p.is_draft
                    && p.reply_to_id.is_none()
                    && viewer.can_view(p.author_id, p.visibility, &p.dept_ids, None)
                    && Self::matches_filter(&s, p.author_id, filter)
            })
            .skip(offset as usize)
            .take(limit as usize)
            .map(|p| Self::to_stored(&s, p, viewer, None))
            .collect())
    }
    async fn list_following_timeline(
        &self,
        viewer: &PostViewer,
        followee_ids: &[UserId],
        filter: &PostFilter,
        limit: i64,
        offset: i64,
    ) -> DomainResult<Vec<StoredPostItem>> {
        let s = self.0.lock().expect("lock");
        Ok(s.posts
            .iter()
            .rev()
            .filter(|p| {
                let from_followee = followee_ids.contains(&p.author_id)
                    || followee_ids.iter().any(|f| s.shares.contains(&(*f, p.post_id)));
                from_followee
                    && !p.is_deleted
                    && !p.is_draft
                    && p.reply_to_id.is_none()
                    && viewer.can_view(p.author_id, p.visibility, &p.dept_ids, None)
                    && Self::matches_filter(&s, p.author_id, filter)
            })
            .skip(offset as usize)
            .take(limit as usize)
            .map(|p| {
                let sharer = followee_ids
                    .iter()
                    .find(|f| s.shares.contains(&(**f, p.post_id)))
                    .and_then(|f| s.viewers.get(f).map(|(_, name, _)| name.clone()));
                Self::to_stored(&s, p, viewer, sharer)
            })
            .collect())
    }
    async fn count_timeline(
        &self,
        viewer: &PostViewer,
        followee_ids: Option<&[UserId]>,
        filter: &PostFilter,
    ) -> DomainResult<i64> {
        let s = self.0.lock().expect("lock");
        Ok(s.posts
            .iter()
            .filter(|p| {
                let follow_ok = followee_ids.is_none_or(|fs| {
                    fs.contains(&p.author_id)
                        || fs.iter().any(|f| s.shares.contains(&(*f, p.post_id)))
                });
                follow_ok
                    && !p.is_deleted
                    && !p.is_draft
                    && p.reply_to_id.is_none()
                    && viewer.can_view(p.author_id, p.visibility, &p.dept_ids, None)
                    && Self::matches_filter(&s, p.author_id, filter)
            })
            .count() as i64)
    }
    async fn list_drafts(&self, author_id: UserId) -> DomainResult<Vec<DraftItem>> {
        let s = self.0.lock().expect("lock");
        Ok(s.posts
            .iter()
            .filter(|p| p.author_id == author_id && p.is_draft && !p.is_deleted)
            .map(|p| DraftItem {
                post_id: p.post_id,
                body: p.body.clone(),
                place: p.place.clone(),
                visibility: p.visibility,
                visibility_department_ids: p.dept_ids.clone(),
                poll_options: p.poll_options.clone(),
                saved_at: p.posted_at,
            })
            .collect())
    }
    async fn save_draft(
        &self,
        author_id: UserId,
        input: &SaveDraftInput,
        now: DateTime<Utc>,
    ) -> DomainResult<Option<DraftItem>> {
        let mut s = self.0.lock().expect("lock");
        if let Some(did) = input.draft_id {
            let Some(p) = s.posts.iter_mut().find(|p| {
                p.post_id == did && p.author_id == author_id && p.is_draft && !p.is_deleted
            }) else {
                return Ok(None);
            };
            p.body = input.body.clone();
            p.place = input.place.clone();
            p.visibility = input.visibility;
            p.dept_ids = input.department_ids.clone();
            p.poll_options = input.poll_options.clone();
            p.posted_at = now;
            return Ok(Some(DraftItem {
                post_id: p.post_id,
                body: p.body.clone(),
                place: p.place.clone(),
                visibility: p.visibility,
                visibility_department_ids: p.dept_ids.clone(),
                poll_options: p.poll_options.clone(),
                saved_at: now,
            }));
        }
        s.next_post_id += 1;
        let id = PostId(s.next_post_id);
        s.posts.push(MemPost {
            post_id: id,
            author_id,
            reply_to_id: None,
            body: input.body.clone(),
            place: input.place.clone(),
            visibility: input.visibility,
            dept_ids: input.department_ids.clone(),
            is_draft: true,
            is_deleted: false,
            posted_at: now,
            updated_at: None,
            like_count: 0,
            share_count: 0,
            media: Vec::new(),
            poll_options: input.poll_options.clone(),
        });
        Ok(Some(DraftItem {
            post_id: id,
            body: input.body.clone(),
            place: input.place.clone(),
            visibility: input.visibility,
            visibility_department_ids: input.department_ids.clone(),
            poll_options: input.poll_options.clone(),
            saved_at: now,
        }))
    }
    async fn publish_new_post(
        &self,
        author_id: UserId,
        input: &CreatePostInput,
        now: DateTime<Utc>,
    ) -> DomainResult<PostId> {
        let mut s = self.0.lock().expect("lock");
        s.next_post_id += 1;
        let id = PostId(s.next_post_id);
        let media = input
            .media
            .as_ref()
            .map(|m| {
                m.storage_paths
                    .iter()
                    .enumerate()
                    .map(|(i, p)| StoredPostMedia {
                        sort_order: (i + 1) as i32,
                        file_kind: m.file_kind,
                        storage_path: p.clone(),
                    })
                    .collect()
            })
            .unwrap_or_default();
        s.posts.push(MemPost {
            post_id: id,
            author_id,
            reply_to_id: None,
            body: input.body.clone(),
            place: input.place.clone(),
            visibility: input.visibility,
            dept_ids: input.department_ids.clone(),
            is_draft: false,
            is_deleted: false,
            posted_at: now,
            updated_at: None,
            like_count: 0,
            share_count: 0,
            media,
            poll_options: input.poll_options.clone(),
        });
        s.user_logs.push((
            author_id,
            UserOperation::CreatePost,
            Some(kamatta_backend::domain::post::post_log_detail(id)),
        ));
        Ok(id)
    }
    async fn publish_draft_post(
        &self,
        author_id: UserId,
        draft_id: PostId,
        input: &CreatePostInput,
        now: DateTime<Utc>,
    ) -> DomainResult<Option<PostId>> {
        let mut s = self.0.lock().expect("lock");
        let Some(p) = s.posts.iter_mut().find(|p| {
            p.post_id == draft_id && p.author_id == author_id && p.is_draft && !p.is_deleted
        }) else {
            return Ok(None);
        };
        p.is_draft = false;
        p.body = input.body.clone();
        p.place = input.place.clone();
        p.visibility = input.visibility;
        p.dept_ids = input.department_ids.clone();
        p.posted_at = now;
        p.poll_options = input.poll_options.clone();
        s.user_logs.push((
            author_id,
            UserOperation::CreatePost,
            Some(kamatta_backend::domain::post::post_log_detail(draft_id)),
        ));
        Ok(Some(draft_id))
    }
    async fn find_visible_post(
        &self,
        post_id: PostId,
        viewer: &PostViewer,
    ) -> DomainResult<Option<StoredPostItem>> {
        let s = self.0.lock().expect("lock");
        let Some(p) = s.posts.iter().find(|p| p.post_id == post_id && !p.is_deleted && !p.is_draft)
        else {
            return Ok(None);
        };
        if !viewer.can_view(
            p.author_id,
            p.visibility,
            &p.dept_ids,
            Self::parent_author(&s.posts, p),
        ) {
            return Ok(None);
        }
        Ok(Some(Self::to_stored(&s, p, viewer, None)))
    }
    async fn list_visible_comments(
        &self,
        parent_post_id: PostId,
        viewer: &PostViewer,
    ) -> DomainResult<Vec<StoredPostItem>> {
        let s = self.0.lock().expect("lock");
        Ok(s.posts
            .iter()
            .filter(|p| {
                p.reply_to_id == Some(parent_post_id)
                    && !p.is_deleted
                    && !p.is_draft
                    && viewer.can_view(
                        p.author_id,
                        p.visibility,
                        &p.dept_ids,
                        Self::parent_author(&s.posts, p),
                    )
            })
            .map(|p| Self::to_stored(&s, p, viewer, None))
            .collect())
    }
    async fn find_visible_post_meta(
        &self,
        post_id: PostId,
        viewer: &PostViewer,
    ) -> DomainResult<Option<VisiblePostMeta>> {
        let s = self.0.lock().expect("lock");
        let Some(p) = s.posts.iter().find(|p| p.post_id == post_id && !p.is_deleted && !p.is_draft)
        else {
            return Ok(None);
        };
        if !viewer.can_view(
            p.author_id,
            p.visibility,
            &p.dept_ids,
            Self::parent_author(&s.posts, p),
        ) {
            return Ok(None);
        }
        Ok(Some(VisiblePostMeta {
            post_id: p.post_id,
            reply_to_id: p.reply_to_id,
            author_id: p.author_id,
            visibility: p.visibility,
            visibility_department_ids: p.dept_ids.clone(),
        }))
    }
    async fn create_comment(
        &self,
        author_id: UserId,
        parent: &VisiblePostMeta,
        body: &str,
        now: DateTime<Utc>,
    ) -> DomainResult<PostId> {
        let mut s = self.0.lock().expect("lock");
        s.next_post_id += 1;
        let id = PostId(s.next_post_id);
        s.posts.push(MemPost {
            post_id: id,
            author_id,
            reply_to_id: Some(parent.post_id),
            body: body.to_string(),
            place: None,
            visibility: parent.visibility,
            dept_ids: parent.visibility_department_ids.clone(),
            is_draft: false,
            is_deleted: false,
            posted_at: now,
            updated_at: None,
            like_count: 0,
            share_count: 0,
            media: Vec::new(),
            poll_options: Vec::new(),
        });
        Ok(id)
    }
    async fn toggle_like(
        &self,
        user_id: UserId,
        post_id: PostId,
        _now: DateTime<Utc>,
    ) -> DomainResult<LikeToggleOutcome> {
        let mut s = self.0.lock().expect("lock");
        let liked = if s.likes.remove(&(user_id, post_id)) {
            let p = s.posts.iter_mut().find(|p| p.post_id == post_id).expect("post");
            p.like_count = (p.like_count - 1).max(0);
            false
        } else {
            s.likes.insert((user_id, post_id));
            let p = s.posts.iter_mut().find(|p| p.post_id == post_id).expect("post");
            p.like_count += 1;
            true
        };
        let cnt = s.posts.iter().find(|p| p.post_id == post_id).expect("post").like_count;
        Ok(LikeToggleOutcome { post_id, liked, like_count: cnt })
    }
    async fn toggle_share(
        &self,
        user_id: UserId,
        post_id: PostId,
        _now: DateTime<Utc>,
    ) -> DomainResult<ShareToggleOutcome> {
        let mut s = self.0.lock().expect("lock");
        let shared = if s.shares.remove(&(user_id, post_id)) {
            let p = s.posts.iter_mut().find(|p| p.post_id == post_id).expect("post");
            p.share_count = (p.share_count - 1).max(0);
            false
        } else {
            s.shares.insert((user_id, post_id));
            let p = s.posts.iter_mut().find(|p| p.post_id == post_id).expect("post");
            p.share_count += 1;
            true
        };
        let cnt = s.posts.iter().find(|p| p.post_id == post_id).expect("post").share_count;
        Ok(ShareToggleOutcome { post_id, shared, share_count: cnt })
    }
    async fn has_poll_option(&self, post_id: PostId, sort_order: i32) -> DomainResult<bool> {
        let s = self.0.lock().expect("lock");
        Ok(s.posts
            .iter()
            .find(|p| p.post_id == post_id)
            .is_some_and(|p| sort_order >= 1 && (sort_order as usize) <= p.poll_options.len()))
    }
    async fn vote_poll(
        &self,
        user_id: UserId,
        post_id: PostId,
        sort_order: i32,
        _now: DateTime<Utc>,
    ) -> DomainResult<(bool, PostPoll)> {
        let mut s = self.0.lock().expect("lock");
        let inserted = match s.votes.entry((user_id, post_id)) {
            std::collections::hash_map::Entry::Vacant(e) => {
                e.insert(sort_order);
                true
            }
            std::collections::hash_map::Entry::Occupied(_) => false,
        };
        let viewer = s.viewers.get(&user_id).expect("viewer").0.clone();
        let post = s.posts.iter().find(|p| p.post_id == post_id).expect("post");
        let poll = Self::to_stored(&s, post, &viewer, None).poll.expect("poll");
        Ok((inserted, poll))
    }
    async fn find_post_for_delete(
        &self,
        post_id: PostId,
    ) -> DomainResult<Option<PostDeleteTarget>> {
        let s = self.0.lock().expect("lock");
        let Some(p) = s.posts.iter().find(|p| p.post_id == post_id && !p.is_deleted) else {
            return Ok(None);
        };
        Ok(Some(PostDeleteTarget {
            post_id: p.post_id,
            author_id: p.author_id,
            visibility: p.visibility,
            visibility_department_ids: p.dept_ids.clone(),
            parent_author_id: Self::parent_author(&s.posts, p),
            is_draft: p.is_draft,
        }))
    }
    async fn soft_delete_post(
        &self,
        post_id: PostId,
        caller: Principal,
        _deleted_at: DateTime<Utc>,
    ) -> DomainResult<bool> {
        let mut s = self.0.lock().expect("lock");
        let mut found = false;
        for p in &mut s.posts {
            if (p.post_id == post_id || p.reply_to_id == Some(post_id)) && !p.is_deleted {
                p.is_deleted = true;
                if p.post_id == post_id {
                    found = true;
                }
            }
        }
        if found {
            match caller {
                Principal::User(uid) => {
                    s.user_logs.push((
                        uid,
                        UserOperation::DeletePost,
                        Some(kamatta_backend::domain::post::post_log_detail(post_id)),
                    ));
                }
                Principal::Admin(admin_id) => {
                    s.admin_logs.push((admin_id, AdminOperation::DeletePost, post_id.0));
                }
            }
        }
        Ok(found)
    }
}

struct Harness {
    router: Router,
    store: Arc<Mutex<Store>>,
    tok_u1: String,
    tok_u2: String,
    tok_staff: String,
    tok_admin: String,
    media_dir: std::path::PathBuf,
}

impl Drop for Harness {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.media_dir);
    }
}

fn setup_harness() -> Harness {
    let now = fixed_now();
    let hasher = Sha256TokenHasher;
    let tok_u1 = "1".repeat(64);
    let tok_u2 = "2".repeat(64);
    let tok_staff = "3".repeat(64);
    let tok_admin = "9".repeat(64);

    let mut tokens = HashMap::new();
    for (raw, principal) in [
        (&tok_u1, Principal::User(UserId(1))),
        (&tok_u2, Principal::User(UserId(2))),
        (&tok_staff, Principal::User(UserId(3))),
        (&tok_admin, Principal::Admin(AdminId(99))),
    ] {
        let h = hasher.hash(raw);
        tokens.insert(h.clone(), AutoLoginToken::issue(h, principal, now));
    }

    let mut viewers = HashMap::new();
    viewers.insert(
        UserId(1),
        (
            PostViewer {
                user_id: UserId(1),
                user_type: UserType::Student,
                department_id: Some(DepartmentId(1)),
            },
            "山田 花子".into(),
            Some(2),
        ),
    );
    viewers.insert(
        UserId(2),
        (
            PostViewer {
                user_id: UserId(2),
                user_type: UserType::Student,
                department_id: Some(DepartmentId(2)),
            },
            "佐藤 健".into(),
            Some(1),
        ),
    );
    viewers.insert(
        UserId(3),
        (
            PostViewer { user_id: UserId(3), user_type: UserType::Staff, department_id: None },
            "鈴木 先生".into(),
            None,
        ),
    );

    let mut follows = HashMap::new();
    follows.insert(UserId(2), vec![UserId(1)]);

    let mut unread_dm = HashSet::new();
    unread_dm.insert(UserId(1));

    let store = Arc::new(Mutex::new(Store {
        tokens,
        viewers,
        departments: vec![
            Department {
                department_id: DepartmentId(1),
                college: "ITカレッジ".into(),
                department_name: "ITスペシャリスト科".into(),
            },
            Department {
                department_id: DepartmentId(2),
                college: "デザインカレッジ".into(),
                department_name: "グラフィックデザイン科".into(),
            },
        ],
        follows,
        unread_dm,
        posts: Vec::new(),
        likes: HashSet::new(),
        shares: HashSet::new(),
        votes: HashMap::new(),
        next_post_id: 0,
        user_logs: Vec::new(),
        admin_logs: Vec::new(),
    }));
    let repos = Arc::new(MemRepos(store.clone()));
    let clock: Arc<dyn Clock> = Arc::new(FixedClock(now));
    let token_gen: Arc<dyn TokenGenerator> = Arc::new(CsprngTokenGenerator);
    let media_dir = std::env::temp_dir().join(format!(
        "kamatta-posts-router-test-{}",
        RawToken::new(token_gen.generate().expect("tok").into_inner()).expect("raw").as_str()
    ));
    let local_media =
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
    let posts = PostsDeps {
        posts: repos.clone(),
        departments: repos.clone(),
        follows: repos.clone(),
        direct_messages: repos.clone(),
        notifications: repos.clone(),
        media_storage: local_media.clone(),
        token_generator: token_gen,
        user_operation_logs: repos,
        clock,
    };
    let router = posts_router(auth, posts, DevMediaStorage(Some(local_media)));
    Harness { router, store, tok_u1, tok_u2, tok_staff, tok_admin, media_dir }
}

async fn send_json(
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
    let json = serde_json::from_slice(&bytes).unwrap_or_else(|_| json!({}));
    (status, json)
}

#[tokio::test]
async fn 投稿機能の全エンドポイントを入口から通して検証できる() {
    let h = setup_harness();

    // 未認証は 401、管理者が利用者専用エンドポイントを叩くと 403
    let (st, _) = send_json(&h.router, Method::GET, "/posts", None, None).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
    let (st, _) = send_json(&h.router, Method::GET, "/posts", Some(&h.tok_admin), None).await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    // 1. GET /departments (sd04・sd10)
    let (st, body) = send_json(&h.router, Method::GET, "/departments", Some(&h.tok_u1), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(body["departments"].as_array().expect("depts").len(), 2);
    assert_eq!(body["grades"], json!([1, 2, 3, 4]));

    // 2. POST /posts/media/upload-urls → PUT /dev/media/upload/{token} → POST /posts → GET /dev/media/files/{token}
    let (st, up) = send_json(
        &h.router,
        Method::POST,
        "/posts/media/upload-urls",
        Some(&h.tok_u1),
        Some(json!({
            "file_kind": "photo",
            "files": [{ "content_type": "image/png", "size_bytes": 12 }]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let upload_url = up["uploads"][0]["upload_url"].as_str().expect("upload_url");
    let storage_path = up["uploads"][0]["storage_path"].as_str().expect("storage_path");

    let put_res = h
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PUT)
                .uri(upload_url)
                .body(Body::from(b"png-bytes-ok".as_slice()))
                .expect("put"),
        )
        .await
        .expect("put res");
    assert_eq!(put_res.status(), StatusCode::OK);

    // 3. POST /posts (学科 1 限定 + 写真 + アンケート)
    let (st, created) = send_json(
        &h.router,
        Method::POST,
        "/posts",
        Some(&h.tok_u1),
        Some(json!({
            "body": "IT科だけの写真付き投稿",
            "visibility": "selected_departments",
            "department_ids": [1],
            "place": "3号館",
            "media": { "file_kind": "photo", "storage_paths": [storage_path] },
            "poll_options": ["行く", "行かない"]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let post_id = created["post_id"].as_i64().expect("post_id");
    assert_eq!(created["is_edited"], false);
    assert_eq!(created["can_delete"], true);
    let download_url = created["media"][0]["url"].as_str().expect("dl url");

    // 署名付き閲覧 URL で画像を読み出せる
    let dl_res = h
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(download_url)
                .body(Body::empty())
                .expect("get"),
        )
        .await
        .expect("dl res");
    assert_eq!(dl_res.status(), StatusCode::OK);
    let dl_bytes = dl_res.into_body().collect().await.expect("bytes").to_bytes();
    assert_eq!(&dl_bytes[..], b"png-bytes-ok");

    // 4. 公開範囲強制: 学科 2 の u2 はタイムライン・フォロー中・件数・詳細・コメント・いいね・共有・投票・削除すべて不可(404)
    let (st, tl2) = send_json(&h.router, Method::GET, "/posts", Some(&h.tok_u2), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(tl2["posts"], json!([]));
    let (st, ftl2) =
        send_json(&h.router, Method::GET, "/posts/following", Some(&h.tok_u2), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(ftl2["posts"], json!([]));
    let (st, cnt2) =
        send_json(&h.router, Method::GET, "/posts/count?tab=all", Some(&h.tok_u2), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(cnt2["count"], 0);

    for (m, path, payload) in [
        (Method::GET, format!("/posts/{post_id}"), None),
        (Method::POST, format!("/posts/{post_id}/comments"), Some(json!({ "body": "x" }))),
        (Method::POST, format!("/posts/{post_id}/like"), None),
        (Method::POST, format!("/posts/{post_id}/share"), None),
        (Method::POST, format!("/posts/{post_id}/poll/vote"), Some(json!({ "sort_order": 1 }))),
        (Method::DELETE, format!("/posts/{post_id}"), None),
    ] {
        let (st, _) = send_json(&h.router, m, &path, Some(&h.tok_u2), payload).await;
        assert_eq!(st, StatusCode::NOT_FOUND, "範囲外ユーザーは {path} で 404 になるべき");
    }

    // 5. 教職員は全件見られ、コメント・いいね・共有・投票ができる
    let (st, detail_s) =
        send_json(&h.router, Method::GET, &format!("/posts/{post_id}"), Some(&h.tok_staff), None)
            .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(detail_s["post"]["post_id"], post_id);

    let (st, cmt) = send_json(
        &h.router,
        Method::POST,
        &format!("/posts/{post_id}/comments"),
        Some(&h.tok_staff),
        Some(json!({ "body": "了解です" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    assert_eq!(cmt["visibility"], "selected_departments");
    assert_eq!(cmt["visibility_department_ids"], json!([1]));

    let (st, liked) = send_json(
        &h.router,
        Method::POST,
        &format!("/posts/{post_id}/like"),
        Some(&h.tok_staff),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(liked, json!({ "post_id": post_id, "liked": true, "like_count": 1 }));

    let (st, shared) = send_json(
        &h.router,
        Method::POST,
        &format!("/posts/{post_id}/share"),
        Some(&h.tok_staff),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(shared, json!({ "post_id": post_id, "shared": true, "share_count": 1 }));

    let (st, voted) = send_json(
        &h.router,
        Method::POST,
        &format!("/posts/{post_id}/poll/vote"),
        Some(&h.tok_staff),
        Some(json!({ "sort_order": 1 })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(voted["already_voted"], false);
    assert_eq!(voted["poll"]["total_votes"], 1);
    assert_eq!(voted["poll"]["my_vote"], 1);

    // 6. 絞り込み + 未読 DM フラグ(sd03・sd10)
    let (st, tl1) = send_json(
        &h.router,
        Method::GET,
        "/posts?college=IT%E3%82%AB%E3%83%AC%E3%83%83%E3%82%B8&grade=2",
        Some(&h.tok_u1),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(tl1["has_unread_dm"], true);
    assert_eq!(tl1["posts"].as_array().expect("posts").len(), 1);

    let (st, cnt_grade1) =
        send_json(&h.router, Method::GET, "/posts/count?grade=1", Some(&h.tok_u1), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(cnt_grade1["count"], 0);

    // 7. 下書き保存・一覧・公開(sd04)
    let (st, draft) = send_json(
        &h.router,
        Method::POST,
        "/posts/drafts",
        Some(&h.tok_u1),
        Some(json!({
            "body": "下書き",
            "visibility": "whole_campus",
            "department_ids": [],
            "poll_options": ["はい", "いいえ"]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let draft_id = draft["post_id"].as_i64().expect("draft_id");

    let (st, drafts) =
        send_json(&h.router, Method::GET, "/posts/drafts", Some(&h.tok_u1), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(drafts["drafts"].as_array().expect("drafts").len(), 1);

    let (st, pub_draft) = send_json(
        &h.router,
        Method::POST,
        "/posts",
        Some(&h.tok_u1),
        Some(json!({
            "draft_id": draft_id,
            "body": "下書きを公開",
            "visibility": "whole_campus",
            "department_ids": []
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    assert_eq!(pub_draft["post_id"], draft_id);
    assert_eq!(pub_draft["is_edited"], false);

    // 8. 編集済み表示(updated_at が入っていれば is_edited = true)
    {
        let mut s = h.store.lock().expect("lock");
        let p = s.posts.iter_mut().find(|p| p.post_id == PostId(draft_id)).expect("post");
        p.updated_at = Some(fixed_now() + TimeDelta::minutes(5));
    }
    let (st, edited_detail) =
        send_json(&h.router, Method::GET, &format!("/posts/{draft_id}"), Some(&h.tok_u2), None)
            .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(edited_detail["post"]["is_edited"], true);

    // 9. sd41: 管理者による削除は 200 で管理者操作ログ(10)に記録、本人削除も 200
    let (st, del_admin) = send_json(
        &h.router,
        Method::DELETE,
        &format!("/posts/{post_id}"),
        Some(&h.tok_admin),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(del_admin["status"], "deleted");
    assert_eq!(
        h.store.lock().expect("lock").admin_logs,
        vec![(AdminId(99), AdminOperation::DeletePost, post_id)]
    );

    let (st, _) =
        send_json(&h.router, Method::DELETE, &format!("/posts/{draft_id}"), Some(&h.tok_u1), None)
            .await;
    assert_eq!(st, StatusCode::OK);
    let (st, _) =
        send_json(&h.router, Method::GET, &format!("/posts/{draft_id}"), Some(&h.tok_u1), None)
            .await;
    assert_eq!(st, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn 置いていない添付の投稿とコメントへのコメントは入口で400になる() {
    let h = setup_harness();

    // アップロード URL だけ発行して PUT しないまま投稿する → 400(保存もしない)
    let (st, up) = send_json(
        &h.router,
        Method::POST,
        "/posts/media/upload-urls",
        Some(&h.tok_u1),
        Some(json!({
            "file_kind": "photo",
            "files": [{ "content_type": "image/jpeg", "size_bytes": 12 }]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let storage_path = up["uploads"][0]["storage_path"].as_str().expect("storage_path");
    let (st, _) = send_json(
        &h.router,
        Method::POST,
        "/posts",
        Some(&h.tok_u1),
        Some(json!({
            "body": "写真を置き忘れた投稿",
            "visibility": "whole_campus",
            "department_ids": [],
            "media": { "file_kind": "photo", "storage_paths": [storage_path] },
            "poll_options": []
        })),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let (st, tl) = send_json(&h.router, Method::GET, "/posts", Some(&h.tok_u1), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(tl["posts"].as_array().expect("posts").len(), 0);

    // コメントへのコメント → 400
    let (st, post) = send_json(
        &h.router,
        Method::POST,
        "/posts",
        Some(&h.tok_u1),
        Some(json!({
            "body": "全学向け",
            "visibility": "whole_campus",
            "department_ids": [],
            "poll_options": []
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let post_id = post["post_id"].as_i64().expect("post_id");
    let (st, comment) = send_json(
        &h.router,
        Method::POST,
        &format!("/posts/{post_id}/comments"),
        Some(&h.tok_u2),
        Some(json!({ "body": "コメント" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let comment_id = comment["post_id"].as_i64().expect("comment_id");
    let (st, _) = send_json(
        &h.router,
        Method::POST,
        &format!("/posts/{comment_id}/comments"),
        Some(&h.tok_u1),
        Some(json!({ "body": "返信の返信" })),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
}
