//! 投稿関連 DM(投稿DM・写真動画DM・アンケート選択肢/投票DM・いいねDM・共有DM・公開先DM・フォローDM・DM未読・通知DM)の PostgreSQL 実装。
use std::collections::{HashMap, HashSet};

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::PgPool;

use crate::domain::admin_operation_log::AdminOperation;
use crate::domain::auto_login_token::Principal;
use crate::domain::department::DepartmentId;
use crate::domain::error::DomainResult;
use crate::domain::media::MediaKind;
use crate::domain::post::{
    CreatePostInput, DirectMessageUnreadRepo, DraftItem, FollowQueryRepo, LikeToggleOutcome,
    PollOptionItem, PostAuthor, PostDeleteTarget, PostFilter, PostId, PostNotificationRepo,
    PostPoll, PostRepo, PostViewer, PostVisibility, SaveDraftInput, ShareToggleOutcome,
    StoredPostItem, StoredPostMedia, VisiblePostMeta, post_log_detail,
};
use crate::domain::user::{UserId, UserType};
use crate::domain::user_operation_log::UserOperation;
use crate::infra::db_err;

pub struct PgPostRepo {
    pool: PgPool,
}

impl PgPostRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub(crate) async fn hydrate_posts(
        &self,
        rows: Vec<PostBaseRow>,
        viewer_id: UserId,
    ) -> DomainResult<Vec<StoredPostItem>> {
        if rows.is_empty() {
            return Ok(Vec::new());
        }
        let post_ids: Vec<i64> = rows.iter().map(|r| r.post_id).collect();

        // 1. 公開先学科
        let target_rows: Vec<(i64, i64)> = sqlx::query_as(
            "SELECT post_id, department_id
               FROM post_visibility_targets
              WHERE post_id = ANY($1::bigint[])
              ORDER BY post_id, department_id ASC",
        )
        .bind(&post_ids)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        let mut targets_map: HashMap<i64, Vec<DepartmentId>> = HashMap::new();
        for (pid, did) in target_rows {
            targets_map.entry(pid).or_default().push(DepartmentId(did));
        }

        // 2. 写真・動画
        let media_rows: Vec<(i64, i32, i32, String)> = sqlx::query_as(
            "SELECT post_id, sort_order, file_kind, file_url
               FROM post_media_files
              WHERE post_id = ANY($1::bigint[])
              ORDER BY post_id, sort_order ASC",
        )
        .bind(&post_ids)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        let mut media_map: HashMap<i64, Vec<StoredPostMedia>> = HashMap::new();
        for (pid, sort_order, file_kind, file_url) in media_rows {
            media_map.entry(pid).or_default().push(StoredPostMedia {
                sort_order,
                file_kind: MediaKind::try_from(file_kind)?,
                storage_path: file_url,
            });
        }

        // 3. アンケート選択肢と投票集計
        let poll_opt_rows: Vec<(i64, i32, String)> = sqlx::query_as(
            "SELECT post_id, sort_order, option_text
               FROM poll_options
              WHERE post_id = ANY($1::bigint[])
              ORDER BY post_id, sort_order ASC",
        )
        .bind(&post_ids)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        let mut poll_opts_map: HashMap<i64, Vec<(i32, String)>> = HashMap::new();
        for (pid, sort_order, text) in poll_opt_rows {
            poll_opts_map.entry(pid).or_default().push((sort_order, text));
        }

        let mut vote_counts: HashMap<(i64, i32), i64> = HashMap::new();
        let mut my_votes: HashMap<i64, i32> = HashMap::new();
        if !poll_opts_map.is_empty() {
            let poll_post_ids: Vec<i64> = poll_opts_map.keys().copied().collect();
            let count_rows: Vec<(i64, i32, i64)> = sqlx::query_as(
                "SELECT post_id, sort_order, COUNT(*)::BIGINT
                   FROM poll_votes
                  WHERE post_id = ANY($1::bigint[])
                    AND is_deleted = false
                  GROUP BY post_id, sort_order",
            )
            .bind(&poll_post_ids)
            .fetch_all(&self.pool)
            .await
            .map_err(db_err)?;
            for (pid, so, cnt) in count_rows {
                vote_counts.insert((pid, so), cnt);
            }

            let my_vote_rows: Vec<(i64, i32)> = sqlx::query_as(
                "SELECT post_id, sort_order
                   FROM poll_votes
                  WHERE user_id = $1
                    AND post_id = ANY($2::bigint[])
                    AND is_deleted = false",
            )
            .bind(viewer_id.0)
            .bind(&poll_post_ids)
            .fetch_all(&self.pool)
            .await
            .map_err(db_err)?;
            for (pid, so) in my_vote_rows {
                my_votes.insert(pid, so);
            }
        }

        // 4. 自分のいいね・共有状態
        let liked_rows: Vec<(i64,)> = sqlx::query_as(
            "SELECT post_id
               FROM post_likes
              WHERE user_id = $1
                AND post_id = ANY($2::bigint[])
                AND is_deleted = false",
        )
        .bind(viewer_id.0)
        .bind(&post_ids)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        let liked_set: HashSet<i64> = liked_rows.into_iter().map(|(id,)| id).collect();

        let shared_rows: Vec<(i64,)> = sqlx::query_as(
            "SELECT post_id
               FROM post_shares
              WHERE user_id = $1
                AND post_id = ANY($2::bigint[])
                AND is_deleted = false",
        )
        .bind(viewer_id.0)
        .bind(&post_ids)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        let shared_set: HashSet<i64> = shared_rows.into_iter().map(|(id,)| id).collect();

        // 5. コメント件数
        let comment_count_rows: Vec<(i64, i64)> = sqlx::query_as(
            "SELECT reply_to_id, COUNT(*)::BIGINT
               FROM posts
              WHERE reply_to_id = ANY($1::bigint[])
                AND is_deleted = false
                AND is_draft = false
              GROUP BY reply_to_id",
        )
        .bind(&post_ids)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        let comment_counts: HashMap<i64, i64> = comment_count_rows.into_iter().collect();

        let mut items = Vec::with_capacity(rows.len());
        for row in rows {
            let pid = row.post_id;
            let poll = poll_opts_map.remove(&pid).map(|opts| {
                let mut total_votes = 0i64;
                let options = opts
                    .into_iter()
                    .map(|(sort_order, option_text)| {
                        let vc = vote_counts.get(&(pid, sort_order)).copied().unwrap_or(0);
                        total_votes += vc;
                        PollOptionItem { sort_order, option_text, vote_count: vc }
                    })
                    .collect();
                PostPoll { options, total_votes, my_vote: my_votes.get(&pid).copied() }
            });

            items.push(StoredPostItem {
                post_id: PostId(pid),
                reply_to_id: row.reply_to_id.map(PostId),
                author: PostAuthor {
                    user_id: UserId(row.author_id),
                    display_name: row.author_display_name,
                    user_type: UserType::try_from(row.author_user_type)?,
                    college: row.author_college,
                    department_name: row.author_department_name,
                    grade: row.author_grade,
                    icon_url: row.author_icon_url,
                },
                body: row.post_body,
                place: row.post_place,
                visibility: PostVisibility::try_from(row.visibility)?,
                visibility_department_ids: targets_map.remove(&pid).unwrap_or_default(),
                posted_at: row.posted_at,
                updated_at: row.updated_at,
                is_pinned: row.is_pinned,
                like_count: row.like_count,
                share_count: row.share_count,
                comment_count: comment_counts.get(&pid).copied().unwrap_or(0),
                liked_by_me: liked_set.contains(&pid),
                shared_by_me: shared_set.contains(&pid),
                shared_by_display_name: row.shared_by_display_name,
                media: media_map.remove(&pid).unwrap_or_default(),
                poll,
            });
        }
        Ok(items)
    }

    async fn aggregate_poll(&self, user_id: UserId, post_id: PostId) -> DomainResult<PostPoll> {
        let opt_rows: Vec<(i32, String)> = sqlx::query_as(
            "SELECT sort_order, option_text
               FROM poll_options
              WHERE post_id = $1
              ORDER BY sort_order ASC",
        )
        .bind(post_id.0)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;

        let count_rows: Vec<(i32, i64)> = sqlx::query_as(
            "SELECT sort_order, COUNT(*)::BIGINT
               FROM poll_votes
              WHERE post_id = $1 AND is_deleted = false
              GROUP BY sort_order",
        )
        .bind(post_id.0)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        let count_map: HashMap<i32, i64> = count_rows.into_iter().collect();

        let my_vote: Option<(i32,)> = sqlx::query_as(
            "SELECT sort_order
               FROM poll_votes
              WHERE user_id = $1 AND post_id = $2 AND is_deleted = false",
        )
        .bind(user_id.0)
        .bind(post_id.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;

        let mut total_votes = 0i64;
        let options = opt_rows
            .into_iter()
            .map(|(sort_order, option_text)| {
                let vc = count_map.get(&sort_order).copied().unwrap_or(0);
                total_votes += vc;
                PollOptionItem { sort_order, option_text, vote_count: vc }
            })
            .collect();
        Ok(PostPoll { options, total_votes, my_vote: my_vote.map(|(v,)| v) })
    }
}

