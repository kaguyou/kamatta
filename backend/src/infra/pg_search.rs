//! 検索(sd15)の PostgreSQL 実装(検索履歴DM・投稿検索・施設検索・ユーザー検索・イベント/予定読み取り)。
//! 文字列一致は ADR-0091 に従い `ILIKE ... ESCAPE '\'` を使う。
use std::collections::{HashMap, HashSet};

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::PgPool;

use crate::domain::department::DepartmentId;
use crate::domain::error::DomainResult;
use crate::domain::facility::{
    BuildingId, CongestionLevel, CongestionSummary, FacilityId, FacilityKind,
};
use crate::domain::media::MediaKind;
use crate::domain::post::{
    PollOptionItem, PostAuthor, PostFilter, PostId, PostPoll, PostViewer, PostVisibility,
    StoredPostItem, StoredPostMedia,
};
use crate::domain::search::{
    NextScheduleCandidate, NextScheduleKind, SearchEventItem, SearchEventQueryRepo,
    SearchFacilityItem, SearchFacilityQueryRepo, SearchHistoryRepo, SearchPostQueryRepo,
    SearchPostSort, SearchUserItem, SearchUserQueryRepo, escape_like_pattern,
};
use crate::domain::user::{UserId, UserType};
use crate::infra::db_err;

pub struct PgSearchRepo {
    pool: PgPool,
}

impl PgSearchRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    async fn hydrate_posts(
        &self,
        rows: Vec<SearchPostRow>,
        viewer_id: UserId,
    ) -> DomainResult<Vec<StoredPostItem>> {
        if rows.is_empty() {
            return Ok(Vec::new());
        }
        let post_ids: Vec<i64> = rows.iter().map(|r| r.post_id).collect();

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
                shared_by_display_name: None,
                media: media_map.remove(&pid).unwrap_or_default(),
                poll,
            });
        }
        Ok(items)
    }
}

#[derive(sqlx::FromRow)]
struct ViewerRow {
    user_id: i64,
    user_type: i32,
    department_id: Option<i64>,
}

#[derive(sqlx::FromRow)]
struct SearchPostRow {
    post_id: i64,
    reply_to_id: Option<i64>,
    author_id: i64,
    author_display_name: String,
    author_user_type: i32,
    author_college: Option<String>,
    author_department_name: Option<String>,
    author_grade: Option<i32>,
    author_icon_url: Option<String>,
    post_body: String,
    post_place: Option<String>,
    visibility: i32,
    posted_at: DateTime<Utc>,
    updated_at: Option<DateTime<Utc>>,
    is_pinned: bool,
    like_count: i32,
    share_count: i32,
}

#[derive(sqlx::FromRow)]
struct FacilitySearchRow {
    facility_id: i64,
    facility_name: String,
    facility_kind: i32,
    building_id: Option<i64>,
    building_name: Option<String>,
    floor_number: Option<i32>,
}

#[derive(sqlx::FromRow)]
struct CongestionCountRow {
    facility_id: i64,
    empty_count: i64,
    moderate_count: i64,
    crowded_count: i64,
    my_level: Option<i32>,
}

#[derive(sqlx::FromRow)]
struct UserSearchRow {
    user_id: i64,
    display_name: String,
    user_type: i32,
    college: Option<String>,
    department_name: Option<String>,
    grade: Option<i32>,
    bio: Option<String>,
    icon_url: Option<String>,
}

#[derive(sqlx::FromRow)]
struct ScheduleCandidateRow {
    schedule_id: i64,
    schedule_title: String,
    category: i32,
    starts_at: DateTime<Utc>,
    ends_at: DateTime<Utc>,
    all_day: bool,
    schedule_place: Option<String>,
}

#[derive(sqlx::FromRow)]
struct EventCandidateRow {
    event_id: i64,
    event_title: String,
    starts_at: DateTime<Utc>,
    ends_at: DateTime<Utc>,
    facility_name: Option<String>,
    event_place: Option<String>,
}

#[derive(sqlx::FromRow)]
struct EventSearchRow {
    event_id: i64,
    event_title: String,
    organizer_id: i64,
    organizer_display_name: String,
    cover_image_url: Option<String>,
    starts_at: DateTime<Utc>,
    ends_at: DateTime<Utc>,
    venue_type: i32,
    facility_name: Option<String>,
    event_place: Option<String>,
    event_status: i32,
    visibility: i32,
}

