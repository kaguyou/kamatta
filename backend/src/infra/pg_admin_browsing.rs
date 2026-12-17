//! sd27(管理者検索)・sd28(管理者タイムライン)の PostgreSQL 実装。
//! 管理者は公開範囲の制限(選んだ学科だけ)を含め削除済み・下書き以外の全投稿を閲覧できる。
use std::collections::HashMap;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::PgPool;

use crate::domain::admin_browsing::{
    AdminBrowsingRepo, AdminSearchUserItem, AdminUserState, StoredAdminPostItem,
};
use crate::domain::error::DomainResult;
use crate::domain::google_account::UserStatus;
use crate::domain::media::MediaKind;
use crate::domain::post::{
    PollOptionItem, PostAuthor, PostId, PostPoll, PostVisibility, StoredPostMedia,
};
use crate::domain::user::{UserId, UserType};
use crate::infra::db_err;

pub struct PgAdminBrowsingRepo {
    pool: PgPool,
}

impl PgAdminBrowsingRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

fn escape_like_pattern(keyword: &str) -> String {
    let mut out = String::with_capacity(keyword.len() + 2);
    out.push('%');
    for ch in keyword.chars() {
        if matches!(ch, '\\' | '%' | '_') {
            out.push('\\');
        }
        out.push(ch);
    }
    out.push('%');
    out
}

#[derive(sqlx::FromRow)]
struct AdminSearchUserRow {
    user_id: i64,
    display_name: Option<String>,
    google_email: String,
    user_type: i32,
    student_number: Option<String>,
    generation: i32,
    college: Option<String>,
    department_name: Option<String>,
    grade: Option<i32>,
    bio: Option<String>,
    user_status: i32,
    is_deleted: bool,
    suspend_reason: Option<String>,
    suspended_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
}

#[derive(sqlx::FromRow)]
struct AdminPostRow {
    post_id: i64,
    reply_to_id: Option<i64>,
    author_id: i64,
    author_display_name: Option<String>,
    author_user_type: i32,
    author_college: Option<String>,
    author_department_name: Option<String>,
    author_grade: Option<i32>,
    author_icon_url: Option<String>,
    author_email: String,
    author_user_status: i32,
    author_is_deleted: bool,
    post_body: String,
    post_place: Option<String>,
    visibility: i32,
    posted_at: DateTime<Utc>,
    updated_at: Option<DateTime<Utc>>,
    is_pinned: bool,
    like_count: i32,
    share_count: i32,
    comment_count: i64,
}

#[derive(sqlx::FromRow)]
struct VisibilityDeptRow {
    post_id: i64,
    department_name: String,
}

#[derive(sqlx::FromRow)]
struct PostMediaRow {
    post_id: i64,
    sort_order: i32,
    file_kind: i32,
    file_url: String,
}

#[derive(sqlx::FromRow)]
struct PollOptionRow {
    post_id: i64,
    sort_order: i32,
    option_text: String,
    vote_count: i64,
}