#[derive(sqlx::FromRow)]
struct ViewerRow {
    user_id: i64,
    user_type: i32,
    department_id: Option<i64>,
}

#[derive(sqlx::FromRow)]
pub(crate) struct PostBaseRow {
    pub(crate) post_id: i64,
    pub(crate) reply_to_id: Option<i64>,
    pub(crate) author_id: i64,
    pub(crate) author_display_name: String,
    pub(crate) author_user_type: i32,
    pub(crate) author_college: Option<String>,
    pub(crate) author_department_name: Option<String>,
    pub(crate) author_grade: Option<i32>,
    pub(crate) author_icon_url: Option<String>,
    pub(crate) post_body: String,
    pub(crate) post_place: Option<String>,
    pub(crate) visibility: i32,
    pub(crate) posted_at: DateTime<Utc>,
    pub(crate) updated_at: Option<DateTime<Utc>>,
    pub(crate) is_pinned: bool,
    pub(crate) like_count: i32,
    pub(crate) share_count: i32,
    pub(crate) shared_by_display_name: Option<String>,
}

#[derive(sqlx::FromRow)]
struct DraftRow {
    post_id: i64,
    post_body: String,
    post_place: Option<String>,
    visibility: i32,
    posted_at: DateTime<Utc>,
}

#[derive(sqlx::FromRow)]
struct VisibleMetaRow {
    post_id: i64,
    reply_to_id: Option<i64>,
    author_id: i64,
    visibility: i32,
}

#[derive(sqlx::FromRow)]
struct DeleteTargetRow {
    post_id: i64,
    author_id: i64,
    visibility: i32,
    parent_author_id: Option<i64>,
    is_draft: bool,
}