#[async_trait]
impl SearchHistoryRepo for PgSearchRepo {
    async fn list_recent(&self, user_id: UserId, limit: i64) -> DomainResult<Vec<String>> {
        let rows: Vec<(String,)> = sqlx::query_as(
            "SELECT keyword
               FROM search_histories
              WHERE user_id = $1
              ORDER BY searched_at DESC, keyword ASC
              LIMIT $2",
        )
        .bind(user_id.0)
        .bind(limit)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(rows.into_iter().map(|(k,)| k).collect())
    }

    async fn upsert(
        &self,
        user_id: UserId,
        keyword: &str,
        searched_at: DateTime<Utc>,
    ) -> DomainResult<()> {
        sqlx::query(
            "INSERT INTO search_histories (user_id, keyword, searched_at)
             VALUES ($1, $2, $3)
             ON CONFLICT (user_id, keyword) DO UPDATE
               SET searched_at = EXCLUDED.searched_at",
        )
        .bind(user_id.0)
        .bind(keyword)
        .bind(searched_at)
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(())
    }
}

#[async_trait]
impl SearchPostQueryRepo for PgSearchRepo {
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

    async fn list_recent_visible_post_texts(
        &self,
        viewer: &PostViewer,
        since: DateTime<Utc>,
        limit: i64,
    ) -> DomainResult<Vec<(String, Option<String>)>> {
        let is_staff = viewer.user_type == UserType::Staff;
        let dept_id = viewer.department_id.map(|d| d.0);
        let rows: Vec<(String, Option<String>)> = sqlx::query_as(
            "SELECT p.post_body, p.post_place
               FROM posts p
               JOIN users u ON u.user_id = p.author_id
              WHERE p.is_deleted = false
                AND p.is_draft = false
                AND p.reply_to_id IS NULL
                AND u.is_deleted = false
                AND p.posted_at >= $4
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
              ORDER BY p.posted_at DESC, p.post_id DESC
              LIMIT $5",
        )
        .bind(viewer.user_id.0)
        .bind(is_staff)
        .bind(dept_id)
        .bind(since)
        .bind(limit)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(rows)
    }