impl PgAdminBrowsingRepo {
    async fn hydrate_posts(
        &self,
        rows: Vec<AdminPostRow>,
    ) -> DomainResult<Vec<StoredAdminPostItem>> {
        if rows.is_empty() {
            return Ok(Vec::new());
        }
        let post_ids: Vec<i64> = rows.iter().map(|r| r.post_id).collect();

        let dept_rows = sqlx::query_as::<_, VisibilityDeptRow>(
            "SELECT pvt.post_id, d.department_name
               FROM post_visibility_targets pvt
               JOIN departments d ON d.department_id = pvt.department_id
              WHERE pvt.post_id = ANY($1)
              ORDER BY pvt.post_id ASC, d.department_id ASC",
        )
        .bind(&post_ids)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        let mut depts_map: HashMap<i64, Vec<String>> = HashMap::new();
        for d in dept_rows {
            depts_map.entry(d.post_id).or_default().push(d.department_name);
        }

        let media_rows = sqlx::query_as::<_, PostMediaRow>(
            "SELECT post_id, sort_order, file_kind, file_url
               FROM post_media_files
              WHERE post_id = ANY($1)
              ORDER BY post_id ASC, sort_order ASC",
        )
        .bind(&post_ids)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        let mut media_map: HashMap<i64, Vec<StoredPostMedia>> = HashMap::new();
        for m in media_rows {
            media_map.entry(m.post_id).or_default().push(StoredPostMedia {
                sort_order: m.sort_order,
                file_kind: MediaKind::try_from(m.file_kind)?,
                storage_path: m.file_url,
            });
        }

        let poll_rows = sqlx::query_as::<_, PollOptionRow>(
            "SELECT po.post_id,
                    po.sort_order,
                    po.option_text,
                    COUNT(pv.user_id)::BIGINT AS vote_count
               FROM poll_options po
               LEFT JOIN poll_votes pv
                 ON pv.post_id = po.post_id
                AND pv.sort_order = po.sort_order
                AND pv.is_deleted = false
              WHERE po.post_id = ANY($1)
              GROUP BY po.post_id, po.sort_order, po.option_text
              ORDER BY po.post_id ASC, po.sort_order ASC",
        )
        .bind(&post_ids)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        let mut poll_map: HashMap<i64, Vec<PollOptionItem>> = HashMap::new();
        for opt in poll_rows {
            poll_map.entry(opt.post_id).or_default().push(PollOptionItem {
                sort_order: opt.sort_order,
                option_text: opt.option_text,
                vote_count: opt.vote_count,
            });
        }

        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            let poll = poll_map.remove(&r.post_id).map(|options| {
                let total_votes = options.iter().map(|o| o.vote_count).sum();
                PostPoll { options, total_votes, my_vote: None }
            });
            out.push(StoredAdminPostItem {
                post_id: PostId(r.post_id),
                reply_to_id: r.reply_to_id.map(PostId),
                author: PostAuthor {
                    user_id: UserId(r.author_id),
                    display_name: r
                        .author_display_name
                        .unwrap_or_else(|| format!("ユーザー #{}", r.author_id)),
                    user_type: UserType::try_from(r.author_user_type)?,
                    college: r.author_college,
                    department_name: r.author_department_name,
                    grade: r.author_grade,
                    icon_url: r.author_icon_url,
                },
                author_email: r.author_email,
                author_state: AdminUserState::from_flags(
                    UserStatus::try_from(r.author_user_status)?,
                    r.author_is_deleted,
                ),
                body: r.post_body,
                place: r.post_place,
                visibility: PostVisibility::try_from(r.visibility)?,
                visibility_department_names: depts_map.remove(&r.post_id).unwrap_or_default(),
                posted_at: r.posted_at,
                updated_at: r.updated_at,
                is_pinned: r.is_pinned,
                like_count: r.like_count,
                share_count: r.share_count,
                comment_count: r.comment_count,
                media: media_map.remove(&r.post_id).unwrap_or_default(),
                poll,
            });
        }
        Ok(out)
    }
}

