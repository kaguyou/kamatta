//! 交流機能 DM(プロフィールDM・フォローDM・相手別通知設定DM・通知DM・通報DM)の PostgreSQL 実装。
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::PgPool;

use crate::domain::error::{DomainError, DomainResult};
use crate::domain::post::{PostId, PostViewer, StoredPostItem};
use crate::domain::report::{ReportId, ReportTargetType};
use crate::domain::social::{
    CreateReportInput, FOLLOW_NOTIFICATION_DETAIL, FollowFilter, FollowRepo, FollowTab,
    FollowToggleOutcome, NOTIFICATION_KIND_FOLLOW, NotificationActor, NotificationFilter,
    NotificationId, NotificationRepo, PostAuthorActionTarget, ReportRepo, ReportTargetPreview,
    SocialProfileRepo, StoredFollowUser, StoredNotificationItem, StoredUserProfile,
    UpdateProfileInput, UserNotificationSettingRepo, follow_log_detail, report_log_detail,
};
use crate::domain::user::{UserId, UserType};
use crate::domain::user_operation_log::UserOperation;
use crate::infra::db_err;
use crate::infra::pg_posts::{PgPostRepo, PostBaseRow};

pub struct PgSocialRepo {
    pool: PgPool,
    posts_repo: PgPostRepo,
}

impl PgSocialRepo {
    pub fn new(pool: PgPool) -> Self {
        let posts_repo = PgPostRepo::new(pool.clone());
        Self { pool, posts_repo }
    }
}

/// ユーザー操作ログを、呼び出し元のトランザクションの中で 1 行書く(ADR-0086 の形 1)。
async fn insert_user_operation_log(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user_id: UserId,
    operation: UserOperation,
    detail: &str,
    logged_at: DateTime<Utc>,
) -> DomainResult<()> {
    sqlx::query(
        "INSERT INTO user_operation_logs (user_id, logged_at, operation, operation_detail)
         VALUES ($1, $2, $3, $4)",
    )
    .bind(user_id.0)
    .bind(logged_at)
    .bind(operation.code())
    .bind(detail)
    .execute(&mut **tx)
    .await
    .map_err(db_err)?;
    Ok(())
}

#[derive(sqlx::FromRow)]
struct ProfileRow {
    user_id: i64,
    display_name: String,
    user_type: i32,
    college: Option<String>,
    department_name: Option<String>,
    grade: Option<i32>,
    bio: Option<String>,
    icon_url: Option<String>,
    header_url: Option<String>,
    following_count: i32,
    follower_count: i32,
}

#[derive(sqlx::FromRow)]
struct AuthorActionRow {
    post_id: i64,
    author_id: i64,
    reply_to_id: Option<i64>,
    is_pinned: bool,
}

#[derive(sqlx::FromRow)]
struct FollowUserRow {
    user_id: i64,
    display_name: String,
    user_type: i32,
    college: Option<String>,
    department_name: Option<String>,
    grade: Option<i32>,
    icon_url: Option<String>,
    is_following: bool,
    is_followed_by: bool,
}

#[derive(sqlx::FromRow)]
struct NotificationRow {
    notification_id: i64,
    notification_kind: i32,
    notification_detail: String,
    is_read: bool,
    created_at: DateTime<Utc>,
    actor_user_id: Option<i64>,
    actor_display_name: Option<String>,
    actor_user_type: Option<i32>,
    actor_icon_url: Option<String>,
    post_id: Option<i64>,
    target_post_id: Option<i64>,
    target_post_preview: Option<String>,
    reply_body: Option<String>,
    event_id: Option<i64>,
    event_title: Option<String>,
}

fn escape_like_pattern(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len() + 2);
    out.push('%');
    for ch in raw.chars() {
        match ch {
            '\\' | '%' | '_' => {
                out.push('\\');
                out.push(ch);
            }
            other => out.push(other),
        }
    }
    out.push('%');
    out
}

#[async_trait]
impl SocialProfileRepo for PgSocialRepo {
    async fn find_active_profile(
        &self,
        user_id: UserId,
    ) -> DomainResult<Option<StoredUserProfile>> {
        let row = sqlx::query_as::<_, ProfileRow>(
            "SELECT u.user_id,
                    p.display_name,
                    u.user_type,
                    d.college,
                    d.department_name,
                    p.grade,
                    p.bio,
                    p.icon_url,
                    p.header_url,
                    p.following_count,
                    p.follower_count
               FROM users u
               JOIN google_accounts g ON g.google_account_id = u.google_account_id
               JOIN profiles p ON p.user_id = u.user_id
               LEFT JOIN departments d ON d.department_id = p.department_id
              WHERE u.user_id = $1
                AND u.is_deleted = false
                AND g.user_status = 1",
        )
        .bind(user_id.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;

        match row {
            None => Ok(None),
            Some(r) => Ok(Some(StoredUserProfile {
                user_id: UserId(r.user_id),
                display_name: r.display_name,
                user_type: UserType::try_from(r.user_type)?,
                college: r.college,
                department_name: r.department_name,
                grade: r.grade,
                bio: r.bio,
                icon_url: r.icon_url,
                header_url: r.header_url,
                following_count: r.following_count,
                follower_count: r.follower_count,
            })),
        }
    }

    async fn list_author_posts(
        &self,
        author_id: UserId,
        viewer: &PostViewer,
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
              WHERE p.author_id = $1
                AND p.is_deleted = false
                AND p.is_draft = false
                AND p.reply_to_id IS NULL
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
                )
              ORDER BY p.is_pinned DESC, p.posted_at DESC, p.post_id DESC
              LIMIT $5 OFFSET $6",
        )
        .bind(author_id.0)
        .bind(viewer.user_id.0)
        .bind(is_staff)
        .bind(dept_id)
        .bind(limit)
        .bind(offset)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;