    async fn search_visible_posts(
        &self,
        viewer: &PostViewer,
        keyword: &str,
        sort: SearchPostSort,
        filter: &PostFilter,
        limit: i64,
        offset: i64,
    ) -> DomainResult<Vec<StoredPostItem>> {
        let is_staff = viewer.user_type == UserType::Staff;
        let dept_id = viewer.department_id.map(|d| d.0);
        let pattern = escape_like_pattern(keyword);
        let sql: &'static str = match sort {
            SearchPostSort::Popular => {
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
                        p.share_count
                   FROM posts p
                   JOIN users u ON u.user_id = p.author_id
                   LEFT JOIN profiles pr ON pr.user_id = p.author_id
                   LEFT JOIN departments d ON d.department_id = pr.department_id
                  WHERE p.is_deleted = false
                    AND p.is_draft = false
                    AND p.reply_to_id IS NULL
                    AND u.is_deleted = false
                    AND (
                        p.post_body ILIKE $4 ESCAPE '\\'
                        OR COALESCE(p.post_place, '') ILIKE $4 ESCAPE '\\'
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
                  ORDER BY (p.like_count + p.share_count) DESC, p.posted_at DESC, p.post_id DESC
                  LIMIT $8 OFFSET $9"
            }
            SearchPostSort::Latest => {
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
                        p.share_count
                   FROM posts p
                   JOIN users u ON u.user_id = p.author_id
                   LEFT JOIN profiles pr ON pr.user_id = p.author_id
                   LEFT JOIN departments d ON d.department_id = pr.department_id
                  WHERE p.is_deleted = false
                    AND p.is_draft = false
                    AND p.reply_to_id IS NULL
                    AND u.is_deleted = false
                    AND (
                        p.post_body ILIKE $4 ESCAPE '\\'
                        OR COALESCE(p.post_place, '') ILIKE $4 ESCAPE '\\'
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
                  ORDER BY p.posted_at DESC, p.post_id DESC
                  LIMIT $8 OFFSET $9"
            }
        };
        let rows = sqlx::query_as::<_, SearchPostRow>(sql)
            .bind(viewer.user_id.0)
            .bind(is_staff)
            .bind(dept_id)
            .bind(&pattern)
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
}

#[async_trait]
impl SearchFacilityQueryRepo for PgSearchRepo {
    async fn search_facilities(
        &self,
        keyword: &str,
        viewer_id: UserId,
        congestion_since: DateTime<Utc>,
        limit: i64,
    ) -> DomainResult<Vec<SearchFacilityItem>> {
        let pattern = escape_like_pattern(keyword);
        let rows = sqlx::query_as::<_, FacilitySearchRow>(
            "SELECT f.facility_id,
                    f.facility_name,
                    f.facility_kind,
                    f.building_id,
                    b.building_name,
                    f.floor_number
               FROM facilities f
               LEFT JOIN buildings b ON b.building_id = f.building_id
              WHERE f.facility_name ILIKE $1 ESCAPE '\\'
                 OR COALESCE(b.building_name, '') ILIKE $1 ESCAPE '\\'
              ORDER BY f.facility_kind DESC, f.facility_name ASC, f.facility_id ASC
              LIMIT $2",
        )
        .bind(&pattern)
        .bind(limit)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;

        if rows.is_empty() {
            return Ok(Vec::new());
        }

        let shared_ids: Vec<i64> = rows
            .iter()
            .filter(|r| r.facility_kind == FacilityKind::Shared.code())
            .map(|r| r.facility_id)
            .collect();

        let mut congestion_map: HashMap<i64, CongestionSummary> = HashMap::new();
        if !shared_ids.is_empty() {
            let counts = sqlx::query_as::<_, CongestionCountRow>(
                "SELECT cs.facility_id,
                        COUNT(*) FILTER (WHERE cs.level = 1)::BIGINT AS empty_count,
                        COUNT(*) FILTER (WHERE cs.level = 2)::BIGINT AS moderate_count,
                        COUNT(*) FILTER (WHERE cs.level = 3)::BIGINT AS crowded_count,
                        MAX(CASE WHEN cs.user_id = $3 THEN cs.level END) AS my_level
                   FROM congestion_statuses cs
                  WHERE cs.facility_id = ANY($1::bigint[])
                    AND cs.is_deleted = false
                    AND cs.selected_at >= $2
                  GROUP BY cs.facility_id",
            )
            .bind(&shared_ids)
            .bind(congestion_since)
            .bind(viewer_id.0)
            .fetch_all(&self.pool)
            .await
            .map_err(db_err)?;

            for c in counts {
                let my_level = c.my_level.map(CongestionLevel::try_from).transpose()?;
                congestion_map.insert(
                    c.facility_id,
                    CongestionSummary::from_counts(
                        FacilityId(c.facility_id),
                        c.empty_count,
                        c.moderate_count,
                        c.crowded_count,
                        my_level,
                    ),
                );
            }
        }

        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            let fid = FacilityId(r.facility_id);
            let congestion = if r.facility_kind == FacilityKind::Shared.code() {
                Some(
                    congestion_map
                        .remove(&r.facility_id)
                        .unwrap_or_else(|| CongestionSummary::from_counts(fid, 0, 0, 0, None)),
                )
            } else {
                None
            };
            out.push(SearchFacilityItem {
                facility_id: fid,
                facility_name: r.facility_name,
                facility_kind: r.facility_kind,
                building_id: r.building_id.map(BuildingId),
                building_name: r.building_name,
                floor_number: r.floor_number,
                congestion,
                today_event_count: 0,
            });
        }
        Ok(out)
    }
}

#[async_trait]
impl SearchUserQueryRepo for PgSearchRepo {
    async fn search_active_users(
        &self,
        keyword: &str,
        filter: &PostFilter,
        limit: i64,
        offset: i64,
    ) -> DomainResult<Vec<SearchUserItem>> {
        let pattern = escape_like_pattern(keyword);
        let rows = sqlx::query_as::<_, UserSearchRow>(
            "SELECT u.user_id,
                    pr.display_name,
                    u.user_type,
                    d.college,
                    d.department_name,
                    pr.grade,
                    pr.bio,
                    pr.icon_url
               FROM users u
               JOIN profiles pr ON pr.user_id = u.user_id
               LEFT JOIN departments d ON d.department_id = pr.department_id
              WHERE u.is_deleted = false
                AND (
                    pr.display_name ILIKE $1 ESCAPE '\\'
                    OR COALESCE(pr.bio, '') ILIKE $1 ESCAPE '\\'
                )
                AND ($2::text IS NULL OR d.college = $2)
                AND ($3::bigint IS NULL OR pr.department_id = $3)
                AND ($4::int IS NULL OR pr.grade = $4)
              ORDER BY pr.display_name ASC, u.user_id ASC
              LIMIT $5 OFFSET $6",
        )
        .bind(&pattern)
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
            out.push(SearchUserItem {
                user_id: UserId(r.user_id),
                display_name: r.display_name,
                user_type: UserType::try_from(r.user_type)?,
                college: r.college,
                department_name: r.department_name,
                grade: r.grade,
                bio: r.bio,
                icon_url: r.icon_url,
            });
        }
        Ok(out)
    }
}