#[async_trait]
impl AdminBrowsingRepo for PgAdminBrowsingRepo {
    async fn search_users(
        &self,
        keyword: &str,
        limit: i64,
        offset: i64,
    ) -> DomainResult<Vec<AdminSearchUserItem>> {
        let pattern = escape_like_pattern(keyword);
        let rows = sqlx::query_as::<_, AdminSearchUserRow>(
            "SELECT u.user_id,
                    p.display_name,
                    g.google_email,
                    u.user_type,
                    u.student_number,
                    u.generation,
                    d.college,
                    d.department_name,
                    p.grade,
                    p.bio,
                    g.user_status,
                    u.is_deleted,
                    g.suspend_reason,
                    g.suspended_at,
                    u.created_at
               FROM users u
               JOIN google_accounts g ON g.google_account_id = u.google_account_id
               LEFT JOIN profiles p ON p.user_id = u.user_id
               LEFT JOIN departments d ON d.department_id = p.department_id
              WHERE u.is_deleted = false
                AND (
                    COALESCE(p.display_name, '') ILIKE $1 ESCAPE '\\'
                    OR g.google_email ILIKE $1 ESCAPE '\\'
                    OR COALESCE(u.student_number, '') ILIKE $1 ESCAPE '\\'
                    OR COALESCE(d.college, '') ILIKE $1 ESCAPE '\\'
                    OR COALESCE(d.department_name, '') ILIKE $1 ESCAPE '\\'
                )
              ORDER BY u.created_at DESC, u.user_id DESC
              LIMIT $2 OFFSET $3",
        )
        .bind(&pattern)
        .bind(limit)
        .bind(offset)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;

        rows.into_iter()
            .map(|r| {
                Ok(AdminSearchUserItem {
                    user_id: UserId(r.user_id),
                    display_name: r.display_name,
                    email: r.google_email,
                    user_type: UserType::try_from(r.user_type)?,
                    student_number: r.student_number,
                    generation: r.generation,
                    college: r.college,
                    department_name: r.department_name,
                    grade: r.grade,
                    bio: r.bio,
                    state: AdminUserState::from_flags(
                        UserStatus::try_from(r.user_status)?,
                        r.is_deleted,
                    ),
                    suspend_reason: r.suspend_reason,
                    suspended_at: r.suspended_at,
                    created_at: r.created_at,
                })
            })
            .collect()
    }

    async fn search_posts(
        &self,
        keyword: &str,
        limit: i64,
        offset: i64,
    ) -> DomainResult<Vec<StoredAdminPostItem>> {
        let pattern = escape_like_pattern(keyword);
        let rows = sqlx::query_as::<_, AdminPostRow>(
            "SELECT p.post_id,
                    p.reply_to_id,
                    p.author_id,
                    pr.display_name AS author_display_name,
                    u.user_type AS author_user_type,
                    d.college AS author_college,
                    d.department_name AS author_department_name,
                    pr.grade AS author_grade,
                    pr.icon_url AS author_icon_url,
                    g.google_email AS author_email,
                    g.user_status AS author_user_status,
                    u.is_deleted AS author_is_deleted,
                    p.post_body,
                    p.post_place,
                    p.visibility,
                    p.posted_at,
                    p.updated_at,
                    p.is_pinned,
                    p.like_count,
                    p.share_count,
                    (SELECT COUNT(*) FROM posts c WHERE c.reply_to_id = p.post_id AND c.is_deleted = false AND c.is_draft = false) AS comment_count
               FROM posts p
               JOIN users u ON u.user_id = p.author_id
               JOIN google_accounts g ON g.google_account_id = u.google_account_id
               LEFT JOIN profiles pr ON pr.user_id = p.author_id
               LEFT JOIN departments d ON d.department_id = pr.department_id
              WHERE p.is_deleted = false
                AND p.is_draft = false
                AND (
                    p.post_body ILIKE $1 ESCAPE '\\'
                    OR COALESCE(p.post_place, '') ILIKE $1 ESCAPE '\\'
                    OR COALESCE(pr.display_name, '') ILIKE $1 ESCAPE '\\'
                )
              ORDER BY p.posted_at DESC, p.post_id DESC
              LIMIT $2 OFFSET $3",
        )
        .bind(&pattern)
        .bind(limit)
        .bind(offset)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;

        self.hydrate_posts(rows).await
    }

    async fn list_all_posts(
        &self,
        limit: i64,
        offset: i64,
    ) -> DomainResult<Vec<StoredAdminPostItem>> {
        let rows = sqlx::query_as::<_, AdminPostRow>(
            "SELECT p.post_id,
                    p.reply_to_id,
                    p.author_id,
                    pr.display_name AS author_display_name,
                    u.user_type AS author_user_type,
                    d.college AS author_college,
                    d.department_name AS author_department_name,
                    pr.grade AS author_grade,
                    pr.icon_url AS author_icon_url,
                    g.google_email AS author_email,
                    g.user_status AS author_user_status,
                    u.is_deleted AS author_is_deleted,
                    p.post_body,
                    p.post_place,
                    p.visibility,
                    p.posted_at,
                    p.updated_at,
                    p.is_pinned,
                    p.like_count,
                    p.share_count,
                    (SELECT COUNT(*) FROM posts c WHERE c.reply_to_id = p.post_id AND c.is_deleted = false AND c.is_draft = false) AS comment_count
               FROM posts p
               JOIN users u ON u.user_id = p.author_id
               JOIN google_accounts g ON g.google_account_id = u.google_account_id
               LEFT JOIN profiles pr ON pr.user_id = p.author_id
               LEFT JOIN departments d ON d.department_id = pr.department_id
              WHERE p.is_deleted = false
                AND p.is_draft = false
              ORDER BY p.posted_at DESC, p.post_id DESC
              LIMIT $1 OFFSET $2",
        )
        .bind(limit)
        .bind(offset)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;

        self.hydrate_posts(rows).await
    }