        self.posts_repo.hydrate_posts(rows, viewer.user_id).await
    }

    async fn count_author_posts(
        &self,
        author_id: UserId,
        viewer: &PostViewer,
    ) -> DomainResult<i64> {
        let is_staff = viewer.user_type == UserType::Staff;
        let dept_id = viewer.department_id.map(|d| d.0);
        let (cnt,): (i64,) = sqlx::query_as(
            "SELECT COUNT(*)::BIGINT
               FROM posts p
              WHERE p.author_id = $1
                AND p.is_deleted = false
                AND p.is_draft = false
                AND p.reply_to_id IS NULL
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
                )",
        )
        .bind(author_id.0)
        .bind(viewer.user_id.0)
        .bind(is_staff)
        .bind(dept_id)
        .fetch_one(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(cnt)
    }

    async fn list_shared_posts(
        &self,
        user_id: UserId,
        viewer: &PostViewer,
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
                    sp.display_name AS shared_by_display_name
               FROM post_shares ps
               JOIN posts p ON p.post_id = ps.post_id
               JOIN users u ON u.user_id = p.author_id
               LEFT JOIN profiles pr ON pr.user_id = p.author_id
               LEFT JOIN departments d ON d.department_id = pr.department_id
               LEFT JOIN profiles sp ON sp.user_id = ps.user_id
              WHERE ps.user_id = $1
                AND ps.is_deleted = false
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
                )
              ORDER BY ps.shared_at DESC, p.post_id DESC
              LIMIT $5 OFFSET $6",
        )
        .bind(user_id.0)
        .bind(viewer.user_id.0)
        .bind(is_staff)
        .bind(dept_id)
        .bind(limit)
        .bind(offset)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;

        self.posts_repo.hydrate_posts(rows, viewer.user_id).await
    }

    async fn find_post_for_author_action(
        &self,
        post_id: PostId,
        viewer: &PostViewer,
    ) -> DomainResult<Option<PostAuthorActionTarget>> {
        let is_staff = viewer.user_type == UserType::Staff;
        let dept_id = viewer.department_id.map(|d| d.0);
        let row = sqlx::query_as::<_, AuthorActionRow>(
            "SELECT p.post_id, p.author_id, p.reply_to_id, p.is_pinned
               FROM posts p
               LEFT JOIN posts parent ON parent.post_id = p.reply_to_id AND parent.is_deleted = false
              WHERE p.post_id = $1
                AND p.is_deleted = false
                AND p.is_draft = false
                AND (
                    p.visibility = 1
                    OR p.author_id = $2
                    OR parent.author_id = $2
                    OR $3
                    OR (
                        $4::bigint IS NOT NULL
                        AND EXISTS (
                            SELECT 1 FROM post_visibility_targets pvt
                             WHERE pvt.post_id = p.post_id
                               AND pvt.department_id = $4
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

        Ok(row.map(|r| PostAuthorActionTarget {
            post_id: PostId(r.post_id),
            author_id: UserId(r.author_id),
            reply_to_id: r.reply_to_id.map(PostId),
            is_pinned: r.is_pinned,
        }))
    }

    async fn update_post_body(
        &self,
        post_id: PostId,
        body: &str,
        updated_at: DateTime<Utc>,
    ) -> DomainResult<bool> {
        let affected = sqlx::query(
            "UPDATE posts
                SET post_body = $2, updated_at = $3
              WHERE post_id = $1 AND is_deleted = false AND is_draft = false",
        )
        .bind(post_id.0)
        .bind(body)
        .bind(updated_at)
        .execute(&self.pool)
        .await
        .map_err(db_err)?
        .rows_affected();
        Ok(affected > 0)
    }

    async fn toggle_post_pin(&self, post_id: PostId) -> DomainResult<Option<bool>> {
        let row: Option<(bool,)> = sqlx::query_as(
            "UPDATE posts
                SET is_pinned = NOT is_pinned
              WHERE post_id = $1
                AND is_deleted = false
                AND is_draft = false
                AND reply_to_id IS NULL
              RETURNING is_pinned",
        )
        .bind(post_id.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(row.map(|(pinned,)| pinned))
    }

    async fn update_profile(
        &self,
        user_id: UserId,
        input: &UpdateProfileInput,
    ) -> DomainResult<bool> {
        let affected = sqlx::query(
            "UPDATE profiles
                SET display_name = $2,
                    grade = $3,
                    bio = $4,
                    icon_url = $5,
                    header_url = $6
              WHERE user_id = $1",
        )
        .bind(user_id.0)
        .bind(&input.display_name)
        .bind(input.grade)
        .bind(input.bio.as_deref())
        .bind(input.icon_url.as_deref())
        .bind(input.header_url.as_deref())
        .execute(&self.pool)
        .await
        .map_err(db_err)?
        .rows_affected();
        Ok(affected > 0)
    }
}

#[async_trait]
impl FollowRepo for PgSocialRepo {
    async fn list_follows(
        &self,
        target_user_id: UserId,
        viewer_id: UserId,
        tab: FollowTab,
        filter: &FollowFilter,
        limit: i64,
        offset: i64,
    ) -> DomainResult<Vec<StoredFollowUser>> {
        let query_like = filter.query.as_deref().map(escape_like_pattern);
        let sql = match tab {
            FollowTab::Following => {
                "SELECT u.user_id,
                        pr.display_name,
                        u.user_type,
                        d.college,
                        d.department_name,
                        pr.grade,
                        pr.icon_url,
                        EXISTS (
                            SELECT 1 FROM follows f2
                             WHERE f2.follower_id = $2
                               AND f2.followee_id = u.user_id
                               AND f2.is_deleted = false
                        ) AS is_following,
                        EXISTS (
                            SELECT 1 FROM follows f3
                             WHERE f3.follower_id = u.user_id
                               AND f3.followee_id = $2
                               AND f3.is_deleted = false
                        ) AS is_followed_by
                   FROM follows f
                   JOIN users u ON u.user_id = f.followee_id
                   JOIN google_accounts g ON g.google_account_id = u.google_account_id
                   JOIN profiles pr ON pr.user_id = u.user_id
                   LEFT JOIN departments d ON d.department_id = pr.department_id
                  WHERE f.follower_id = $1
                    AND f.is_deleted = false
                    AND u.is_deleted = false
                    AND g.user_status = 1
                    AND ($3::text IS NULL OR pr.display_name ILIKE $3 ESCAPE '\\')
                    AND ($4::text IS NULL OR d.college = $4)
                    AND ($5::bigint IS NULL OR pr.department_id = $5)
                    AND ($6::int IS NULL OR pr.grade = $6)
                  ORDER BY f.followed_at DESC, u.user_id DESC
                  LIMIT $7 OFFSET $8"
            }
            FollowTab::Followers => {
                "SELECT u.user_id,
                        pr.display_name,
                        u.user_type,
                        d.college,
                        d.department_name,
                        pr.grade,
                        pr.icon_url,
                        EXISTS (
                            SELECT 1 FROM follows f2
                             WHERE f2.follower_id = $2
                               AND f2.followee_id = u.user_id
                               AND f2.is_deleted = false
                        ) AS is_following,
                        EXISTS (
                            SELECT 1 FROM follows f3
                             WHERE f3.follower_id = u.user_id
                               AND f3.followee_id = $2
                               AND f3.is_deleted = false
                        ) AS is_followed_by
                   FROM follows f
                   JOIN users u ON u.user_id = f.follower_id
                   JOIN google_accounts g ON g.google_account_id = u.google_account_id
                   JOIN profiles pr ON pr.user_id = u.user_id
                   LEFT JOIN departments d ON d.department_id = pr.department_id
                  WHERE f.followee_id = $1
                    AND f.is_deleted = false
                    AND u.is_deleted = false
                    AND g.user_status = 1
                    AND ($3::text IS NULL OR pr.display_name ILIKE $3 ESCAPE '\\')
                    AND ($4::text IS NULL OR d.college = $4)
                    AND ($5::bigint IS NULL OR pr.department_id = $5)
                    AND ($6::int IS NULL OR pr.grade = $6)
                  ORDER BY f.followed_at DESC, u.user_id DESC
                  LIMIT $7 OFFSET $8"
            }
        };

        let rows = sqlx::query_as::<_, FollowUserRow>(sql)
            .bind(target_user_id.0)
            .bind(viewer_id.0)
            .bind(query_like.as_deref())
            .bind(filter.college.as_deref())
            .bind(filter.department_id.map(|d| d.0))
            .bind(filter.grade)
            .bind(limit)
            .bind(offset)
            .fetch_all(&self.pool)
            .await
            .map_err(db_err)?;

        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            out.push(StoredFollowUser {
                user_id: UserId(r.user_id),
                display_name: r.display_name,
                user_type: UserType::try_from(r.user_type)?,
                college: r.college,
                department_name: r.department_name,
                grade: r.grade,
                icon_url: r.icon_url,
                is_following: r.is_following,
                is_followed_by: r.is_followed_by,
            });
        }
        Ok(out)
    }

    async fn find_relationship(
        &self,
        viewer_id: UserId,
        target_user_id: UserId,
    ) -> DomainResult<(bool, bool)> {
        let (is_following, is_followed_by): (bool, bool) = sqlx::query_as(
            "SELECT EXISTS (
                        SELECT 1 FROM follows
                         WHERE follower_id = $1 AND followee_id = $2 AND is_deleted = false
                    ),
                    EXISTS (
                        SELECT 1 FROM follows
                         WHERE follower_id = $2 AND followee_id = $1 AND is_deleted = false
                    )",
        )
        .bind(viewer_id.0)
        .bind(target_user_id.0)
        .fetch_one(&self.pool)
        .await
        .map_err(db_err)?;
        Ok((is_following, is_followed_by))
    }

    async fn toggle_follow(
        &self,
        follower_id: UserId,
        followee_id: UserId,
        now: DateTime<Utc>,
    ) -> DomainResult<FollowToggleOutcome> {
        // sd21-32〜45・sd22-28〜41: フォローDM・プロフィールDM(件数 ±1)・通知DM・ユーザー操作ログDM を
        // 1 Tx にまとめる(ADR-0086 の形 1)
        let mut tx = self.pool.begin().await.map_err(db_err)?;

        // デッドロック防止のため 2 人の profiles 行を user_id 昇順でロックする。
        // app の確認(find_active_profile)の後に相手が削除・停止されていたら、ここで行が取れず NotFound にする
        // (削除済みの follows 行を生き返らせて件数を増やさないため。product-specs/アカウントと設定.md)
        let ids = [follower_id.0, followee_id.0];
        let locked: Vec<(i64,)> = sqlx::query_as(
            "SELECT p.user_id
               FROM profiles p
               JOIN users u ON u.user_id = p.user_id
               JOIN google_accounts g ON g.google_account_id = u.google_account_id
              WHERE p.user_id = ANY($1::bigint[])
                AND u.is_deleted = false
                AND g.user_status = 1
              ORDER BY p.user_id ASC
              FOR UPDATE OF p",
        )
        .bind(&ids[..])
        .fetch_all(&mut *tx)
        .await
        .map_err(db_err)?;
        if locked.len() != 2 {
            return Err(DomainError::NotFound);
        }

        // sd21-38〜39・sd22-34〜35: フォロー解除は物理削除(ADR-0009)
        let deleted = sqlx::query(
            "DELETE FROM follows
              WHERE followee_id = $1 AND follower_id = $2 AND is_deleted = false",
        )
        .bind(followee_id.0)
        .bind(follower_id.0)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?
        .rows_affected();

        let (following, follower_count) = if deleted > 0 {
            // sd21-40〜42・sd22-36〜38: フォロー数・フォロワー数を -1(ADR-0011)
            sqlx::query(
                "UPDATE profiles
                    SET following_count = GREATEST(following_count - 1, 0)
                  WHERE user_id = $1",
            )
            .bind(follower_id.0)
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
            let (cnt,): (i32,) = sqlx::query_as(
                "UPDATE profiles
                    SET follower_count = GREATEST(follower_count - 1, 0)
                  WHERE user_id = $1
                  RETURNING follower_count",
            )
            .bind(followee_id.0)
            .fetch_one(&mut *tx)
            .await
            .map_err(db_err)?;
            (false, cnt)
        } else {
            // 同時実行でも生きている行があれば更新しない(WHERE follows.is_deleted)
            let inserted = sqlx::query(
                "INSERT INTO follows (followee_id, follower_id, followed_at)
                 VALUES ($1, $2, $3)
                 ON CONFLICT (followee_id, follower_id)
                 DO UPDATE SET followed_at = EXCLUDED.followed_at,
                               is_deleted = false,
                               deleted_at = NULL
                 WHERE follows.is_deleted",
            )
            .bind(followee_id.0)
            .bind(follower_id.0)
            .bind(now)
            .execute(&mut *tx)
            .await
            .map_err(db_err)?
            .rows_affected();

            let (cnt,): (i32,) = if inserted == 1 {
                sqlx::query(
                    "UPDATE profiles
                        SET following_count = following_count + 1
                      WHERE user_id = $1",
                )
                .bind(follower_id.0)
                .execute(&mut *tx)
                .await
                .map_err(db_err)?;
                sqlx::query_as(
                    "UPDATE profiles
                        SET follower_count = follower_count + 1
                      WHERE user_id = $1
                      RETURNING follower_count",
                )
                .bind(followee_id.0)
                .fetch_one(&mut *tx)
                .await
                .map_err(db_err)?
            } else {
                sqlx::query_as("SELECT follower_count FROM profiles WHERE user_id = $1")
                    .bind(followee_id.0)
                    .fetch_one(&mut *tx)
                    .await
                    .map_err(db_err)?
            };
            (true, cnt)
        };

        // sd21-35〜37・sd22-31〜33: 新しくフォローしたときだけ、通知設定がオンの相手に通知する(種別 4)。
        // 相手が利用中であることは、上のロックで確かめてある
        if following {
            sqlx::query(
                "INSERT INTO notifications
                 (to_user_id, actor_user_id, notification_kind, notification_detail, created_at)
             SELECT u.user_id, $2, $3, $4, $5
               FROM users u
              WHERE u.user_id = $1
                AND u.notify_on = true
                AND NOT EXISTS (
                    SELECT 1 FROM notification_type_settings nts
                     WHERE nts.user_id = u.user_id
                       AND nts.notification_kind = $3
                )",
            )
            .bind(followee_id.0)
            .bind(follower_id.0)
            .bind(NOTIFICATION_KIND_FOLLOW)
            .bind(FOLLOW_NOTIFICATION_DETAIL)
            .bind(now)
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
        }

        // sd21-43〜45・sd22-39〜41: フォロー・解除を記録する(種別 17)
        insert_user_operation_log(
            &mut tx,
            follower_id,
            UserOperation::ToggleFollow,
            &follow_log_detail(following, followee_id),
            now,
        )
        .await?;

        tx.commit().await.map_err(db_err)?;
        Ok(FollowToggleOutcome { user_id: followee_id, following, follower_count })
    }
}

#[async_trait]
impl UserNotificationSettingRepo for PgSocialRepo {
    async fn is_enabled(&self, setter_id: UserId, target_user_id: UserId) -> DomainResult<bool> {
        let (exists,): (bool,) = sqlx::query_as(
            "SELECT EXISTS (
                 SELECT 1 FROM user_notification_settings
                  WHERE target_user_id = $1 AND setter_id = $2
             )",
        )
        .bind(target_user_id.0)
        .bind(setter_id.0)
        .fetch_one(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(exists)
    }

    async fn toggle(
        &self,
        setter_id: UserId,
        target_user_id: UserId,
        now: DateTime<Utc>,
    ) -> DomainResult<bool> {
        let mut tx = self.pool.begin().await.map_err(db_err)?;
        let deleted = sqlx::query(
            "DELETE FROM user_notification_settings
              WHERE target_user_id = $1 AND setter_id = $2",
        )
        .bind(target_user_id.0)
        .bind(setter_id.0)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?
        .rows_affected();

        let enabled = if deleted > 0 {
            false
        } else {
            sqlx::query(
                "INSERT INTO user_notification_settings (target_user_id, setter_id, created_at)
                 VALUES ($1, $2, $3)
                 ON CONFLICT (target_user_id, setter_id) DO NOTHING",
            )
            .bind(target_user_id.0)
            .bind(setter_id.0)
            .bind(now)
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
            true
        };
        tx.commit().await.map_err(db_err)?;
        Ok(enabled)
    }
}

#[async_trait]
impl NotificationRepo for PgSocialRepo {
    async fn list_and_mark_read(
        &self,
        user_id: UserId,
        filter: NotificationFilter,
        limit: i64,
        offset: i64,
    ) -> DomainResult<(Vec<StoredNotificationItem>, u64)> {
        let mut tx = self.pool.begin().await.map_err(db_err)?;
        // タブの分け方(product-specs/通知.md): イベントを指す通知とイベント専用の種類(6〜8・10〜12)は
        // 「イベント」、それ以外(投稿を指す通知とフォロー)は「投稿」
        let filter_code: i32 = match filter {
            NotificationFilter::All => 0,
            NotificationFilter::Posts => 1,
            NotificationFilter::Events => 2,
        };

        let rows = sqlx::query_as::<_, NotificationRow>(
            "SELECT n.notification_id,
                    n.notification_kind,
                    n.notification_detail,
                    n.is_read,
                    n.created_at,
                    n.actor_user_id,
                    ap.display_name AS actor_display_name,
                    au.user_type AS actor_user_type,
                    ap.icon_url AS actor_icon_url,
                    n.post_id,
                    COALESCE(p.reply_to_id, n.post_id) AS target_post_id,
                    CASE WHEN p.reply_to_id IS NOT NULL THEN parent.post_body ELSE p.post_body END AS target_post_preview,
                    CASE WHEN p.reply_to_id IS NOT NULL THEN p.post_body ELSE NULL END AS reply_body,
                    n.event_id,
                    e.event_title
               FROM notifications n
               LEFT JOIN users au ON au.user_id = n.actor_user_id
               LEFT JOIN profiles ap ON ap.user_id = n.actor_user_id
               LEFT JOIN posts p ON p.post_id = n.post_id AND p.is_deleted = false
               LEFT JOIN posts parent ON parent.post_id = p.reply_to_id AND parent.is_deleted = false
               LEFT JOIN events e ON e.event_id = n.event_id AND e.is_deleted = false
              WHERE n.to_user_id = $1
                AND (
                    $4 = 0
                    OR ($4 = 1 AND n.event_id IS NULL AND n.notification_kind NOT IN (6, 7, 8, 10, 11, 12))
                    OR ($4 = 2 AND (n.event_id IS NOT NULL OR n.notification_kind IN (6, 7, 8, 10, 11, 12)))
                )
              ORDER BY n.created_at DESC, n.notification_id DESC
              LIMIT $2 OFFSET $3",
        )
        .bind(user_id.0)
        .bind(limit)
        .bind(offset)
        .bind(filter_code)
        .fetch_all(&mut *tx)
        .await
        .map_err(db_err)?;

        let unread_ids: Vec<i64> =
            rows.iter().filter(|r| !r.is_read).map(|r| r.notification_id).collect();
        let marked = if unread_ids.is_empty() {
            0
        } else {
            // sd16-6〜8: 取得した通知を既読にする
            sqlx::query(
                "UPDATE notifications
                    SET is_read = true
                  WHERE to_user_id = $1
                    AND notification_id = ANY($2::bigint[])
                    AND is_read = false",
            )
            .bind(user_id.0)
            .bind(&unread_ids)
            .execute(&mut *tx)
            .await
            .map_err(db_err)?
            .rows_affected()
        };

        tx.commit().await.map_err(db_err)?;

        let mut items = Vec::with_capacity(rows.len());
        for r in rows {
            let actor = match (r.actor_user_id, r.actor_display_name, r.actor_user_type) {
                (Some(uid), Some(name), Some(ut)) => Some(NotificationActor {
                    user_id: UserId(uid),
                    display_name: name,
                    user_type: UserType::try_from(ut)?,
                    icon_url: r.actor_icon_url,
                }),
                _ => None,
            };
            items.push(StoredNotificationItem {
                notification_id: NotificationId(r.notification_id),
                notification_kind: r.notification_kind,
                detail: r.notification_detail,
                was_read: r.is_read,
                created_at: r.created_at,
                actor,
                post_id: r.post_id.map(PostId),
                target_post_id: r.target_post_id.map(PostId),
                target_post_preview: r.target_post_preview,
                reply_body: r.reply_body,
                event_id: r.event_id,
                event_title: r.event_title,
            });
        }
        Ok((items, marked))
    }
}

impl PgSocialRepo {
    async fn has_unhandled_report<'e, E>(
        executor: E,
        reporter_id: UserId,
        target_type: ReportTargetType,
        target_id: i64,
    ) -> DomainResult<bool>
    where
        E: sqlx::Executor<'e, Database = sqlx::Postgres>,
    {
        let sql = match target_type {
            ReportTargetType::Post => {
                "SELECT EXISTS (
                     SELECT 1 FROM reports r
                     JOIN post_reports s ON s.report_id = r.report_id
                    WHERE r.reporter_id = $1 AND r.report_status = 1 AND s.post_id = $2
                 )"
            }
            ReportTargetType::User => {
                "SELECT EXISTS (
                     SELECT 1 FROM reports r
                     JOIN user_reports s ON s.report_id = r.report_id
                    WHERE r.reporter_id = $1 AND r.report_status = 1 AND s.reported_user_id = $2
                 )"
            }
            ReportTargetType::Event => {
                "SELECT EXISTS (
                     SELECT 1 FROM reports r
                     JOIN event_reports s ON s.report_id = r.report_id
                    WHERE r.reporter_id = $1 AND r.report_status = 1 AND s.event_id = $2
                 )"
            }
            ReportTargetType::Question => {
                "SELECT EXISTS (
                     SELECT 1 FROM reports r
                     JOIN question_reports s ON s.report_id = r.report_id
                    WHERE r.reporter_id = $1 AND r.report_status = 1 AND s.question_id = $2
                 )"
            }
            ReportTargetType::DirectMessage => {
                "SELECT EXISTS (
                     SELECT 1 FROM reports r
                     JOIN direct_message_reports s ON s.report_id = r.report_id
                    WHERE r.reporter_id = $1 AND r.report_status = 1 AND s.direct_message_id = $2
                 )"
            }
        };
        let (exists,): (bool,) = sqlx::query_as(sql)
            .bind(reporter_id.0)
            .bind(target_id)
            .fetch_one(executor)
            .await
            .map_err(db_err)?;
        Ok(exists)
    }
}