#[async_trait]
impl SearchEventQueryRepo for PgSearchRepo {
    async fn list_upcoming_user_schedules(
        &self,
        user_id: UserId,
        jst_today_start_utc: DateTime<Utc>,
    ) -> DomainResult<Vec<NextScheduleCandidate>> {
        let rows = sqlx::query_as::<_, ScheduleCandidateRow>(
            "SELECT schedule_id,
                    schedule_title,
                    category,
                    starts_at,
                    ends_at,
                    all_day,
                    schedule_place
               FROM user_schedules
              WHERE user_id = $1
                AND is_deleted = false
                AND starts_at >= $2
              ORDER BY starts_at ASC, schedule_id ASC
              LIMIT 50",
        )
        .bind(user_id.0)
        .bind(jst_today_start_utc)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;

        Ok(rows
            .into_iter()
            .map(|r| NextScheduleCandidate {
                kind: NextScheduleKind::UserSchedule,
                id: r.schedule_id,
                title: r.schedule_title,
                starts_at: r.starts_at,
                ends_at: r.ends_at,
                all_day: r.all_day,
                category: Some(r.category),
                place: r.schedule_place,
            })
            .collect())
    }

    async fn list_upcoming_user_events(
        &self,
        viewer: &PostViewer,
        now: DateTime<Utc>,
    ) -> DomainResult<Vec<NextScheduleCandidate>> {
        let is_staff = viewer.user_type == UserType::Staff;
        let dept_id = viewer.department_id.map(|d| d.0);
        // product-specs/検索.md: 参加するイベント・自分が主催するイベント。中止(2)・削除は出さない
        let rows = sqlx::query_as::<_, EventCandidateRow>(
            "SELECT e.event_id,
                    e.event_title,
                    e.starts_at,
                    e.ends_at,
                    f.facility_name,
                    e.event_place
               FROM events e
               JOIN users u ON u.user_id = e.organizer_id
               LEFT JOIN facilities f ON f.facility_id = e.facility_id
              WHERE e.is_deleted = false
                AND e.event_status = 1
                AND u.is_deleted = false
                AND e.starts_at > $4
                AND (
                    e.organizer_id = $1
                    OR EXISTS (
                        SELECT 1 FROM event_participations ep
                         WHERE ep.event_id = e.event_id
                           AND ep.user_id = $1
                           AND ep.participation_status = 1
                           AND ep.is_deleted = false
                    )
                )
                AND (
                    e.visibility = 1
                    OR e.organizer_id = $1
                    OR $2
                    OR (
                        $3::bigint IS NOT NULL
                        AND EXISTS (
                            SELECT 1 FROM event_visibility_targets evt
                             WHERE evt.event_id = e.event_id
                               AND evt.department_id = $3
                        )
                    )
                )
              ORDER BY e.starts_at ASC, e.event_id ASC
              LIMIT 50",
        )
        .bind(viewer.user_id.0)
        .bind(is_staff)
        .bind(dept_id)
        .bind(now)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;

        Ok(rows
            .into_iter()
            .map(|r| NextScheduleCandidate {
                kind: NextScheduleKind::Event,
                id: r.event_id,
                title: r.event_title,
                starts_at: r.starts_at,
                ends_at: r.ends_at,
                all_day: false,
                category: None,
                place: r.facility_name.or(r.event_place),
            })
            .collect())
    }