#[async_trait]
impl PostRepo for PgPostRepo {
    async fn find_viewer(&self, user_id: UserId) -> DomainResult<Option<PostViewer>> {
        let row = sqlx::query_as::<_, ViewerRow>(
            "SELECT u.user_id, u.user_type, p.department_id
               FROM users u
               LEFT JOIN profiles p ON p.user_id = u.user_id
              WHERE u.user_id = $1 AND u.is_deleted = false",
        )
        .bind(user_id.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;

        match row {
            None => Ok(None),
            Some(r) => Ok(Some(PostViewer {
                user_id: UserId(r.user_id),
                user_type: UserType::try_from(r.user_type)?,
                department_id: r.department_id.map(DepartmentId),
            })),
        }
    }

    async fn list_timeline(
        &self,
        viewer: &PostViewer,
        filter: &PostFilter,
        limit: i64,
        offset: i64,
    ) -> DomainResult<Vec<StoredPostItem>> {
        let is_staff = viewer.user_type == UserType::Staff;
        let dept_id = viewer.department_id.map(|d| d.0);
        let rows = sqlx::query_as::<_, PostBaseRow>(
            "SELECT p.post_id,
                    p.reply_to_id,
                    p.author_id,
                    COALESCE(pr.display_name, '') AS author_display_name,
                    u.user_type AS author_user_type,
                    d.college AS author_college,
                    d.department_name AS author_department_name,
                    pr.grade AS author_grade,
                    pr.icon_url AS author_icon_url,
                    p.post_body,
                    p.post_place,
                    p.visibility,
                    p.posted_at,
                    p.updated_at,
                    p.is_pinned,
                    p.like_count,
                    p.share_count,
                    NULL::text AS shared_by_display_name
               FROM posts p
               JOIN users u ON u.user_id = p.author_id
               LEFT JOIN profiles pr ON pr.user_id = p.author_id
               LEFT JOIN departments d ON d.department_id = pr.department_id
              WHERE p.is_deleted = false
                AND p.is_draft = false
                AND p.reply_to_id IS NULL
                AND (
                    p.visibility = 1
                    OR p.author_id = $1
                    OR $2
                    OR (
                        $3::bigint IS NOT NULL
                        AND EXISTS (
                            SELECT 1 FROM post_visibility_targets pvt
                             WHERE pvt.post_id = p.post_id
                               AND pvt.department_id = $3
                        )
                    )
                )
                AND ($4::text IS NULL OR d.college = $4)
                AND ($5::bigint IS NULL OR pr.department_id = $5)
                AND ($6::int IS NULL OR pr.grade = $6)
              ORDER BY p.posted_at DESC, p.post_id DESC
              LIMIT $7 OFFSET $8",
        )
        .bind(viewer.user_id.0)
        .bind(is_staff)
        .bind(dept_id)
        .bind(filter.college.as_deref())
        .bind(filter.department_id.map(|d| d.0))
        .bind(filter.grade)
        .bind(limit)
        .bind(offset)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;

        self.hydrate_posts(rows, viewer.user_id).await
    }

    async fn list_following_timeline(
        &self,
        viewer: &PostViewer,
        followee_ids: &[UserId],
        filter: &PostFilter,
        limit: i64,
        offset: i64,
    ) -> DomainResult<Vec<StoredPostItem>> {
        if followee_ids.is_empty() {
            return Ok(Vec::new());
        }
        let is_staff = viewer.user_type == UserType::Staff;
        let dept_id = viewer.department_id.map(|d| d.0);
        let followee_raw: Vec<i64> = followee_ids.iter().map(|id| id.0).collect();

        let rows = sqlx::query_as::<_, PostBaseRow>(
            "SELECT p.post_id,
                    p.reply_to_id,
                    p.author_id,
                    COALESCE(pr.display_name, '') AS author_display_name,
                    u.user_type AS author_user_type,
                    d.college AS author_college,
                    d.department_name AS author_department_name,
                    pr.grade AS author_grade,
                    pr.icon_url AS author_icon_url,
                    p.post_body,
                    p.post_place,
                    p.visibility,
                    p.posted_at,
                    p.updated_at,
                    p.is_pinned,
                    p.like_count,
                    p.share_count,
                    (
                        SELECT sp.display_name
                          FROM post_shares ps
                          JOIN profiles sp ON sp.user_id = ps.user_id
                         WHERE ps.post_id = p.post_id
                           AND ps.user_id = ANY($4::bigint[])
                           AND ps.is_deleted = false
                         ORDER BY ps.shared_at DESC
                         LIMIT 1
                    ) AS shared_by_display_name
               FROM posts p
               JOIN users u ON u.user_id = p.author_id
               LEFT JOIN profiles pr ON pr.user_id = p.author_id
               LEFT JOIN departments d ON d.department_id = pr.department_id
              WHERE p.is_deleted = false
                AND p.is_draft = false
                AND p.reply_to_id IS NULL
                AND (
                    p.author_id = ANY($4::bigint[])
                    OR EXISTS (
                        SELECT 1 FROM post_shares ps
                         WHERE ps.post_id = p.post_id
                           AND ps.user_id = ANY($4::bigint[])
                           AND ps.is_deleted = false
                    )
                )
                AND (
                    p.visibility = 1
                    OR p.author_id = $1
                    OR $2
                    OR (
                        $3::bigint IS NOT NULL
                        AND EXISTS (
                            SELECT 1 FROM post_visibility_targets pvt
                             WHERE pvt.post_id = p.post_id
                               AND pvt.department_id = $3
                        )
                    )
                )
                AND ($5::text IS NULL OR d.college = $5)
                AND ($6::bigint IS NULL OR pr.department_id = $6)
                AND ($7::int IS NULL OR pr.grade = $7)
              ORDER BY GREATEST(
                    p.posted_at,
                    COALESCE(
                        (
                            SELECT MAX(ps.shared_at)
                              FROM post_shares ps
                             WHERE ps.post_id = p.post_id
                               AND ps.user_id = ANY($4::bigint[])
                               AND ps.is_deleted = false
                        ),
                        p.posted_at
                    )
                ) DESC, p.post_id DESC
              LIMIT $8 OFFSET $9",
        )
        .bind(viewer.user_id.0)
        .bind(is_staff)
        .bind(dept_id)
        .bind(&followee_raw)
        .bind(filter.college.as_deref())
        .bind(filter.department_id.map(|d| d.0))
        .bind(filter.grade)
        .bind(limit)
        .bind(offset)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;

        self.hydrate_posts(rows, viewer.user_id).await
    }

    async fn count_timeline(
        &self,
        viewer: &PostViewer,
        followee_ids: Option<&[UserId]>,
        filter: &PostFilter,
    ) -> DomainResult<i64> {
        let is_staff = viewer.user_type == UserType::Staff;
        let dept_id = viewer.department_id.map(|d| d.0);

        let (count,): (i64,) = match followee_ids {
            None => sqlx::query_as(
                "SELECT COUNT(*)::BIGINT
                       FROM posts p
                       LEFT JOIN profiles pr ON pr.user_id = p.author_id
                       LEFT JOIN departments d ON d.department_id = pr.department_id
                      WHERE p.is_deleted = false
                        AND p.is_draft = false
                        AND p.reply_to_id IS NULL
                        AND (
                            p.visibility = 1
                            OR p.author_id = $1
                            OR $2
                            OR (
                                $3::bigint IS NOT NULL
                                AND EXISTS (
                                    SELECT 1 FROM post_visibility_targets pvt
                                     WHERE pvt.post_id = p.post_id
                                       AND pvt.department_id = $3
                                )
                            )
                        )
                        AND ($4::text IS NULL OR d.college = $4)
                        AND ($5::bigint IS NULL OR pr.department_id = $5)
                        AND ($6::int IS NULL OR pr.grade = $6)",
            )
            .bind(viewer.user_id.0)
            .bind(is_staff)
            .bind(dept_id)
            .bind(filter.college.as_deref())
            .bind(filter.department_id.map(|d| d.0))
            .bind(filter.grade)
            .fetch_one(&self.pool)
            .await
            .map_err(db_err)?,
            Some(fids) => {
                if fids.is_empty() {
                    return Ok(0);
                }
                let followee_raw: Vec<i64> = fids.iter().map(|id| id.0).collect();
                sqlx::query_as(
                    "SELECT COUNT(*)::BIGINT
                       FROM posts p
                       LEFT JOIN profiles pr ON pr.user_id = p.author_id
                       LEFT JOIN departments d ON d.department_id = pr.department_id
                      WHERE p.is_deleted = false
                        AND p.is_draft = false
                        AND p.reply_to_id IS NULL
                        AND (
                            p.author_id = ANY($4::bigint[])
                            OR EXISTS (
                                SELECT 1 FROM post_shares ps
                                 WHERE ps.post_id = p.post_id
                                   AND ps.user_id = ANY($4::bigint[])
                                   AND ps.is_deleted = false
                            )
                        )
                        AND (
                            p.visibility = 1
                            OR p.author_id = $1
                            OR $2
                            OR (
                                $3::bigint IS NOT NULL
                                AND EXISTS (
                                    SELECT 1 FROM post_visibility_targets pvt
                                     WHERE pvt.post_id = p.post_id
                                       AND pvt.department_id = $3
                                )
                            )
                        )
                        AND ($5::text IS NULL OR d.college = $5)
                        AND ($6::bigint IS NULL OR pr.department_id = $6)
                        AND ($7::int IS NULL OR pr.grade = $7)",
                )
                .bind(viewer.user_id.0)
                .bind(is_staff)
                .bind(dept_id)
                .bind(&followee_raw)
                .bind(filter.college.as_deref())
                .bind(filter.department_id.map(|d| d.0))
                .bind(filter.grade)
                .fetch_one(&self.pool)
                .await
                .map_err(db_err)?
            }
        };
        Ok(count)
    }

    async fn list_drafts(&self, author_id: UserId) -> DomainResult<Vec<DraftItem>> {
        let rows = sqlx::query_as::<_, DraftRow>(
            "SELECT post_id, post_body, post_place, visibility, posted_at
               FROM posts
              WHERE author_id = $1
                AND is_draft = true
                AND is_deleted = false
                AND reply_to_id IS NULL
              ORDER BY posted_at DESC, post_id DESC",
        )
        .bind(author_id.0)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;

        if rows.is_empty() {
            return Ok(Vec::new());
        }
        let ids: Vec<i64> = rows.iter().map(|r| r.post_id).collect();

        let target_rows: Vec<(i64, i64)> = sqlx::query_as(
            "SELECT post_id, department_id
               FROM post_visibility_targets
              WHERE post_id = ANY($1::bigint[])
              ORDER BY post_id, department_id ASC",
        )
        .bind(&ids)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        let mut target_map: HashMap<i64, Vec<DepartmentId>> = HashMap::new();
        for (pid, did) in target_rows {
            target_map.entry(pid).or_default().push(DepartmentId(did));
        }

        let opt_rows: Vec<(i64, String)> = sqlx::query_as(
            "SELECT post_id, option_text
               FROM poll_options
              WHERE post_id = ANY($1::bigint[])
              ORDER BY post_id, sort_order ASC",
        )
        .bind(&ids)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        let mut opt_map: HashMap<i64, Vec<String>> = HashMap::new();
        for (pid, text) in opt_rows {
            opt_map.entry(pid).or_default().push(text);
        }

        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            out.push(DraftItem {
                post_id: PostId(r.post_id),
                body: r.post_body,
                place: r.post_place,
                visibility: PostVisibility::try_from(r.visibility)?,
                visibility_department_ids: target_map.remove(&r.post_id).unwrap_or_default(),
                poll_options: opt_map.remove(&r.post_id).unwrap_or_default(),
                saved_at: r.posted_at,
            });
        }
        Ok(out)
    }