#[async_trait]
impl ReportRepo for PgSocialRepo {
    async fn find_target_preview(
        &self,
        viewer: &PostViewer,
        target_type: ReportTargetType,
        target_id: i64,
    ) -> DomainResult<Option<ReportTargetPreview>> {
        let is_staff = viewer.user_type == UserType::Staff;
        let dept_id = viewer.department_id.map(|d| d.0);

        let preview_base: Option<(String, Option<UserType>, String, Option<DateTime<Utc>>)> =
            match target_type {
                ReportTargetType::Post => {
                    let row: Option<(String, i32, String, DateTime<Utc>)> = sqlx::query_as(
                        "SELECT COALESCE(pr.display_name, ''), u.user_type, p.post_body, p.posted_at
                           FROM posts p
                           JOIN users u ON u.user_id = p.author_id
                           LEFT JOIN profiles pr ON pr.user_id = p.author_id
                           LEFT JOIN posts parent ON parent.post_id = p.reply_to_id AND parent.is_deleted = false
                          WHERE p.post_id = $1
                            AND p.is_deleted = false
                            AND p.is_draft = false
                            AND (
                                p.visibility = 1
                                OR p.author_id = $2
                                OR parent.author_id = $2
                                OR $3
                                OR (
                                    $4::bigint IS NOT NULL
                                    AND EXISTS (
                                        SELECT 1 FROM post_visibility_targets pvt
                                         WHERE pvt.post_id = p.post_id
                                           AND pvt.department_id = $4
                                    )
                                )
                            )",
                    )
                    .bind(target_id)
                    .bind(viewer.user_id.0)
                    .bind(is_staff)
                    .bind(dept_id)
                    .fetch_optional(&self.pool)
                    .await
                    .map_err(db_err)?;
                    match row {
                        None => None,
                        Some((name, ut, body, at)) => {
                            Some((name, Some(UserType::try_from(ut)?), body, Some(at)))
                        }
                    }
                }
                ReportTargetType::User => {
                    let row: Option<(String, i32, Option<String>, Option<String>, Option<i32>)> =
                        sqlx::query_as(
                            "SELECT p.display_name, u.user_type, d.college, d.department_name, p.grade
                               FROM users u
                               JOIN google_accounts g ON g.google_account_id = u.google_account_id
                               JOIN profiles p ON p.user_id = u.user_id
                               LEFT JOIN departments d ON d.department_id = p.department_id
                              WHERE u.user_id = $1
                                AND u.is_deleted = false
                                AND g.user_status = 1",
                        )
                        .bind(target_id)
                        .fetch_optional(&self.pool)
                        .await
                        .map_err(db_err)?;
                    match row {
                        None => None,
                        Some((name, ut_raw, college, dept, grade)) => {
                            let ut = UserType::try_from(ut_raw)?;
                            let summary = if ut == UserType::Staff {
                                "教職員".to_string()
                            } else {
                                let mut parts = Vec::new();
                                if let Some(c) = college {
                                    parts.push(c);
                                }
                                if let Some(d) = dept {
                                    parts.push(d);
                                }
                                let aff = parts.join("・");
                                match grade {
                                    Some(g) if !aff.is_empty() => format!("{aff} {g}年"),
                                    Some(g) => format!("{g}年"),
                                    None => aff,
                                }
                            };
                            Some((name, Some(ut), summary, None))
                        }
                    }
                }
                ReportTargetType::Event => {
                    let row: Option<(String, String, DateTime<Utc>)> = sqlx::query_as(
                        "SELECT e.organizer_display_name, e.event_title, e.starts_at
                           FROM events e
                          WHERE e.event_id = $1
                            AND e.is_deleted = false
                            AND (
                                e.visibility = 1
                                OR e.organizer_id = $2
                                OR $3
                                OR (
                                    $4::bigint IS NOT NULL
                                    AND EXISTS (
                                        SELECT 1 FROM event_visibility_targets evt
                                         WHERE evt.event_id = e.event_id
                                           AND evt.department_id = $4
                                    )
                                )
                            )",
                    )
                    .bind(target_id)
                    .bind(viewer.user_id.0)
                    .bind(is_staff)
                    .bind(dept_id)
                    .fetch_optional(&self.pool)
                    .await
                    .map_err(db_err)?;
                    row.map(|(org, title, at)| (org, None, title, Some(at)))
                }
                ReportTargetType::Question => {
                    let row: Option<(String, i32, String, DateTime<Utc>)> = sqlx::query_as(
                        "SELECT COALESCE(pr.display_name, ''), u.user_type, q.question_body, q.posted_at
                           FROM event_questions q
                           JOIN events e ON e.event_id = q.event_id AND e.is_deleted = false
                           JOIN users u ON u.user_id = q.author_id
                           LEFT JOIN profiles pr ON pr.user_id = q.author_id
                          WHERE q.question_id = $1
                            AND q.is_deleted = false
                            AND (
                                e.visibility = 1
                                OR e.organizer_id = $2
                                OR $3
                                OR (
                                    $4::bigint IS NOT NULL
                                    AND EXISTS (
                                        SELECT 1 FROM event_visibility_targets evt
                                         WHERE evt.event_id = e.event_id
                                           AND evt.department_id = $4
                                    )
                                )
                            )",
                    )
                    .bind(target_id)
                    .bind(viewer.user_id.0)
                    .bind(is_staff)
                    .bind(dept_id)
                    .fetch_optional(&self.pool)
                    .await
                    .map_err(db_err)?;
                    match row {
                        None => None,
                        Some((name, ut, body, at)) => {
                            Some((name, Some(UserType::try_from(ut)?), body, Some(at)))
                        }
                    }
                }
                ReportTargetType::DirectMessage => {
                    let row: Option<(String, i32, Option<String>, DateTime<Utc>)> = sqlx::query_as(
                        "SELECT COALESCE(pr.display_name, ''), u.user_type, dm.message_body, dm.sent_at
                           FROM direct_messages dm
                           JOIN direct_message_rooms r
                             ON r.direct_message_room_id = dm.direct_message_room_id
                           JOIN users u ON u.user_id = dm.sender_id
                           LEFT JOIN profiles pr ON pr.user_id = dm.sender_id
                          WHERE dm.direct_message_id = $1
                            AND dm.is_deleted = false
                            AND (r.member1_id = $2 OR r.member2_id = $2)",
                    )
                    .bind(target_id)
                    .bind(viewer.user_id.0)
                    .fetch_optional(&self.pool)
                    .await
                    .map_err(db_err)?;
                    match row {
                        None => None,
                        Some((name, ut, body, at)) => Some((
                            name,
                            Some(UserType::try_from(ut)?),
                            body.unwrap_or_else(|| "（添付メッセージ）".into()),
                            Some(at),
                        )),
                    }
                }
            };

        let Some((display_name, user_type, summary, occurred_at)) = preview_base else {
            return Ok(None);
        };
        let already_reported =
            Self::has_unhandled_report(&self.pool, viewer.user_id, target_type, target_id).await?;
        Ok(Some(ReportTargetPreview {
            target_type,
            target_id,
            display_name,
            user_type,
            summary,
            occurred_at,
            already_reported,
        }))
    }