    async fn count_all_posts(&self) -> DomainResult<i64> {
        let (count,): (i64,) = sqlx::query_as(
            "SELECT COUNT(*) FROM posts WHERE is_deleted = false AND is_draft = false",
        )
        .fetch_one(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(count)
    }

    async fn find_post_by_id(&self, post_id: PostId) -> DomainResult<Option<StoredAdminPostItem>> {
        let row = sqlx::query_as::<_, AdminPostRow>(
            "SELECT p.post_id,
                    p.reply_to_id,
                    p.author_id,
                    pr.display_name AS author_display_name,
                    u.user_type AS author_user_type,
                    d.college AS author_college,
                    d.department_name AS author_department_name,
                    pr.grade AS author_grade,
                    pr.icon_url AS author_icon_url,
                    g.google_email AS author_email,
                    g.user_status AS author_user_status,
                    u.is_deleted AS author_is_deleted,
                    p.post_body,
                    p.post_place,
                    p.visibility,
                    p.posted_at,
                    p.updated_at,
                    p.is_pinned,
                    p.like_count,
                    p.share_count,
                    (SELECT COUNT(*) FROM posts c WHERE c.reply_to_id = p.post_id AND c.is_deleted = false AND c.is_draft = false) AS comment_count
               FROM posts p
               JOIN users u ON u.user_id = p.author_id
               JOIN google_accounts g ON g.google_account_id = u.google_account_id
               LEFT JOIN profiles pr ON pr.user_id = p.author_id
               LEFT JOIN departments d ON d.department_id = pr.department_id
              WHERE p.post_id = $1
                AND p.is_deleted = false
                AND p.is_draft = false",
        )
        .bind(post_id.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;

        match row {
            None => Ok(None),
            Some(r) => Ok(self.hydrate_posts(vec![r]).await?.pop()),
        }
    }

    async fn list_comments_by_post_id(
        &self,
        post_id: PostId,
    ) -> DomainResult<Vec<StoredAdminPostItem>> {
        let rows = sqlx::query_as::<_, AdminPostRow>(
            "SELECT p.post_id,
                    p.reply_to_id,
                    p.author_id,
                    pr.display_name AS author_display_name,
                    u.user_type AS author_user_type,
                    d.college AS author_college,
                    d.department_name AS author_department_name,
                    pr.grade AS author_grade,
                    pr.icon_url AS author_icon_url,
                    g.google_email AS author_email,
                    g.user_status AS author_user_status,
                    u.is_deleted AS author_is_deleted,
                    p.post_body,
                    p.post_place,
                    p.visibility,
                    p.posted_at,
                    p.updated_at,
                    p.is_pinned,
                    p.like_count,
                    p.share_count,
                    0::BIGINT AS comment_count
               FROM posts p
               JOIN users u ON u.user_id = p.author_id
               JOIN google_accounts g ON g.google_account_id = u.google_account_id
               LEFT JOIN profiles pr ON pr.user_id = p.author_id
               LEFT JOIN departments d ON d.department_id = pr.department_id
              WHERE p.reply_to_id = $1
                AND p.is_deleted = false
                AND p.is_draft = false
              ORDER BY p.posted_at ASC, p.post_id ASC",
        )
        .bind(post_id.0)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;

        self.hydrate_posts(rows).await
    }
}