    async fn save_draft(
        &self,
        author_id: UserId,
        input: &SaveDraftInput,
        now: DateTime<Utc>,
    ) -> DomainResult<Option<DraftItem>> {
        let mut tx = self.pool.begin().await.map_err(db_err)?;

        let post_id = match input.draft_id {
            Some(did) => {
                // 下書き更新では updated_at を入れない(product-specs/投稿とDM.md)
                let res = sqlx::query(
                    "UPDATE posts
                        SET post_body = $3,
                            post_place = $4,
                            visibility = $5,
                            posted_at = $6
                      WHERE post_id = $1
                        AND author_id = $2
                        AND is_draft = true
                        AND is_deleted = false",
                )
                .bind(did.0)
                .bind(author_id.0)
                .bind(&input.body)
                .bind(input.place.as_deref())
                .bind(input.visibility.code())
                .bind(now)
                .execute(&mut *tx)
                .await
                .map_err(db_err)?;
                if res.rows_affected() == 0 {
                    return Ok(None);
                }
                did.0
            }
            None => {
                let (pid,): (i64,) = sqlx::query_as(
                    "INSERT INTO posts
                         (author_id, post_body, posted_at, visibility, is_draft, is_pinned, post_place)
                     VALUES ($1, $2, $3, $4, true, false, $5)
                     RETURNING post_id",
                )
                .bind(author_id.0)
                .bind(&input.body)
                .bind(now)
                .bind(input.visibility.code())
                .bind(input.place.as_deref())
                .fetch_one(&mut *tx)
                .await
                .map_err(db_err)?;
                pid
            }
        };

        // 公開先学科を置き換える(product-specs/アカウントと設定.md: 下書きにも公開先を保存)
        sqlx::query("DELETE FROM post_visibility_targets WHERE post_id = $1")
            .bind(post_id)
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
        for dept_id in &input.department_ids {
            sqlx::query(
                "INSERT INTO post_visibility_targets (post_id, department_id) VALUES ($1, $2)",
            )
            .bind(post_id)
            .bind(dept_id.0)
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
        }

        // アンケート選択肢を置き換える
        sqlx::query("DELETE FROM poll_options WHERE post_id = $1")
            .bind(post_id)
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
        for (idx, text) in input.poll_options.iter().enumerate() {
            sqlx::query(
                "INSERT INTO poll_options (post_id, sort_order, option_text) VALUES ($1, $2, $3)",
            )
            .bind(post_id)
            .bind((idx + 1) as i32)
            .bind(text)
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
        }

        tx.commit().await.map_err(db_err)?;
        Ok(Some(DraftItem {
            post_id: PostId(post_id),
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
        let mut tx = self.pool.begin().await.map_err(db_err)?;

        let (post_id,): (i64,) = sqlx::query_as(
            "INSERT INTO posts
                 (author_id, post_body, posted_at, visibility, is_draft, is_pinned, post_place)
             VALUES ($1, $2, $3, $4, false, false, $5)
             RETURNING post_id",
        )
        .bind(author_id.0)
        .bind(&input.body)
        .bind(now)
        .bind(input.visibility.code())
        .bind(input.place.as_deref())
        .fetch_one(&mut *tx)
        .await
        .map_err(db_err)?;

        for dept_id in &input.department_ids {
            sqlx::query(
                "INSERT INTO post_visibility_targets (post_id, department_id) VALUES ($1, $2)",
            )
            .bind(post_id)
            .bind(dept_id.0)
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
        }

        if let Some(media) = &input.media {
            for (idx, path) in media.storage_paths.iter().enumerate() {
                sqlx::query(
                    "INSERT INTO post_media_files (post_id, sort_order, file_kind, file_url)
                     VALUES ($1, $2, $3, $4)",
                )
                .bind(post_id)
                .bind((idx + 1) as i32)
                .bind(media.file_kind.code())
                .bind(path)
                .execute(&mut *tx)
                .await
                .map_err(db_err)?;
            }
        }

        for (idx, text) in input.poll_options.iter().enumerate() {
            sqlx::query(
                "INSERT INTO poll_options (post_id, sort_order, option_text) VALUES ($1, $2, $3)",
            )
            .bind(post_id)
            .bind((idx + 1) as i32)
            .bind(text)
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
        }

        // sd04-47〜49: 投稿の作成を同じトランザクションでユーザー操作ログに記録する(ADR-0086 の形 1)
        sqlx::query(
            "INSERT INTO user_operation_logs (user_id, logged_at, operation, operation_detail)
             VALUES ($1, $2, $3, $4)",
        )
        .bind(author_id.0)
        .bind(now)
        .bind(UserOperation::CreatePost.code())
        .bind(post_log_detail(PostId(post_id)))
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;

        tx.commit().await.map_err(db_err)?;
        Ok(PostId(post_id))
    }

    async fn publish_draft_post(
        &self,
        author_id: UserId,
        draft_id: PostId,
        input: &CreatePostInput,
        now: DateTime<Utc>,
    ) -> DomainResult<Option<PostId>> {
        let mut tx = self.pool.begin().await.map_err(db_err)?;

        // 下書き公開では updated_at を入れない(product-specs/投稿とDM.md)
        let res = sqlx::query(
            "UPDATE posts
                SET post_body = $3,
                    post_place = $4,
                    visibility = $5,
                    is_draft = false,
                    posted_at = $6
              WHERE post_id = $1
                AND author_id = $2
                AND is_draft = true
                AND is_deleted = false",
        )
        .bind(draft_id.0)
        .bind(author_id.0)
        .bind(&input.body)
        .bind(input.place.as_deref())
        .bind(input.visibility.code())
        .bind(now)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;
        if res.rows_affected() == 0 {
            return Ok(None);
        }

        sqlx::query("DELETE FROM post_visibility_targets WHERE post_id = $1")
            .bind(draft_id.0)
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
        for dept_id in &input.department_ids {
            sqlx::query(
                "INSERT INTO post_visibility_targets (post_id, department_id) VALUES ($1, $2)",
            )
            .bind(draft_id.0)
            .bind(dept_id.0)
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
        }

        sqlx::query("DELETE FROM post_media_files WHERE post_id = $1")
            .bind(draft_id.0)
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
        if let Some(media) = &input.media {
            for (idx, path) in media.storage_paths.iter().enumerate() {
                sqlx::query(
                    "INSERT INTO post_media_files (post_id, sort_order, file_kind, file_url)
                     VALUES ($1, $2, $3, $4)",
                )
                .bind(draft_id.0)
                .bind((idx + 1) as i32)
                .bind(media.file_kind.code())
                .bind(path)
                .execute(&mut *tx)
                .await
                .map_err(db_err)?;
            }
        }

        // sd04-34〜37: 下書きのアンケート選択肢を置き換える
        sqlx::query("DELETE FROM poll_options WHERE post_id = $1")
            .bind(draft_id.0)
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
        for (idx, text) in input.poll_options.iter().enumerate() {
            sqlx::query(
                "INSERT INTO poll_options (post_id, sort_order, option_text) VALUES ($1, $2, $3)",
            )
            .bind(draft_id.0)
            .bind((idx + 1) as i32)
            .bind(text)
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
        }

        // sd04-47〜49: 下書き公開の作成を同じトランザクションでユーザー操作ログに記録する(ADR-0086 の形 1)
        sqlx::query(
            "INSERT INTO user_operation_logs (user_id, logged_at, operation, operation_detail)
             VALUES ($1, $2, $3, $4)",
        )
        .bind(author_id.0)
        .bind(now)
        .bind(UserOperation::CreatePost.code())
        .bind(post_log_detail(draft_id))
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;

        tx.commit().await.map_err(db_err)?;
        Ok(Some(draft_id))
    }

    async fn find_visible_post(
        &self,
        post_id: PostId,
        viewer: &PostViewer,
    ) -> DomainResult<Option<StoredPostItem>> {
        let is_staff = viewer.user_type == UserType::Staff;
        let dept_id = viewer.department_id.map(|d| d.0);
        let row = sqlx::query_as::<_, PostBaseRow>(
            "SELECT p.post_id,
                    p.reply_to_id,
                    p.author_id,
                    COALESCE(pr.display_name, '') AS author_display_name,
                    u.user_type AS author_user_type,
                    d.college AS author_college,
                    d.department_name AS author_department_name,
                    pr.grade AS author_grade,
                    pr.icon_url AS author_icon_url,
                    p.post_body,
                    p.post_place,
                    p.visibility,
                    p.posted_at,
                    p.updated_at,
                    p.is_pinned,
                    p.like_count,
                    p.share_count,
                    NULL::text AS shared_by_display_name
               FROM posts p
               JOIN users u ON u.user_id = p.author_id
               LEFT JOIN profiles pr ON pr.user_id = p.author_id
               LEFT JOIN departments d ON d.department_id = pr.department_id
              WHERE p.post_id = $1
                AND p.is_deleted = false
                AND p.is_draft = false
                AND (
                    p.visibility = 1
                    OR p.author_id = $2
                    OR $3
                    OR (
                        $4::bigint IS NOT NULL
                        AND EXISTS (
                            SELECT 1 FROM post_visibility_targets pvt
                             WHERE pvt.post_id = p.post_id
                               AND pvt.department_id = $4
                        )
                    )
                    OR (
                        p.reply_to_id IS NOT NULL
                        AND EXISTS (
                            SELECT 1 FROM posts parent_p
                             WHERE parent_p.post_id = p.reply_to_id
                               AND parent_p.author_id = $2
                               AND parent_p.is_deleted = false
                        )
                    )
                )",
        )
        .bind(post_id.0)
        .bind(viewer.user_id.0)
        .bind(is_staff)
        .bind(dept_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;

        match row {
            None => Ok(None),
            Some(r) => Ok(self.hydrate_posts(vec![r], viewer.user_id).await?.into_iter().next()),
        }
    }

    async fn list_visible_comments(
        &self,
        parent_post_id: PostId,
        viewer: &PostViewer,
    ) -> DomainResult<Vec<StoredPostItem>> {
        let is_staff = viewer.user_type == UserType::Staff;
        let dept_id = viewer.department_id.map(|d| d.0);
        let rows = sqlx::query_as::<_, PostBaseRow>(
            "SELECT p.post_id,
                    p.reply_to_id,
                    p.author_id,
                    COALESCE(pr.display_name, '') AS author_display_name,
                    u.user_type AS author_user_type,
                    d.college AS author_college,
                    d.department_name AS author_department_name,
                    pr.grade AS author_grade,
                    pr.icon_url AS author_icon_url,
                    p.post_body,
                    p.post_place,
                    p.visibility,
                    p.posted_at,
                    p.updated_at,
                    p.is_pinned,
                    p.like_count,
                    p.share_count,
                    NULL::text AS shared_by_display_name
               FROM posts p
               JOIN users u ON u.user_id = p.author_id
               LEFT JOIN profiles pr ON pr.user_id = p.author_id
               LEFT JOIN departments d ON d.department_id = pr.department_id
              WHERE p.reply_to_id = $1
                AND p.is_deleted = false
                AND p.is_draft = false
                AND (
                    p.visibility = 1
                    OR p.author_id = $2
                    OR $3
                    OR (
                        $4::bigint IS NOT NULL
                        AND EXISTS (
                            SELECT 1 FROM post_visibility_targets pvt
                             WHERE pvt.post_id = p.post_id
                               AND pvt.department_id = $4
                        )
                    )
                    OR EXISTS (
                        SELECT 1 FROM posts parent_p
                         WHERE parent_p.post_id = p.reply_to_id
                           AND parent_p.author_id = $2
                           AND parent_p.is_deleted = false
                    )
                )
              ORDER BY p.posted_at ASC, p.post_id ASC",
        )
        .bind(parent_post_id.0)
        .bind(viewer.user_id.0)
        .bind(is_staff)
        .bind(dept_id)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;

        self.hydrate_posts(rows, viewer.user_id).await
    }

    async fn find_visible_post_meta(
        &self,
        post_id: PostId,
        viewer: &PostViewer,
    ) -> DomainResult<Option<VisiblePostMeta>> {
        let is_staff = viewer.user_type == UserType::Staff;
        let dept_id = viewer.department_id.map(|d| d.0);
        let row = sqlx::query_as::<_, VisibleMetaRow>(
            "SELECT p.post_id, p.reply_to_id, p.author_id, p.visibility
               FROM posts p
              WHERE p.post_id = $1
                AND p.is_deleted = false
                AND p.is_draft = false
                AND (
                    p.visibility = 1
                    OR p.author_id = $2
                    OR $3
                    OR (
                        $4::bigint IS NOT NULL
                        AND EXISTS (
                            SELECT 1 FROM post_visibility_targets pvt
                             WHERE pvt.post_id = p.post_id
                               AND pvt.department_id = $4
                        )
                    )
                    OR (
                        p.reply_to_id IS NOT NULL
                        AND EXISTS (
                            SELECT 1 FROM posts parent_p
                             WHERE parent_p.post_id = p.reply_to_id
                               AND parent_p.author_id = $2
                               AND parent_p.is_deleted = false
                        )
                    )
                )",
        )
        .bind(post_id.0)
        .bind(viewer.user_id.0)
        .bind(is_staff)
        .bind(dept_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;

        let Some(r) = row else {
            return Ok(None);
        };
        let target_rows: Vec<(i64,)> = sqlx::query_as(
            "SELECT department_id
               FROM post_visibility_targets
              WHERE post_id = $1
              ORDER BY department_id ASC",
        )
        .bind(r.post_id)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;

        Ok(Some(VisiblePostMeta {
            post_id: PostId(r.post_id),
            reply_to_id: r.reply_to_id.map(PostId),
            author_id: UserId(r.author_id),
            visibility: PostVisibility::try_from(r.visibility)?,
            visibility_department_ids: target_rows
                .into_iter()
                .map(|(d,)| DepartmentId(d))
                .collect(),
        }))
    }

    async fn create_comment(
        &self,
        author_id: UserId,
        parent: &VisiblePostMeta,
        body: &str,
        now: DateTime<Utc>,
    ) -> DomainResult<PostId> {
        let mut tx = self.pool.begin().await.map_err(db_err)?;

        let (comment_id,): (i64,) = sqlx::query_as(
            "INSERT INTO posts
                 (author_id, reply_to_id, post_body, posted_at, visibility, is_draft, is_pinned)
             VALUES ($1, $2, $3, $4, $5, false, false)
             RETURNING post_id",
        )
        .bind(author_id.0)
        .bind(parent.post_id.0)
        .bind(body)
        .bind(now)
        .bind(parent.visibility.code())
        .fetch_one(&mut *tx)
        .await
        .map_err(db_err)?;

        // 親投稿の公開先学科をコメントにも写す(product-specs/アカウントと設定.md)
        for dept_id in &parent.visibility_department_ids {
            sqlx::query(
                "INSERT INTO post_visibility_targets (post_id, department_id) VALUES ($1, $2)",
            )
            .bind(comment_id)
            .bind(dept_id.0)
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
        }

        tx.commit().await.map_err(db_err)?;
        Ok(PostId(comment_id))
    }

    async fn toggle_like(
        &self,
        user_id: UserId,
        post_id: PostId,
        now: DateTime<Utc>,
    ) -> DomainResult<LikeToggleOutcome> {
        let mut tx = self.pool.begin().await.map_err(db_err)?;

        // sd39-9〜10: 取り消しは物理削除(ADR-0009)
        let deleted = sqlx::query(
            "DELETE FROM post_likes
              WHERE user_id = $1 AND post_id = $2 AND is_deleted = false",
        )
        .bind(user_id.0)
        .bind(post_id.0)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?
        .rows_affected();

        let (liked, like_count) = if deleted > 0 {
            let (cnt,): (i32,) = sqlx::query_as(
                "UPDATE posts
                    SET like_count = GREATEST(like_count - 1, 0)
                  WHERE post_id = $1
                  RETURNING like_count",
            )
            .bind(post_id.0)
            .fetch_one(&mut *tx)
            .await
            .map_err(db_err)?;
            (false, cnt)
        } else {
            // 同じ人の要求が同時に来ると、どちらの DELETE も 0 行になってここへ来る。
            // 生きている行があれば何もしない(WHERE で更新を止める)ので、件数を足すのは 1 行入れたときだけ
            let inserted = sqlx::query(
                "INSERT INTO post_likes (user_id, post_id, liked_at)
                 VALUES ($1, $2, $3)
                 ON CONFLICT (user_id, post_id)
                 DO UPDATE SET liked_at = EXCLUDED.liked_at, is_deleted = false, deleted_at = NULL
                 WHERE post_likes.is_deleted",
            )
            .bind(user_id.0)
            .bind(post_id.0)
            .bind(now)
            .execute(&mut *tx)
            .await
            .map_err(db_err)?
            .rows_affected();

            let (cnt,): (i32,) = if inserted == 1 {
                sqlx::query_as(
                    "UPDATE posts
                        SET like_count = like_count + 1
                      WHERE post_id = $1
                      RETURNING like_count",
                )
                .bind(post_id.0)
                .fetch_one(&mut *tx)
                .await
                .map_err(db_err)?
            } else {
                sqlx::query_as("SELECT like_count FROM posts WHERE post_id = $1")
                    .bind(post_id.0)
                    .fetch_one(&mut *tx)
                    .await
                    .map_err(db_err)?
            };
            (true, cnt)
        };

        tx.commit().await.map_err(db_err)?;
        Ok(LikeToggleOutcome { post_id, liked, like_count })
    }

    async fn toggle_share(
        &self,
        user_id: UserId,
        post_id: PostId,
        now: DateTime<Utc>,
    ) -> DomainResult<ShareToggleOutcome> {
        let mut tx = self.pool.begin().await.map_err(db_err)?;

        // sd39-26〜27: 取り消しは物理削除(ADR-0009)
        let deleted = sqlx::query(
            "DELETE FROM post_shares
              WHERE user_id = $1 AND post_id = $2 AND is_deleted = false",
        )
        .bind(user_id.0)
        .bind(post_id.0)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?
        .rows_affected();

        let (shared, share_count) = if deleted > 0 {
            let (cnt,): (i32,) = sqlx::query_as(
                "UPDATE posts
                    SET share_count = GREATEST(share_count - 1, 0)
                  WHERE post_id = $1
                  RETURNING share_count",
            )
            .bind(post_id.0)
            .fetch_one(&mut *tx)
            .await
            .map_err(db_err)?;
            (false, cnt)
        } else {
            // 同じ人の要求が同時に来ると、どちらの DELETE も 0 行になってここへ来る。
            // 生きている行があれば何もしない(WHERE で更新を止める)ので、件数を足すのは 1 行入れたときだけ
            let inserted = sqlx::query(
                "INSERT INTO post_shares (user_id, post_id, shared_at)
                 VALUES ($1, $2, $3)
                 ON CONFLICT (user_id, post_id)
                 DO UPDATE SET shared_at = EXCLUDED.shared_at, is_deleted = false, deleted_at = NULL
                 WHERE post_shares.is_deleted",
            )
            .bind(user_id.0)
            .bind(post_id.0)
            .bind(now)
            .execute(&mut *tx)
            .await
            .map_err(db_err)?
            .rows_affected();

            let (cnt,): (i32,) = if inserted == 1 {
                sqlx::query_as(
                    "UPDATE posts
                        SET share_count = share_count + 1
                      WHERE post_id = $1
                      RETURNING share_count",
                )
                .bind(post_id.0)
                .fetch_one(&mut *tx)
                .await
                .map_err(db_err)?
            } else {
                sqlx::query_as("SELECT share_count FROM posts WHERE post_id = $1")
                    .bind(post_id.0)
                    .fetch_one(&mut *tx)
                    .await
                    .map_err(db_err)?
            };
            (true, cnt)
        };

        tx.commit().await.map_err(db_err)?;
        Ok(ShareToggleOutcome { post_id, shared, share_count })
    }

    async fn has_poll_option(&self, post_id: PostId, sort_order: i32) -> DomainResult<bool> {
        let (exists,): (bool,) = sqlx::query_as(
            "SELECT EXISTS (
                 SELECT 1 FROM poll_options
                  WHERE post_id = $1 AND sort_order = $2
             )",
        )
        .bind(post_id.0)
        .bind(sort_order)
        .fetch_one(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(exists)
    }

    async fn vote_poll(
        &self,
        user_id: UserId,
        post_id: PostId,
        sort_order: i32,
        now: DateTime<Utc>,
    ) -> DomainResult<(bool, PostPoll)> {
        let inserted = sqlx::query(
            "INSERT INTO poll_votes (user_id, post_id, sort_order, voted_at)
             VALUES ($1, $2, $3, $4)
             ON CONFLICT (user_id, post_id) DO NOTHING",
        )
        .bind(user_id.0)
        .bind(post_id.0)
        .bind(sort_order)
        .bind(now)
        .execute(&self.pool)
        .await
        .map_err(db_err)?
        .rows_affected()
            > 0;

        let poll = self.aggregate_poll(user_id, post_id).await?;
        Ok((inserted, poll))
    }

    async fn find_post_for_delete(
        &self,
        post_id: PostId,
    ) -> DomainResult<Option<PostDeleteTarget>> {
        let row = sqlx::query_as::<_, DeleteTargetRow>(
            "SELECT p.post_id,
                    p.author_id,
                    p.visibility,
                    parent_p.author_id AS parent_author_id,
                    p.is_draft
               FROM posts p
               LEFT JOIN posts parent_p
                 ON parent_p.post_id = p.reply_to_id AND parent_p.is_deleted = false
              WHERE p.post_id = $1 AND p.is_deleted = false",
        )
        .bind(post_id.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;

        let Some(r) = row else {
            return Ok(None);
        };
        let target_rows: Vec<(i64,)> = sqlx::query_as(
            "SELECT department_id
               FROM post_visibility_targets
              WHERE post_id = $1
              ORDER BY department_id ASC",
        )
        .bind(r.post_id)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;

        Ok(Some(PostDeleteTarget {
            post_id: PostId(r.post_id),
            author_id: UserId(r.author_id),
            visibility: PostVisibility::try_from(r.visibility)?,
            visibility_department_ids: target_rows
                .into_iter()
                .map(|(d,)| DepartmentId(d))
                .collect(),
            parent_author_id: r.parent_author_id.map(UserId),
            is_draft: r.is_draft,
        }))
    }

    async fn soft_delete_post(
        &self,
        post_id: PostId,
        caller: Principal,
        deleted_at: DateTime<Utc>,
    ) -> DomainResult<bool> {
        let mut tx = self.pool.begin().await.map_err(db_err)?;

        let locked: Option<(i64,)> = sqlx::query_as(
            "SELECT post_id FROM posts WHERE post_id = $1 AND is_deleted = false FOR UPDATE",
        )
        .bind(post_id.0)
        .fetch_optional(&mut *tx)
        .await
        .map_err(db_err)?;
        if locked.is_none() {
            return Ok(false);
        }

        // sd41-8〜10: コメントの投稿を論理削除する
        sqlx::query(
            "UPDATE posts
                SET is_deleted = true, deleted_at = $2
              WHERE reply_to_id = $1 AND is_deleted = false",
        )
        .bind(post_id.0)
        .bind(deleted_at)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;

        // sd41-11〜13: いいねを論理削除し、いいね数を減らす(ADR-0011)
        sqlx::query(
            "WITH target_posts AS (
                 SELECT post_id FROM posts WHERE post_id = $1 OR reply_to_id = $1
             ),
             deleted_likes AS (
                 UPDATE post_likes
                    SET is_deleted = true, deleted_at = $2
                  WHERE post_id IN (SELECT post_id FROM target_posts)
                    AND is_deleted = false
                 RETURNING post_id
             ),
             counts AS (
                 SELECT post_id, COUNT(*)::INT AS cnt FROM deleted_likes GROUP BY post_id
             )
             UPDATE posts p
                SET like_count = GREATEST(p.like_count - c.cnt, 0)
               FROM counts c
              WHERE p.post_id = c.post_id",
        )
        .bind(post_id.0)
        .bind(deleted_at)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;

        // sd41-14〜16: 共有を論理削除し、共有数を減らす(ADR-0011)
        sqlx::query(
            "WITH target_posts AS (
                 SELECT post_id FROM posts WHERE post_id = $1 OR reply_to_id = $1
             ),
             deleted_shares AS (
                 UPDATE post_shares
                    SET is_deleted = true, deleted_at = $2
                  WHERE post_id IN (SELECT post_id FROM target_posts)
                    AND is_deleted = false
                 RETURNING post_id
             ),
             counts AS (
                 SELECT post_id, COUNT(*)::INT AS cnt FROM deleted_shares GROUP BY post_id
             )
             UPDATE posts p
                SET share_count = GREATEST(p.share_count - c.cnt, 0)
               FROM counts c
              WHERE p.post_id = c.post_id",
        )
        .bind(post_id.0)
        .bind(deleted_at)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;

        // sd41-17〜19: 投稿を論理削除する
        sqlx::query(
            "UPDATE posts
                SET is_deleted = true, deleted_at = $2
              WHERE post_id = $1 AND is_deleted = false",
        )
        .bind(post_id.0)
        .bind(deleted_at)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;

        // sd41-20〜25: 操作ログを同じトランザクションで記録する(ADR-0086 の形 1)
        match caller {
            Principal::User(uid) => {
                sqlx::query(
                    "INSERT INTO user_operation_logs (user_id, logged_at, operation, operation_detail)
                     VALUES ($1, $2, $3, $4)",
                )
                .bind(uid.0)
                .bind(deleted_at)
                .bind(UserOperation::DeletePost.code())
                .bind(post_log_detail(post_id))
                .execute(&mut *tx)
                .await
                .map_err(db_err)?;
            }
            Principal::Admin(admin_id) => {
                sqlx::query(
                    "INSERT INTO admin_operation_logs (admin_id, logged_at, operation, target_id, operation_detail)
                     VALUES ($1, $2, $3, $4, $5)",
                )
                .bind(admin_id.0)
                .bind(deleted_at)
                .bind(AdminOperation::DeletePost.code())
                .bind(post_id.0)
                .bind(None::<&str>)
                .execute(&mut *tx)
                .await
                .map_err(db_err)?;
            }
        }

        tx.commit().await.map_err(db_err)?;
        Ok(true)
    }
}

#[async_trait]
impl FollowQueryRepo for PgPostRepo {
    async fn list_followee_ids(&self, follower_id: UserId) -> DomainResult<Vec<UserId>> {
        let rows: Vec<(i64,)> = sqlx::query_as(
            "SELECT followee_id
               FROM follows
              WHERE follower_id = $1 AND is_deleted = false",
        )
        .bind(follower_id.0)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(rows.into_iter().map(|(id,)| UserId(id)).collect())
    }
}

#[async_trait]
impl DirectMessageUnreadRepo for PgPostRepo {
    async fn has_unread(&self, user_id: UserId) -> DomainResult<bool> {
        let (exists,): (bool,) = sqlx::query_as(
            "SELECT EXISTS (
                 SELECT 1
                   FROM direct_messages dm
                   JOIN direct_message_rooms r
                     ON r.direct_message_room_id = dm.direct_message_room_id
                  WHERE (r.member1_id = $1 OR r.member2_id = $1)
                    AND dm.sender_id <> $1
                    AND dm.is_read = false
                    AND dm.is_deleted = false
             )",
        )
        .bind(user_id.0)
        .fetch_one(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(exists)
    }
}

#[async_trait]
impl PostNotificationRepo for PgPostRepo {
    async fn list_bell_subscribers_in_scope(
        &self,
        author_id: UserId,
        visibility: PostVisibility,
        target_department_ids: &[DepartmentId],
    ) -> DomainResult<Vec<UserId>> {
        let dept_raw: Vec<i64> = target_department_ids.iter().map(|d| d.0).collect();
        let rows: Vec<(i64,)> = sqlx::query_as(
            "SELECT uns.setter_id
               FROM user_notification_settings uns
               JOIN users u ON u.user_id = uns.setter_id
               JOIN google_accounts g ON g.google_account_id = u.google_account_id
               LEFT JOIN profiles pr ON pr.user_id = u.user_id
              WHERE uns.target_user_id = $1
                AND uns.setter_id <> $1
                AND u.is_deleted = false
                AND g.user_status = 1
                AND (
                    $2 = 1
                    OR u.user_type = 2
                    OR ($2 = 2 AND pr.department_id = ANY($3::bigint[]))
                )",
        )
        .bind(author_id.0)
        .bind(visibility.code())
        .bind(&dept_raw)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(rows.into_iter().map(|(id,)| UserId(id)).collect())
    }

    async fn notify_users_if_enabled(
        &self,
        recipient_ids: &[UserId],
        actor_user_id: UserId,
        post_id: PostId,
        kind: i32,
        detail: &str,
        created_at: DateTime<Utc>,
    ) -> DomainResult<u64> {
        if recipient_ids.is_empty() {
            return Ok(0);
        }
        let recipient_raw: Vec<i64> = recipient_ids.iter().map(|id| id.0).collect();
        let truncated_detail: String = detail.chars().take(500).collect();
        let inserted = sqlx::query(
            "INSERT INTO notifications
                 (to_user_id, actor_user_id, post_id, notification_kind, notification_detail, created_at)
             SELECT u.user_id, $2, $3, $4, $5, $6
               FROM users u
               JOIN google_accounts g ON g.google_account_id = u.google_account_id
              WHERE u.user_id = ANY($1::bigint[])
                AND u.user_id <> $2
                AND u.is_deleted = false
                AND g.user_status = 1
                AND u.notify_on = true
                AND NOT EXISTS (
                    SELECT 1 FROM notification_type_settings nts
                     WHERE nts.user_id = u.user_id
                       AND nts.notification_kind = $4
                )",
        )
        .bind(&recipient_raw)
        .bind(actor_user_id.0)
        .bind(post_id.0)
        .bind(kind)
        .bind(&truncated_detail)
        .bind(created_at)
        .execute(&self.pool)
        .await
        .map_err(db_err)?
        .rows_affected();
        Ok(inserted)
    }
}