    async fn create_report(
        &self,
        reporter_id: UserId,
        input: &CreateReportInput,
        reported_at: DateTime<Utc>,
    ) -> DomainResult<ReportId> {
        // sd06-21〜23: 行ロック + 未対応重複確認 + reports と対象表 INSERT を 1 Tx で行う(ADR-0053・ADR-0086)
        let mut tx = self.pool.begin().await.map_err(db_err)?;

        // 通報者の users 行をロックし、同一通報者の同時二重送信を直列化する。
        // 外部キーの確認(FOR KEY SHARE)とは衝突させないため FOR NO KEY UPDATE にする
        let locked: Option<(i64,)> =
            sqlx::query_as("SELECT user_id FROM users WHERE user_id = $1 FOR NO KEY UPDATE")
                .bind(reporter_id.0)
                .fetch_optional(&mut *tx)
                .await
                .map_err(db_err)?;
        if locked.is_none() {
            return Err(DomainError::Unauthorized);
        }

        // product-specs/通報.md: 未対応(report_status = 1)の間は重ねて通報できない
        if Self::has_unhandled_report(&mut *tx, reporter_id, input.target_type, input.target_id)
            .await?
        {
            return Err(DomainError::Conflict("すでに通報済みです".into()));
        }

        let (report_id,): (i64,) = sqlx::query_as(
            "INSERT INTO reports
                 (reporter_id, report_reason, report_detail, reported_at, report_status)
             VALUES ($1, $2, $3, $4, 1)
             RETURNING report_id",
        )
        .bind(reporter_id.0)
        .bind(input.reason.code())
        .bind(input.detail.as_deref())
        .bind(reported_at)
        .fetch_one(&mut *tx)
        .await
        .map_err(db_err)?;

        let subtype_sql = match input.target_type {
            ReportTargetType::Post => {
                "INSERT INTO post_reports (report_id, post_id) VALUES ($1, $2)"
            }
            ReportTargetType::User => {
                "INSERT INTO user_reports (report_id, reported_user_id) VALUES ($1, $2)"
            }
            ReportTargetType::Event => {
                "INSERT INTO event_reports (report_id, event_id) VALUES ($1, $2)"
            }
            ReportTargetType::Question => {
                "INSERT INTO question_reports (report_id, question_id) VALUES ($1, $2)"
            }
            ReportTargetType::DirectMessage => {
                "INSERT INTO direct_message_reports (report_id, direct_message_id) VALUES ($1, $2)"
            }
        };
        sqlx::query(subtype_sql)
            .bind(report_id)
            .bind(input.target_id)
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;

        // sd06-24〜26: 通報を記録する(種別 19)
        let report_id = ReportId(report_id);
        insert_user_operation_log(
            &mut tx,
            reporter_id,
            UserOperation::CreateReport,
            &report_log_detail(report_id, input),
            reported_at,
        )
        .await?;

        tx.commit().await.map_err(db_err)?;
        Ok(report_id)
    }
}