    async fn search_visible_events(
        &self,
        viewer: &PostViewer,
        keyword: &str,
        limit: i64,
        offset: i64,
    ) -> DomainResult<Vec<SearchEventItem>> {
        let is_staff = viewer.user_type == UserType::Staff;
        let dept_id = viewer.department_id.map(|d| d.0);
        let pattern = escape_like_pattern(keyword);
        let rows = sqlx::query_as::<_, EventSearchRow>(
            "SELECT e.event_id,
                    e.event_title,
                    e.organizer_id,
                    e.organizer_display_name,
                    e.cover_image_url,
                    e.starts_at,
                    e.ends_at,
                    e.venue_type,
                    f.facility_name,
                    e.event_place,
                    e.event_status,
                    e.visibility
               FROM events e
               JOIN users u ON u.user_id = e.organizer_id
               LEFT JOIN facilities f ON f.facility_id = e.facility_id
              WHERE e.is_deleted = false
                AND u.is_deleted = false
                AND (
                    e.event_title ILIKE $4 ESCAPE '\\'
                    OR COALESCE(e.description, '') ILIKE $4 ESCAPE '\\'
                    OR e.organizer_display_name ILIKE $4 ESCAPE '\\'
                    OR COALESCE(e.event_place, '') ILIKE $4 ESCAPE '\\'
                    OR COALESCE(f.facility_name, '') ILIKE $4 ESCAPE '\\'
                )
                AND (
                    e.visibility = 1
                    OR e.organizer_id = $1
                    OR $2
                    OR (
                        $3::bigint IS NOT NULL
                        AND EXISTS (
                            SELECT 1 FROM event_visibility_targets evt
                             WHERE evt.event_id = e.event_id
                               AND evt.department_id = $3
                        )
                    )
                )
              ORDER BY e.starts_at ASC, e.event_id DESC
              LIMIT $5 OFFSET $6",
        )
        .bind(viewer.user_id.0)
        .bind(is_staff)
        .bind(dept_id)
        .bind(&pattern)
        .bind(limit)
        .bind(offset)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;

        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            out.push(SearchEventItem {
                event_id: r.event_id,
                event_title: r.event_title,
                organizer_id: UserId(r.organizer_id),
                organizer_display_name: r.organizer_display_name,
                cover_image_url: r.cover_image_url,
                starts_at: r.starts_at,
                ends_at: r.ends_at,
                venue_type: r.venue_type,
                facility_name: r.facility_name,
                event_place: r.event_place,
                event_status: r.event_status,
                visibility: PostVisibility::try_from(r.visibility)?,
            });
        }
        Ok(out)
    }

    async fn count_today_visible_events_by_facility(
        &self,
        viewer: &PostViewer,
        facility_ids: &[FacilityId],
        day_start_utc: DateTime<Utc>,
        day_end_utc: DateTime<Utc>,
    ) -> DomainResult<HashMap<FacilityId, i64>> {
        if facility_ids.is_empty() {
            return Ok(HashMap::new());
        }
        let is_staff = viewer.user_type == UserType::Staff;
        let dept_id = viewer.department_id.map(|d| d.0);
        let raw_ids: Vec<i64> = facility_ids.iter().map(|id| id.0).collect();

        let rows: Vec<(i64, i64)> = sqlx::query_as(
            "SELECT e.facility_id, COUNT(*)::BIGINT
               FROM events e
               JOIN users u ON u.user_id = e.organizer_id
              WHERE e.facility_id = ANY($4::bigint[])
                AND e.is_deleted = false
                AND e.event_status = 1
                AND u.is_deleted = false
                AND e.starts_at < $6
                AND e.ends_at > $5
                AND (
                    e.visibility = 1
                    OR e.organizer_id = $1
                    OR $2
                    OR (
                        $3::bigint IS NOT NULL
                        AND EXISTS (
                            SELECT 1 FROM event_visibility_targets evt
                             WHERE evt.event_id = e.event_id
                               AND evt.department_id = $3
                        )
                    )
                )
              GROUP BY e.facility_id",
        )
        .bind(viewer.user_id.0)
        .bind(is_staff)
        .bind(dept_id)
        .bind(&raw_ids)
        .bind(day_start_utc)
        .bind(day_end_utc)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;

        Ok(rows.into_iter().map(|(fid, cnt)| (FacilityId(fid), cnt)).collect())
    }
}
