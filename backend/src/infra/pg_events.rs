//! イベント関連 DM(イベントDM・イベント参加申請DM・イベントお知らせDM・イベント質問DM・いいねDM・共有DM・公開先DM・通知DM)の PostgreSQL 実装。
use std::collections::{HashMap, HashSet};

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::{PgPool, Postgres, Transaction};

use crate::domain::department::DepartmentId;
use crate::domain::error::{DomainError, DomainResult};
use crate::domain::event::{
    CreateEventData, EventAnnouncementId, EventAnnouncementItem, EventDeleteTarget, EventEditTx,
    EventFilter, EventId, EventJoinTx, EventLikeToggleOutcome, EventNotificationRepo,
    EventParticipationStatus, EventQuestionId, EventQuestionMeta, EventRepo,
    EventShareToggleOutcome, EventSort, EventStatus, EventVenueType, EventViewer, EventVisibility,
    LockedEventForEdit, LockedEventForJoin, NOTIFICATION_KIND_EVENT_REMINDER, StoredEventDetail,
    StoredEventListItem, StoredEventQuestion, TomorrowEventTarget, UpdateEventData,
    VisibleEventMeta,
};
use crate::domain::facility::{BuildingId, FacilityId};
use crate::domain::user::{UserId, UserType};
use crate::infra::db_err;

/// 公開範囲の述語(product-specs/イベント.md・アカウントと設定.md)。一覧・詳細・参加のロック・meta の 5 か所はすべてこれを使う。
/// 学内全体(1)・主催者本人・教職員・公開先の学科に閲覧者の学科が含まれる、のどれかなら見える。
/// 引数の番号は固定: `$1` = 閲覧者の利用者ID、`$2` = 教職員か(bool)、`$3` = 閲覧者の学科ID(NULL 可)。
macro_rules! visible_to_viewer_sql {
    () => {
        "(e.visibility = 1
          OR e.organizer_id = $1
          OR $2
          OR ($3::bigint IS NOT NULL
              AND EXISTS (SELECT 1 FROM event_visibility_targets evt
                           WHERE evt.event_id = e.event_id
                             AND evt.department_id = $3)))"
    };
}

pub struct PgEventRepo {
    pub(crate) pool: PgPool,
}

impl PgEventRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    async fn hydrate_events(
        &self,
        rows: Vec<EventBaseRow>,
        viewer_id: UserId,
    ) -> DomainResult<Vec<StoredEventListItem>> {
        if rows.is_empty() {
            return Ok(Vec::new());
        }
        let event_ids: Vec<i64> = rows.iter().map(|r| r.event_id).collect();

        // 1. 公開先学科
        let target_rows: Vec<(i64, i64)> = sqlx::query_as(
            "SELECT event_id, department_id
               FROM event_visibility_targets
              WHERE event_id = ANY($1::bigint[])
              ORDER BY event_id, department_id ASC",
        )
        .bind(&event_ids)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        let mut targets_map: HashMap<i64, Vec<DepartmentId>> = HashMap::new();
        for (eid, did) in target_rows {
            targets_map.entry(eid).or_default().push(DepartmentId(did));
        }

        // 2. 参加人数(状態 = 参加・未削除)
        let part_count_rows: Vec<(i64, i64)> = sqlx::query_as(
            "SELECT event_id, COUNT(*)::BIGINT
               FROM event_participations
              WHERE event_id = ANY($1::bigint[])
                AND participation_status = 1
                AND is_deleted = false
              GROUP BY event_id",
        )
        .bind(&event_ids)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        let part_counts: HashMap<i64, i64> = part_count_rows.into_iter().collect();

        // 3. 自分の参加状態
        let my_part_rows: Vec<(i64, i32)> = sqlx::query_as(
            "SELECT event_id, participation_status
               FROM event_participations
              WHERE user_id = $1
                AND event_id = ANY($2::bigint[])
                AND is_deleted = false",
        )
        .bind(viewer_id.0)
        .bind(&event_ids)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        let mut my_part_map: HashMap<i64, EventParticipationStatus> = HashMap::new();
        for (eid, status) in my_part_rows {
            my_part_map.insert(eid, EventParticipationStatus::try_from(status)?);
        }

        // 4. 自分のいいね・共有状態
        let liked_rows: Vec<(i64,)> = sqlx::query_as(
            "SELECT event_id
               FROM event_likes
              WHERE user_id = $1
                AND event_id = ANY($2::bigint[])
                AND is_deleted = false",
        )
        .bind(viewer_id.0)
        .bind(&event_ids)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        let liked_set: HashSet<i64> = liked_rows.into_iter().map(|(id,)| id).collect();

        let shared_rows: Vec<(i64,)> = sqlx::query_as(
            "SELECT event_id
               FROM event_shares
              WHERE user_id = $1
                AND event_id = ANY($2::bigint[])
                AND is_deleted = false",
        )
        .bind(viewer_id.0)
        .bind(&event_ids)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        let shared_set: HashSet<i64> = shared_rows.into_iter().map(|(id,)| id).collect();

        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            let eid = r.event_id;
            out.push(StoredEventListItem {
                event_id: EventId(eid),
                organizer_id: UserId(r.organizer_id),
                organizer_display_name: r.organizer_display_name,
                title: r.event_title,
                cover_image_path: r.cover_image_url,
                starts_at: r.starts_at,
                ends_at: r.ends_at,
                doors_open_at: r.doors_open_at,
                venue_type: EventVenueType::try_from(r.venue_type)?,
                facility_id: r.facility_id.map(FacilityId),
                facility_name: r.facility_name,
                building_id: r.building_id.map(BuildingId),
                building_name: r.building_name,
                floor_number: r.floor_number,
                place: r.event_place,
                visibility: EventVisibility::try_from(r.visibility)?,
                visibility_department_ids: targets_map.remove(&eid).unwrap_or_default(),
                has_capacity: r.has_capacity,
                capacity: r.capacity,
                entry_deadline: r.entry_deadline,
                description: r.description,
                event_status: EventStatus::try_from(r.event_status)?,
                cancel_reason: r.cancel_reason,
                canceled_at: r.canceled_at,
                like_count: r.like_count,
                share_count: r.share_count,
                liked_by_me: liked_set.contains(&eid),
                shared_by_me: shared_set.contains(&eid),
                participant_count: part_counts.get(&eid).copied().unwrap_or(0),
                my_participation_status: my_part_map.get(&eid).copied(),
                posted_at: r.posted_at,
            });
        }
        Ok(out)
    }
}

#[derive(sqlx::FromRow)]
struct ViewerRow {
    user_id: i64,
    user_type: i32,
    department_id: Option<i64>,
    display_name: String,
}

#[derive(sqlx::FromRow)]
struct EventBaseRow {
    event_id: i64,
    organizer_id: i64,
    organizer_display_name: String,
    event_title: String,
    cover_image_url: Option<String>,
    starts_at: DateTime<Utc>,
    ends_at: DateTime<Utc>,
    doors_open_at: Option<DateTime<Utc>>,
    venue_type: i32,
    facility_id: Option<i64>,
    facility_name: Option<String>,
    building_id: Option<i64>,
    building_name: Option<String>,
    floor_number: Option<i32>,
    event_place: Option<String>,
    visibility: i32,
    has_capacity: bool,
    capacity: Option<i32>,
    entry_deadline: Option<DateTime<Utc>>,
    description: Option<String>,
    event_status: i32,
    cancel_reason: Option<String>,
    canceled_at: Option<DateTime<Utc>>,
    like_count: i32,
    share_count: i32,
    posted_at: DateTime<Utc>,
}

#[derive(sqlx::FromRow)]
struct VisibleMetaRow {
    event_id: i64,
    organizer_id: i64,
    event_title: String,
    starts_at: DateTime<Utc>,
    event_status: i32,
    has_capacity: bool,
    capacity: Option<i32>,
}

#[derive(sqlx::FromRow)]
struct LockedJoinRow {
    event_id: i64,
    organizer_id: i64,
    event_title: String,
    starts_at: DateTime<Utc>,
    entry_deadline: Option<DateTime<Utc>>,
    event_status: i32,
    has_capacity: bool,
    capacity: Option<i32>,
}

#[derive(sqlx::FromRow)]
struct LockedEditRow {
    event_id: i64,
    organizer_id: i64,
    event_title: String,
    cover_image_url: Option<String>,
    starts_at: DateTime<Utc>,
    ends_at: DateTime<Utc>,
    doors_open_at: Option<DateTime<Utc>>,
    venue_type: i32,
    facility_id: Option<i64>,
    event_place: Option<String>,
    visibility: i32,
    has_capacity: bool,
    capacity: Option<i32>,
    event_status: i32,
}

#[derive(sqlx::FromRow)]
struct AnnouncementRow {
    announcement_id: i64,
    event_id: i64,
    author_id: i64,
    author_display_name: String,
    announcement_body: String,
    posted_at: DateTime<Utc>,
}

#[derive(sqlx::FromRow)]
struct QuestionRow {
    question_id: i64,
    event_id: i64,
    reply_to_id: Option<i64>,
    author_id: i64,
    author_display_name: String,
    question_body: String,
    posted_at: DateTime<Utc>,
}

#[derive(sqlx::FromRow)]
struct QuestionMetaRow {
    question_id: i64,
    event_id: i64,
    reply_to_id: Option<i64>,
    author_id: i64,
}

#[derive(sqlx::FromRow)]
struct DeleteTargetRow {
    event_id: i64,
    organizer_id: i64,
    event_title: String,
    starts_at: DateTime<Utc>,
    event_status: i32,
    visibility: i32,
}

#[derive(sqlx::FromRow)]
struct TomorrowRow {
    event_id: i64,
    event_title: String,
    starts_at: DateTime<Utc>,
}

// === sd08 参加登録トランザクション(ADR-0086 の形 2) =====================================

pub struct PgEventJoinTx {
    tx: Transaction<'static, Postgres>,
}

#[async_trait]
impl EventJoinTx for PgEventJoinTx {
    async fn lock_visible_event(
        &mut self,
        event_id: EventId,
        viewer: &EventViewer,
    ) -> DomainResult<Option<LockedEventForJoin>> {
        let is_staff = viewer.user_type == UserType::Staff;
        let dept_id = viewer.department_id.map(|d| d.0);
        // sd08-29: SELECT FOR UPDATE で対象イベント行を排他ロックし、定員超過を防ぐ
        let row = sqlx::query_as::<_, LockedJoinRow>(concat!(
            "SELECT e.event_id,
                    e.organizer_id,
                    e.event_title,
                    e.starts_at,
                    e.entry_deadline,
                    e.event_status,
                    e.has_capacity,
                    e.capacity
               FROM events e
              WHERE e.event_id = $4
                AND e.is_deleted = false
                AND ",
            visible_to_viewer_sql!(),
            "
              FOR UPDATE"
        ))
        .bind(viewer.user_id.0)
        .bind(is_staff)
        .bind(dept_id)
        .bind(event_id.0)
        .fetch_optional(&mut *self.tx)
        .await
        .map_err(db_err)?;

        match row {
            None => Ok(None),
            Some(r) => Ok(Some(LockedEventForJoin {
                event_id: EventId(r.event_id),
                organizer_id: UserId(r.organizer_id),
                title: r.event_title,
                starts_at: r.starts_at,
                entry_deadline: r.entry_deadline,
                event_status: EventStatus::try_from(r.event_status)?,
                has_capacity: r.has_capacity,
                capacity: r.capacity,
            })),
        }
    }

    async fn find_my_participation(
        &mut self,
        event_id: EventId,
        user_id: UserId,
    ) -> DomainResult<Option<EventParticipationStatus>> {
        let row: Option<(i32,)> = sqlx::query_as(
            "SELECT participation_status
               FROM event_participations
              WHERE user_id = $1 AND event_id = $2 AND is_deleted = false",
        )
        .bind(user_id.0)
        .bind(event_id.0)
        .fetch_optional(&mut *self.tx)
        .await
        .map_err(db_err)?;
        match row {
            None => Ok(None),
            Some((s,)) => Ok(Some(EventParticipationStatus::try_from(s)?)),
        }
    }

    async fn count_participants(&mut self, event_id: EventId) -> DomainResult<i64> {
        let (count,): (i64,) = sqlx::query_as(
            "SELECT COUNT(*)::BIGINT
               FROM event_participations
              WHERE event_id = $1
                AND participation_status = 1
                AND is_deleted = false",
        )
        .bind(event_id.0)
        .fetch_one(&mut *self.tx)
        .await
        .map_err(db_err)?;
        Ok(count)
    }

    async fn upsert_participation(
        &mut self,
        event_id: EventId,
        user_id: UserId,
        applied_at: DateTime<Utc>,
    ) -> DomainResult<bool> {
        // sd08-36・product-specs/イベント.md:
        // 行がなければ INSERT、取消の行なら参加申請日時を更新し削除フラグを外して参加に戻す。すでに参加中なら 0 行
        let affected = sqlx::query(
            "INSERT INTO event_participations
                 (user_id, event_id, participation_status, applied_at, is_deleted, deleted_at)
             VALUES ($1, $2, 1, $3, false, NULL)
             ON CONFLICT (user_id, event_id)
             DO UPDATE SET
                 participation_status = 1,
                 applied_at = EXCLUDED.applied_at,
                 is_deleted = false,
                 deleted_at = NULL
             WHERE event_participations.participation_status = 2
                OR event_participations.is_deleted = true",
        )
        .bind(user_id.0)
        .bind(event_id.0)
        .bind(applied_at)
        .execute(&mut *self.tx)
        .await
        .map_err(db_err)?
        .rows_affected();
        Ok(affected > 0)
    }

    async fn commit(self: Box<Self>) -> DomainResult<()> {
        self.tx.commit().await.map_err(db_err)
    }
}

// === sd09 編集トランザクション(ADR-0086 の形 2) =========================================

pub struct PgEventEditTx {
    tx: Transaction<'static, Postgres>,
}

#[async_trait]
impl EventEditTx for PgEventEditTx {
    async fn lock_event_for_edit(
        &mut self,
        event_id: EventId,
    ) -> DomainResult<Option<LockedEventForEdit>> {
        let row = sqlx::query_as::<_, LockedEditRow>(
            "SELECT event_id,
                    organizer_id,
                    event_title,
                    cover_image_url,
                    starts_at,
                    ends_at,
                    doors_open_at,
                    venue_type,
                    facility_id,
                    event_place,
                    visibility,
                    has_capacity,
                    capacity,
                    event_status
               FROM events
              WHERE event_id = $1 AND is_deleted = false
              FOR UPDATE",
        )
        .bind(event_id.0)
        .fetch_optional(&mut *self.tx)
        .await
        .map_err(db_err)?;

        let Some(r) = row else {
            return Ok(None);
        };
        let dept_rows: Vec<(i64,)> = sqlx::query_as(
            "SELECT department_id
               FROM event_visibility_targets
              WHERE event_id = $1
              ORDER BY department_id ASC",
        )
        .bind(r.event_id)
        .fetch_all(&mut *self.tx)
        .await
        .map_err(db_err)?;

        Ok(Some(LockedEventForEdit {
            event_id: EventId(r.event_id),
            organizer_id: UserId(r.organizer_id),
            title: r.event_title,
            cover_image_path: r.cover_image_url,
            starts_at: r.starts_at,
            ends_at: r.ends_at,
            doors_open_at: r.doors_open_at,
            venue_type: EventVenueType::try_from(r.venue_type)?,
            facility_id: r.facility_id.map(FacilityId),
            place: r.event_place,
            visibility: EventVisibility::try_from(r.visibility)?,
            visibility_department_ids: dept_rows.into_iter().map(|(d,)| DepartmentId(d)).collect(),
            has_capacity: r.has_capacity,
            capacity: r.capacity,
            event_status: EventStatus::try_from(r.event_status)?,
        }))
    }

    async fn count_participants(&mut self, event_id: EventId) -> DomainResult<i64> {
        let (count,): (i64,) = sqlx::query_as(
            "SELECT COUNT(*)::BIGINT
               FROM event_participations
              WHERE event_id = $1
                AND participation_status = 1
                AND is_deleted = false",
        )
        .bind(event_id.0)
        .fetch_one(&mut *self.tx)
        .await
        .map_err(db_err)?;
        Ok(count)
    }

    async fn update_event(
        &mut self,
        event_id: EventId,
        organizer_id: UserId,
        input: &UpdateEventData,
    ) -> DomainResult<bool> {
        let affected = sqlx::query(
            "UPDATE events
                SET event_title = $2,
                    organizer_display_name = $3,
                    cover_image_url = $4,
                    starts_at = $5,
                    ends_at = $6,
                    doors_open_at = $7,
                    venue_type = $8,
                    facility_id = $9,
                    event_place = $10,
                    visibility = $11,
                    capacity = $12,
                    entry_deadline = $13,
                    description = $14
              WHERE event_id = $1
                AND organizer_id = $15
                AND is_deleted = false
                AND event_status = 1",
        )
        .bind(event_id.0)
        .bind(&input.title)
        .bind(&input.organizer_display_name)
        .bind(input.cover_image_path.as_deref())
        .bind(input.starts_at)
        .bind(input.ends_at)
        .bind(input.doors_open_at)
        .bind(input.venue_type.code())
        .bind(input.facility_id.map(|f| f.0))
        .bind(input.place.as_deref())
        .bind(input.visibility.code())
        .bind(input.capacity)
        .bind(input.entry_deadline)
        .bind(input.description.as_deref())
        .bind(organizer_id.0)
        .execute(&mut *self.tx)
        .await
        .map_err(db_err)?
        .rows_affected();
        if affected == 0 {
            return Ok(false);
        }

        sqlx::query("DELETE FROM event_visibility_targets WHERE event_id = $1")
            .bind(event_id.0)
            .execute(&mut *self.tx)
            .await
            .map_err(db_err)?;
        for dept_id in &input.department_ids {
            sqlx::query(
                "INSERT INTO event_visibility_targets (event_id, department_id) VALUES ($1, $2)",
            )
            .bind(event_id.0)
            .bind(dept_id.0)
            .execute(&mut *self.tx)
            .await
            .map_err(db_err)?;
        }
        Ok(true)
    }

    async fn commit(self: Box<Self>) -> DomainResult<()> {
        self.tx.commit().await.map_err(db_err)
    }
}

// === EventRepo 実装 =====================================================================

#[async_trait]
impl EventRepo for PgEventRepo {
    async fn find_viewer(&self, user_id: UserId) -> DomainResult<Option<EventViewer>> {
        let row = sqlx::query_as::<_, ViewerRow>(
            "SELECT u.user_id,
                    u.user_type,
                    p.department_id,
                    COALESCE(p.display_name, '') AS display_name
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
            Some(r) => Ok(Some(EventViewer {
                user_id: UserId(r.user_id),
                user_type: UserType::try_from(r.user_type)?,
                department_id: r.department_id.map(DepartmentId),
                display_name: r.display_name,
            })),
        }
    }

    async fn is_active_user(&self, user_id: UserId) -> DomainResult<bool> {
        let (exists,): (bool,) = sqlx::query_as(
            "SELECT EXISTS (
                 SELECT 1
                   FROM users u
                   JOIN google_accounts g ON g.google_account_id = u.google_account_id
                  WHERE u.user_id = $1
                    AND u.is_deleted = false
                    AND g.user_status = 1
             )",
        )
        .bind(user_id.0)
        .fetch_one(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(exists)
    }

    async fn list_events(
        &self,
        viewer: &EventViewer,
        filter: &EventFilter,
        sort: EventSort,
        participating_only: bool,
        now: DateTime<Utc>,
        limit: i64,
        offset: i64,
    ) -> DomainResult<Vec<StoredEventListItem>> {
        let is_staff = viewer.user_type == UserType::Staff;
        let dept_id = viewer.department_id.map(|d| d.0);
        let sql: &'static str = match sort {
            EventSort::Soonest => {
                concat!(
"SELECT e.event_id,
                        e.organizer_id,
                        e.organizer_display_name,
                        e.event_title,
                        e.cover_image_url,
                        e.starts_at,
                        e.ends_at,
                        e.doors_open_at,
                        e.venue_type,
                        e.facility_id,
                        f.facility_name,
                        f.building_id,
                        b.building_name,
                        f.floor_number,
                        e.event_place,
                        e.visibility,
                        e.has_capacity,
                        e.capacity,
                        e.entry_deadline,
                        e.description,
                        e.event_status,
                        e.cancel_reason,
                        e.canceled_at,
                        e.like_count,
                        e.share_count,
                        e.posted_at
                   FROM events e
                   LEFT JOIN facilities f ON f.facility_id = e.facility_id
                   LEFT JOIN buildings b ON b.building_id = f.building_id
                   LEFT JOIN profiles pr ON pr.user_id = e.organizer_id
                   LEFT JOIN departments d ON d.department_id = pr.department_id
                  WHERE e.is_deleted = false
                    AND (
                        e.event_status = 1
                        OR (
                            e.event_status = 2
                            AND (e.starts_at AT TIME ZONE 'Asia/Tokyo')::date >= ($4 AT TIME ZONE 'Asia/Tokyo')::date
                        )
                    )
                    AND "
                    ,visible_to_viewer_sql!(),
                    "
                    AND (
                        NOT $5
                        OR EXISTS (
                            SELECT 1 FROM event_participations ep
                             WHERE ep.event_id = e.event_id
                               AND ep.user_id = $1
                               AND ep.participation_status = 1
                               AND ep.is_deleted = false
                        )
                    )
                    AND ($6::text IS NULL OR d.college = $6)
                    AND ($7::bigint IS NULL OR pr.department_id = $7)
                    AND ($8::int IS NULL OR pr.grade = $8)
                  ORDER BY CASE WHEN e.ends_at >= $4 THEN 0 ELSE 1 END ASC, e.starts_at ASC, e.event_id ASC
                  LIMIT $9 OFFSET $10")
            }
            EventSort::Popular => {
                concat!(
"SELECT e.event_id,
                        e.organizer_id,
                        e.organizer_display_name,
                        e.event_title,
                        e.cover_image_url,
                        e.starts_at,
                        e.ends_at,
                        e.doors_open_at,
                        e.venue_type,
                        e.facility_id,
                        f.facility_name,
                        f.building_id,
                        b.building_name,
                        f.floor_number,
                        e.event_place,
                        e.visibility,
                        e.has_capacity,
                        e.capacity,
                        e.entry_deadline,
                        e.description,
                        e.event_status,
                        e.cancel_reason,
                        e.canceled_at,
                        e.like_count,
                        e.share_count,
                        e.posted_at
                   FROM events e
                   LEFT JOIN facilities f ON f.facility_id = e.facility_id
                   LEFT JOIN buildings b ON b.building_id = f.building_id
                   LEFT JOIN profiles pr ON pr.user_id = e.organizer_id
                   LEFT JOIN departments d ON d.department_id = pr.department_id
                  WHERE e.is_deleted = false
                    AND (
                        e.event_status = 1
                        OR (
                            e.event_status = 2
                            AND (e.starts_at AT TIME ZONE 'Asia/Tokyo')::date >= ($4 AT TIME ZONE 'Asia/Tokyo')::date
                        )
                    )
                    AND "
                    ,visible_to_viewer_sql!(),
                    "
                    AND (
                        NOT $5
                        OR EXISTS (
                            SELECT 1 FROM event_participations ep
                             WHERE ep.event_id = e.event_id
                               AND ep.user_id = $1
                               AND ep.participation_status = 1
                               AND ep.is_deleted = false
                        )
                    )
                    AND ($6::text IS NULL OR d.college = $6)
                    AND ($7::bigint IS NULL OR pr.department_id = $7)
                    AND ($8::int IS NULL OR pr.grade = $8)
                  ORDER BY (
                      COALESCE((SELECT COUNT(*) FROM event_participations ep
                                 WHERE ep.event_id = e.event_id
                                   AND ep.participation_status = 1
                                   AND ep.is_deleted = false), 0)
                      + e.like_count
                  ) DESC, e.starts_at ASC, e.event_id ASC
                  LIMIT $9 OFFSET $10")
            }
        };
        let rows = sqlx::query_as::<_, EventBaseRow>(sql)
            .bind(viewer.user_id.0)
            .bind(is_staff)
            .bind(dept_id)
            .bind(now)
            .bind(participating_only)
            .bind(filter.college.as_deref())
            .bind(filter.department_id.map(|d| d.0))
            .bind(filter.grade)
            .bind(limit)
            .bind(offset)
            .fetch_all(&self.pool)
            .await
            .map_err(db_err)?;

        self.hydrate_events(rows, viewer.user_id).await
    }

    async fn count_events(
        &self,
        viewer: &EventViewer,
        filter: &EventFilter,
        participating_only: bool,
        now: DateTime<Utc>,
    ) -> DomainResult<i64> {
        let is_staff = viewer.user_type == UserType::Staff;
        let dept_id = viewer.department_id.map(|d| d.0);
        let (count,): (i64,) = sqlx::query_as(concat!(
            "SELECT COUNT(*)::BIGINT
               FROM events e
               LEFT JOIN profiles pr ON pr.user_id = e.organizer_id
               LEFT JOIN departments d ON d.department_id = pr.department_id
              WHERE e.is_deleted = false
                AND (
                    e.event_status = 1
                    OR (
                        e.event_status = 2
                        AND (e.starts_at AT TIME ZONE 'Asia/Tokyo')::date >= ($4 AT TIME ZONE 'Asia/Tokyo')::date
                    )
                )
                AND ",
            visible_to_viewer_sql!(),
            "
                AND (
                    NOT $5
                    OR EXISTS (
                        SELECT 1 FROM event_participations ep
                         WHERE ep.event_id = e.event_id
                           AND ep.user_id = $1
                           AND ep.participation_status = 1
                           AND ep.is_deleted = false
                    )
                )
                AND ($6::text IS NULL OR d.college = $6)
                AND ($7::bigint IS NULL OR pr.department_id = $7)
                AND ($8::int IS NULL OR pr.grade = $8)"
        ))
        .bind(viewer.user_id.0)
        .bind(is_staff)
        .bind(dept_id)
        .bind(now)
        .bind(participating_only)
        .bind(filter.college.as_deref())
        .bind(filter.department_id.map(|d| d.0))
        .bind(filter.grade)
        .fetch_one(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(count)
    }

    async fn list_user_events(
        &self,
        target_user_id: UserId,
        viewer: &EventViewer,
        now: DateTime<Utc>,
        limit: i64,
        offset: i64,
    ) -> DomainResult<Vec<StoredEventListItem>> {
        let is_staff = viewer.user_type == UserType::Staff;
        let dept_id = viewer.department_id.map(|d| d.0);
        // sd19-12〜17・sd22-22〜24: 対象ユーザーが主催または参加中(状態=参加・未削除)のイベントのうち、
        // 閲覧者の公開範囲内で、中止したものは開催日(JST)が終わるまでのイベントを返す。
        // 並び順は sd07 の「開催が近い順」と同じく、これから・開催中を先頭に開始日時昇順、終了済みは開始日時降順(新しい過去から)。
        let rows = sqlx::query_as::<_, EventBaseRow>(concat!(
            "SELECT e.event_id,
                    e.organizer_id,
                    e.organizer_display_name,
                    e.event_title,
                    e.cover_image_url,
                    e.starts_at,
                    e.ends_at,
                    e.doors_open_at,
                    e.venue_type,
                    e.facility_id,
                    f.facility_name,
                    f.building_id,
                    b.building_name,
                    f.floor_number,
                    e.event_place,
                    e.visibility,
                    e.has_capacity,
                    e.capacity,
                    e.entry_deadline,
                    e.description,
                    e.event_status,
                    e.cancel_reason,
                    e.canceled_at,
                    e.like_count,
                    e.share_count,
                    e.posted_at
               FROM events e
               LEFT JOIN facilities f ON f.facility_id = e.facility_id
               LEFT JOIN buildings b ON b.building_id = f.building_id
              WHERE e.is_deleted = false
                AND (
                    e.event_status = 1
                    OR (
                        e.event_status = 2
                        AND (e.starts_at AT TIME ZONE 'Asia/Tokyo')::date >= ($4 AT TIME ZONE 'Asia/Tokyo')::date
                    )
                )
                AND (
                    e.organizer_id = $5
                    OR EXISTS (
                        SELECT 1 FROM event_participations ep
                         WHERE ep.event_id = e.event_id
                           AND ep.user_id = $5
                           AND ep.participation_status = 1
                           AND ep.is_deleted = false
                    )
                )
                AND ",
            visible_to_viewer_sql!(),
            "
              ORDER BY CASE WHEN e.ends_at >= $4 THEN 0 ELSE 1 END ASC,
                       CASE WHEN e.ends_at >= $4 THEN e.starts_at END ASC,
                       CASE WHEN e.ends_at < $4 THEN e.starts_at END DESC,
                       e.event_id ASC
              LIMIT $6 OFFSET $7"
        ))
        .bind(viewer.user_id.0)
        .bind(is_staff)
        .bind(dept_id)
        .bind(now)
        .bind(target_user_id.0)
        .bind(limit)
        .bind(offset)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;

        self.hydrate_events(rows, viewer.user_id).await
    }

    async fn find_visible_event_detail(
        &self,
        event_id: EventId,
        viewer: &EventViewer,
    ) -> DomainResult<Option<StoredEventDetail>> {
        let is_staff = viewer.user_type == UserType::Staff;
        let dept_id = viewer.department_id.map(|d| d.0);
        let row = sqlx::query_as::<_, EventBaseRow>(concat!(
            "SELECT e.event_id,
                    e.organizer_id,
                    e.organizer_display_name,
                    e.event_title,
                    e.cover_image_url,
                    e.starts_at,
                    e.ends_at,
                    e.doors_open_at,
                    e.venue_type,
                    e.facility_id,
                    f.facility_name,
                    f.building_id,
                    b.building_name,
                    f.floor_number,
                    e.event_place,
                    e.visibility,
                    e.has_capacity,
                    e.capacity,
                    e.entry_deadline,
                    e.description,
                    e.event_status,
                    e.cancel_reason,
                    e.canceled_at,
                    e.like_count,
                    e.share_count,
                    e.posted_at
               FROM events e
               LEFT JOIN facilities f ON f.facility_id = e.facility_id
               LEFT JOIN buildings b ON b.building_id = f.building_id
              WHERE e.event_id = $4
                AND e.is_deleted = false
                AND ",
            visible_to_viewer_sql!(),
            ""
        ))
        .bind(viewer.user_id.0)
        .bind(is_staff)
        .bind(dept_id)
        .bind(event_id.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;

        let Some(base) = row else {
            return Ok(None);
        };
        let mut hydrated = self.hydrate_events(vec![base], viewer.user_id).await?;
        let Some(event) = hydrated.pop() else {
            return Ok(None);
        };

        // sd08-9〜11: お知らせ一覧(新しい順)
        let ann_rows = sqlx::query_as::<_, AnnouncementRow>(
            "SELECT a.announcement_id,
                    a.event_id,
                    a.author_id,
                    COALESCE(p.display_name, '') AS author_display_name,
                    a.announcement_body,
                    a.posted_at
               FROM event_announcements a
               LEFT JOIN profiles p ON p.user_id = a.author_id
              WHERE a.event_id = $1
                AND a.is_deleted = false
              ORDER BY a.posted_at DESC, a.announcement_id DESC",
        )
        .bind(event_id.0)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        let announcements = ann_rows
            .into_iter()
            .map(|r| EventAnnouncementItem {
                announcement_id: EventAnnouncementId(r.announcement_id),
                event_id: EventId(r.event_id),
                author_id: UserId(r.author_id),
                author_display_name: r.author_display_name,
                body: r.announcement_body,
                posted_at: r.posted_at,
            })
            .collect();

        // sd08-12〜14: 質問・回答一覧
        let q_rows = sqlx::query_as::<_, QuestionRow>(
            "SELECT q.question_id,
                    q.event_id,
                    q.reply_to_id,
                    q.author_id,
                    COALESCE(p.display_name, '') AS author_display_name,
                    q.question_body,
                    q.posted_at
               FROM event_questions q
               LEFT JOIN profiles p ON p.user_id = q.author_id
              WHERE q.event_id = $1
                AND q.is_deleted = false
              ORDER BY q.posted_at ASC, q.question_id ASC",
        )
        .bind(event_id.0)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        let questions = q_rows
            .into_iter()
            .map(|r| StoredEventQuestion {
                question_id: EventQuestionId(r.question_id),
                event_id: EventId(r.event_id),
                reply_to_id: r.reply_to_id.map(EventQuestionId),
                author_id: UserId(r.author_id),
                author_display_name: r.author_display_name,
                body: r.question_body,
                posted_at: r.posted_at,
            })
            .collect();

        Ok(Some(StoredEventDetail { event, announcements, questions }))
    }

    async fn find_visible_event_meta(
        &self,
        event_id: EventId,
        viewer: &EventViewer,
    ) -> DomainResult<Option<VisibleEventMeta>> {
        let is_staff = viewer.user_type == UserType::Staff;
        let dept_id = viewer.department_id.map(|d| d.0);
        let row = sqlx::query_as::<_, VisibleMetaRow>(concat!(
            "SELECT e.event_id,
                    e.organizer_id,
                    e.event_title,
                    e.starts_at,
                    e.event_status,
                    e.has_capacity,
                    e.capacity
               FROM events e
              WHERE e.event_id = $4
                AND e.is_deleted = false
                AND ",
            visible_to_viewer_sql!(),
            ""
        ))
        .bind(viewer.user_id.0)
        .bind(is_staff)
        .bind(dept_id)
        .bind(event_id.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;

        match row {
            None => Ok(None),
            Some(r) => Ok(Some(VisibleEventMeta {
                event_id: EventId(r.event_id),
                organizer_id: UserId(r.organizer_id),
                title: r.event_title,
                starts_at: r.starts_at,
                event_status: EventStatus::try_from(r.event_status)?,
                has_capacity: r.has_capacity,
                capacity: r.capacity,
            })),
        }
    }

    async fn create_event(
        &self,
        organizer_id: UserId,
        input: &CreateEventData,
        now: DateTime<Utc>,
    ) -> DomainResult<EventId> {
        // sd09-36〜38: events と event_visibility_targets を 1 Tx で保存(ADR-0086 の形 1)
        let mut tx = self.pool.begin().await.map_err(db_err)?;

        let (event_id,): (i64,) = sqlx::query_as(
            "INSERT INTO events
                 (organizer_id, facility_id, event_title, organizer_display_name, cover_image_url,
                  starts_at, ends_at, doors_open_at, visibility, has_capacity, capacity,
                  entry_deadline, description, event_status, posted_at, venue_type, event_place)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, 1, $14, $15, $16)
             RETURNING event_id",
        )
        .bind(organizer_id.0)
        .bind(input.facility_id.map(|f| f.0))
        .bind(&input.title)
        .bind(&input.organizer_display_name)
        .bind(input.cover_image_path.as_deref())
        .bind(input.starts_at)
        .bind(input.ends_at)
        .bind(input.doors_open_at)
        .bind(input.visibility.code())
        .bind(input.has_capacity)
        .bind(input.capacity)
        .bind(input.entry_deadline)
        .bind(input.description.as_deref())
        .bind(now)
        .bind(input.venue_type.code())
        .bind(input.place.as_deref())
        .fetch_one(&mut *tx)
        .await
        .map_err(db_err)?;

        for dept_id in &input.department_ids {
            sqlx::query(
                "INSERT INTO event_visibility_targets (event_id, department_id) VALUES ($1, $2)",
            )
            .bind(event_id)
            .bind(dept_id.0)
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
        }

        tx.commit().await.map_err(db_err)?;
        Ok(EventId(event_id))
    }

    async fn begin_join(&self) -> DomainResult<Box<dyn EventJoinTx>> {
        let tx = self.pool.begin().await.map_err(db_err)?;
        Ok(Box::new(PgEventJoinTx { tx }))
    }

    async fn begin_edit(&self) -> DomainResult<Box<dyn EventEditTx>> {
        let tx = self.pool.begin().await.map_err(db_err)?;
        Ok(Box::new(PgEventEditTx { tx }))
    }

    async fn cancel_participation(
        &self,
        event_id: EventId,
        user_id: UserId,
    ) -> DomainResult<(bool, i64)> {
        // sd08-58: 中止していないイベントの、状態が参加の自分の行だけを取消に更新する
        let affected = sqlx::query(
            "UPDATE event_participations ep
                SET participation_status = 2
               FROM events e
              WHERE ep.event_id = e.event_id
                AND ep.event_id = $1
                AND ep.user_id = $2
                AND ep.participation_status = 1
                AND ep.is_deleted = false
                AND e.is_deleted = false
                AND e.event_status = 1",
        )
        .bind(event_id.0)
        .bind(user_id.0)
        .execute(&self.pool)
        .await
        .map_err(db_err)?
        .rows_affected();

        let (count,): (i64,) = sqlx::query_as(
            "SELECT COUNT(*)::BIGINT
               FROM event_participations
              WHERE event_id = $1
                AND participation_status = 1
                AND is_deleted = false",
        )
        .bind(event_id.0)
        .fetch_one(&self.pool)
        .await
        .map_err(db_err)?;

        Ok((affected > 0, count))
    }

    async fn toggle_like(
        &self,
        user_id: UserId,
        event_id: EventId,
        now: DateTime<Utc>,
    ) -> DomainResult<EventLikeToggleOutcome> {
        let mut tx = self.pool.begin().await.map_err(db_err)?;

        // sd07-48〜49: 取り消しは物理削除(ADR-0009)
        let deleted = sqlx::query(
            "DELETE FROM event_likes
              WHERE user_id = $1 AND event_id = $2 AND is_deleted = false",
        )
        .bind(user_id.0)
        .bind(event_id.0)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?
        .rows_affected();

        let (liked, like_count) = if deleted > 0 {
            let (cnt,): (i32,) = sqlx::query_as(
                "UPDATE events
                    SET like_count = GREATEST(like_count - 1, 0)
                  WHERE event_id = $1
                  RETURNING like_count",
            )
            .bind(event_id.0)
            .fetch_one(&mut *tx)
            .await
            .map_err(db_err)?;
            (false, cnt)
        } else {
            // 同時 2 回のいいねで件数が 2 増えないよう、1 行入れたときだけ加算する
            let inserted = sqlx::query(
                "INSERT INTO event_likes (user_id, event_id, liked_at)
                 VALUES ($1, $2, $3)
                 ON CONFLICT (user_id, event_id)
                 DO UPDATE SET liked_at = EXCLUDED.liked_at, is_deleted = false, deleted_at = NULL
                 WHERE event_likes.is_deleted",
            )
            .bind(user_id.0)
            .bind(event_id.0)
            .bind(now)
            .execute(&mut *tx)
            .await
            .map_err(db_err)?
            .rows_affected();

            let (cnt,): (i32,) = if inserted == 1 {
                sqlx::query_as(
                    "UPDATE events
                        SET like_count = like_count + 1
                      WHERE event_id = $1
                      RETURNING like_count",
                )
                .bind(event_id.0)
                .fetch_one(&mut *tx)
                .await
                .map_err(db_err)?
            } else {
                sqlx::query_as("SELECT like_count FROM events WHERE event_id = $1")
                    .bind(event_id.0)
                    .fetch_one(&mut *tx)
                    .await
                    .map_err(db_err)?
            };
            (true, cnt)
        };

        tx.commit().await.map_err(db_err)?;
        Ok(EventLikeToggleOutcome { event_id, liked, like_count })
    }

    async fn toggle_share(
        &self,
        user_id: UserId,
        event_id: EventId,
        now: DateTime<Utc>,
    ) -> DomainResult<EventShareToggleOutcome> {
        let mut tx = self.pool.begin().await.map_err(db_err)?;

        // sd07-65〜66: 取り消しは物理削除(ADR-0009)
        let deleted = sqlx::query(
            "DELETE FROM event_shares
              WHERE user_id = $1 AND event_id = $2 AND is_deleted = false",
        )
        .bind(user_id.0)
        .bind(event_id.0)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?
        .rows_affected();

        let (shared, share_count) = if deleted > 0 {
            let (cnt,): (i32,) = sqlx::query_as(
                "UPDATE events
                    SET share_count = GREATEST(share_count - 1, 0)
                  WHERE event_id = $1
                  RETURNING share_count",
            )
            .bind(event_id.0)
            .fetch_one(&mut *tx)
            .await
            .map_err(db_err)?;
            (false, cnt)
        } else {
            let inserted = sqlx::query(
                "INSERT INTO event_shares (user_id, event_id, shared_at)
                 VALUES ($1, $2, $3)
                 ON CONFLICT (user_id, event_id)
                 DO UPDATE SET shared_at = EXCLUDED.shared_at, is_deleted = false, deleted_at = NULL
                 WHERE event_shares.is_deleted",
            )
            .bind(user_id.0)
            .bind(event_id.0)
            .bind(now)
            .execute(&mut *tx)
            .await
            .map_err(db_err)?
            .rows_affected();

            let (cnt,): (i32,) = if inserted == 1 {
                sqlx::query_as(
                    "UPDATE events
                        SET share_count = share_count + 1
                      WHERE event_id = $1
                      RETURNING share_count",
                )
                .bind(event_id.0)
                .fetch_one(&mut *tx)
                .await
                .map_err(db_err)?
            } else {
                sqlx::query_as("SELECT share_count FROM events WHERE event_id = $1")
                    .bind(event_id.0)
                    .fetch_one(&mut *tx)
                    .await
                    .map_err(db_err)?
            };
            (true, cnt)
        };

        tx.commit().await.map_err(db_err)?;
        Ok(EventShareToggleOutcome { event_id, shared, share_count })
    }

    async fn create_announcement(
        &self,
        event_id: EventId,
        author_id: UserId,
        body: &str,
        now: DateTime<Utc>,
    ) -> DomainResult<EventAnnouncementItem> {
        let row = sqlx::query_as::<_, AnnouncementRow>(
            "WITH inserted AS (
                 INSERT INTO event_announcements (event_id, author_id, announcement_body, posted_at)
                 VALUES ($1, $2, $3, $4)
                 RETURNING announcement_id, event_id, author_id, announcement_body, posted_at
             )
             SELECT i.announcement_id,
                    i.event_id,
                    i.author_id,
                    COALESCE(p.display_name, '') AS author_display_name,
                    i.announcement_body,
                    i.posted_at
               FROM inserted i
               LEFT JOIN profiles p ON p.user_id = i.author_id",
        )
        .bind(event_id.0)
        .bind(author_id.0)
        .bind(body)
        .bind(now)
        .fetch_one(&self.pool)
        .await
        .map_err(db_err)?;

        Ok(EventAnnouncementItem {
            announcement_id: EventAnnouncementId(row.announcement_id),
            event_id: EventId(row.event_id),
            author_id: UserId(row.author_id),
            author_display_name: row.author_display_name,
            body: row.announcement_body,
            posted_at: row.posted_at,
        })
    }

    async fn list_active_participant_ids(&self, event_id: EventId) -> DomainResult<Vec<UserId>> {
        let rows: Vec<(i64,)> = sqlx::query_as(
            "SELECT user_id
               FROM event_participations
              WHERE event_id = $1
                AND participation_status = 1
                AND is_deleted = false
              ORDER BY applied_at ASC, user_id ASC",
        )
        .bind(event_id.0)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(rows.into_iter().map(|(id,)| UserId(id)).collect())
    }

    async fn create_question(
        &self,
        event_id: EventId,
        author_id: UserId,
        reply_to_id: Option<EventQuestionId>,
        body: &str,
        now: DateTime<Utc>,
    ) -> DomainResult<StoredEventQuestion> {
        let row = sqlx::query_as::<_, QuestionRow>(
            "WITH inserted AS (
                 INSERT INTO event_questions (event_id, author_id, reply_to_id, question_body, posted_at)
                 SELECT $1, $2, $3, $4, $5
                  WHERE EXISTS (
                      SELECT 1 FROM events e
                       WHERE e.event_id = $1
                         AND e.is_deleted = false
                         AND e.event_status = 1
                  )
                 RETURNING question_id, event_id, reply_to_id, author_id, question_body, posted_at
             )
             SELECT i.question_id,
                    i.event_id,
                    i.reply_to_id,
                    i.author_id,
                    COALESCE(p.display_name, '') AS author_display_name,
                    i.question_body,
                    i.posted_at
               FROM inserted i
               LEFT JOIN profiles p ON p.user_id = i.author_id",
        )
        .bind(event_id.0)
        .bind(author_id.0)
        .bind(reply_to_id.map(|id| id.0))
        .bind(body)
        .bind(now)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;
        // 中止済み・削除済みのイベントには書かない(app の確認と別に、書き込みの条件でも守る)
        let Some(row) = row else {
            return Err(DomainError::Conflict(
                if reply_to_id.is_some() {
                    "中止したイベントには返信できません"
                } else {
                    "中止したイベントには質問できません"
                }
                .into(),
            ));
        };

        Ok(StoredEventQuestion {
            question_id: EventQuestionId(row.question_id),
            event_id: EventId(row.event_id),
            reply_to_id: row.reply_to_id.map(EventQuestionId),
            author_id: UserId(row.author_id),
            author_display_name: row.author_display_name,
            body: row.question_body,
            posted_at: row.posted_at,
        })
    }

    async fn find_question(
        &self,
        event_id: EventId,
        question_id: EventQuestionId,
    ) -> DomainResult<Option<EventQuestionMeta>> {
        let row = sqlx::query_as::<_, QuestionMetaRow>(
            "SELECT question_id, event_id, reply_to_id, author_id
               FROM event_questions
              WHERE event_id = $1 AND question_id = $2 AND is_deleted = false",
        )
        .bind(event_id.0)
        .bind(question_id.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(row.map(|r| EventQuestionMeta {
            question_id: EventQuestionId(r.question_id),
            event_id: EventId(r.event_id),
            reply_to_id: r.reply_to_id.map(EventQuestionId),
            author_id: UserId(r.author_id),
        }))
    }

    async fn soft_delete_question(
        &self,
        event_id: EventId,
        question_id: EventQuestionId,
        deleted_at: DateTime<Utc>,
    ) -> DomainResult<bool> {
        // sd08-132: 質問なら配下の回答もまとめて論理削除する
        let affected = sqlx::query(
            "UPDATE event_questions
                SET is_deleted = true, deleted_at = $3
              WHERE event_id = $1
                AND (question_id = $2 OR reply_to_id = $2)
                AND is_deleted = false",
        )
        .bind(event_id.0)
        .bind(question_id.0)
        .bind(deleted_at)
        .execute(&self.pool)
        .await
        .map_err(db_err)?
        .rows_affected();
        Ok(affected > 0)
    }

    async fn cancel_event(
        &self,
        event_id: EventId,
        organizer_id: UserId,
        cancel_reason: &str,
        canceled_at: DateTime<Utc>,
    ) -> DomainResult<bool> {
        // sd08-150〜152: 主催者で、開始日時より前で、中止していない場合だけイベントを中止にする
        let affected = sqlx::query(
            "UPDATE events
                SET event_status = 2,
                    cancel_reason = $3,
                    canceled_at = $4
              WHERE event_id = $1
                AND organizer_id = $2
                AND is_deleted = false
                AND event_status = 1
                AND starts_at > $4",
        )
        .bind(event_id.0)
        .bind(organizer_id.0)
        .bind(cancel_reason)
        .bind(canceled_at)
        .execute(&self.pool)
        .await
        .map_err(db_err)?
        .rows_affected();
        Ok(affected > 0)
    }

    async fn find_event_for_delete(
        &self,
        event_id: EventId,
    ) -> DomainResult<Option<EventDeleteTarget>> {
        let row = sqlx::query_as::<_, DeleteTargetRow>(
            "SELECT event_id, organizer_id, event_title, starts_at, event_status, visibility
               FROM events
              WHERE event_id = $1 AND is_deleted = false",
        )
        .bind(event_id.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;

        let Some(r) = row else {
            return Ok(None);
        };
        let dept_rows: Vec<(i64,)> = sqlx::query_as(
            "SELECT department_id
               FROM event_visibility_targets
              WHERE event_id = $1
              ORDER BY department_id ASC",
        )
        .bind(r.event_id)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;

        Ok(Some(EventDeleteTarget {
            event_id: EventId(r.event_id),
            organizer_id: UserId(r.organizer_id),
            title: r.event_title,
            starts_at: r.starts_at,
            event_status: EventStatus::try_from(r.event_status)?,
            visibility: EventVisibility::try_from(r.visibility)?,
            visibility_department_ids: dept_rows.into_iter().map(|(d,)| DepartmentId(d)).collect(),
        }))
    }

    async fn soft_delete_event(
        &self,
        event_id: EventId,
        deleted_at: DateTime<Utc>,
    ) -> DomainResult<Option<Vec<UserId>>> {
        // sd40-6〜32: イベント行をロックし、関連テーブルと本体を 1 Tx で論理削除する(ADR-0086 の形 1)
        let mut tx = self.pool.begin().await.map_err(db_err)?;

        let locked: Option<(i64,)> = sqlx::query_as(
            "SELECT event_id FROM events WHERE event_id = $1 AND is_deleted = false FOR UPDATE",
        )
        .bind(event_id.0)
        .fetch_optional(&mut *tx)
        .await
        .map_err(db_err)?;
        if locked.is_none() {
            return Ok(None);
        }

        // sd40-6〜8: 論理削除前の参加者一覧を取得
        let part_rows: Vec<(i64,)> = sqlx::query_as(
            "SELECT user_id
               FROM event_participations
              WHERE event_id = $1
                AND participation_status = 1
                AND is_deleted = false
              ORDER BY user_id ASC",
        )
        .bind(event_id.0)
        .fetch_all(&mut *tx)
        .await
        .map_err(db_err)?;
        let participants: Vec<UserId> = part_rows.into_iter().map(|(id,)| UserId(id)).collect();

        // sd40-15〜17: イベント参加を論理削除する
        sqlx::query(
            "UPDATE event_participations
                SET is_deleted = true, deleted_at = $2
              WHERE event_id = $1 AND is_deleted = false",
        )
        .bind(event_id.0)
        .bind(deleted_at)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;

        // sd40-18〜20: お知らせを論理削除する
        sqlx::query(
            "UPDATE event_announcements
                SET is_deleted = true, deleted_at = $2
              WHERE event_id = $1 AND is_deleted = false",
        )
        .bind(event_id.0)
        .bind(deleted_at)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;

        // sd40-21〜23: 質問・回答を論理削除する
        sqlx::query(
            "UPDATE event_questions
                SET is_deleted = true, deleted_at = $2
              WHERE event_id = $1 AND is_deleted = false",
        )
        .bind(event_id.0)
        .bind(deleted_at)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;

        // sd40-24〜26: いいねを論理削除し、いいね数を減らす(ADR-0011)
        sqlx::query(
            "WITH deleted_likes AS (
                 UPDATE event_likes
                    SET is_deleted = true, deleted_at = $2
                  WHERE event_id = $1 AND is_deleted = false
                 RETURNING event_id
             )
             UPDATE events e
                SET like_count = GREATEST(e.like_count - (SELECT COUNT(*)::INT FROM deleted_likes), 0)
              WHERE e.event_id = $1",
        )
        .bind(event_id.0)
        .bind(deleted_at)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;

        // sd40-27〜29: 共有を論理削除し、共有数を減らす(ADR-0011)
        sqlx::query(
            "WITH deleted_shares AS (
                 UPDATE event_shares
                    SET is_deleted = true, deleted_at = $2
                  WHERE event_id = $1 AND is_deleted = false
                 RETURNING event_id
             )
             UPDATE events e
                SET share_count = GREATEST(e.share_count - (SELECT COUNT(*)::INT FROM deleted_shares), 0)
              WHERE e.event_id = $1",
        )
        .bind(event_id.0)
        .bind(deleted_at)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;

        // sd40-30〜32: イベント本体を論理削除する
        sqlx::query(
            "UPDATE events
                SET is_deleted = true, deleted_at = $2
              WHERE event_id = $1 AND is_deleted = false",
        )
        .bind(event_id.0)
        .bind(deleted_at)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;

        tx.commit().await.map_err(db_err)?;
        Ok(Some(participants))
    }

    async fn list_tomorrow_active_events(
        &self,
        now: DateTime<Utc>,
    ) -> DomainResult<Vec<TomorrowEventTarget>> {
        // sd42-4・ADR-0081: 日本時間(Asia/Tokyo)で翌日開催かつ未削除・未中止のイベント
        let rows = sqlx::query_as::<_, TomorrowRow>(
            "SELECT event_id, event_title, starts_at
               FROM events
              WHERE is_deleted = false
                AND event_status = 1
                AND (starts_at AT TIME ZONE 'Asia/Tokyo')::date
                    = ((($1 AT TIME ZONE 'Asia/Tokyo')::date) + 1)
              ORDER BY starts_at ASC, event_id ASC",
        )
        .bind(now)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(rows
            .into_iter()
            .map(|r| TomorrowEventTarget {
                event_id: EventId(r.event_id),
                title: r.event_title,
                starts_at: r.starts_at,
            })
            .collect())
    }
}

// === EventNotificationRepo 実装 =========================================================

#[async_trait]
impl EventNotificationRepo for PgEventRepo {
    async fn list_bell_subscribers_in_scope(
        &self,
        organizer_id: UserId,
        visibility: EventVisibility,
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
        .bind(organizer_id.0)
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
        actor_user_id: Option<UserId>,
        event_id: EventId,
        kind: i32,
        detail: &str,
        created_at: DateTime<Utc>,
    ) -> DomainResult<u64> {
        if recipient_ids.is_empty() {
            return Ok(0);
        }
        let recipient_raw: Vec<i64> = recipient_ids.iter().map(|id| id.0).collect();
        let actor_raw = actor_user_id.map(|id| id.0);
        let truncated_detail: String = detail.chars().take(500).collect();
        let inserted = sqlx::query(
            "INSERT INTO notifications
                 (to_user_id, actor_user_id, event_id, notification_kind, notification_detail, created_at)
             SELECT u.user_id, $2, $3, $4, $5, $6
               FROM users u
               JOIN google_accounts g ON g.google_account_id = u.google_account_id
              WHERE u.user_id = ANY($1::bigint[])
                AND ($2::bigint IS NULL OR u.user_id <> $2)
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
        .bind(actor_raw)
        .bind(event_id.0)
        .bind(kind)
        .bind(&truncated_detail)
        .bind(created_at)
        .execute(&self.pool)
        .await
        .map_err(db_err)?
        .rows_affected();
        Ok(inserted)
    }

    async fn notify_users_always(
        &self,
        recipient_ids: &[UserId],
        actor_user_id: Option<UserId>,
        event_id: EventId,
        kind: i32,
        detail: &str,
        created_at: DateTime<Utc>,
    ) -> DomainResult<u64> {
        if recipient_ids.is_empty() {
            return Ok(0);
        }
        let recipient_raw: Vec<i64> = recipient_ids.iter().map(|id| id.0).collect();
        let actor_raw = actor_user_id.map(|id| id.0);
        let truncated_detail: String = detail.chars().take(500).collect();
        // 常にオンの通知(10〜12)は notify_on や種別設定を無視するが、削除中・停止中ユーザーは除く(product-specs/通知.md)
        let inserted = sqlx::query(
            "INSERT INTO notifications
                 (to_user_id, actor_user_id, event_id, notification_kind, notification_detail, created_at)
             SELECT u.user_id, $2, $3, $4, $5, $6
               FROM users u
               JOIN google_accounts g ON g.google_account_id = u.google_account_id
              WHERE u.user_id = ANY($1::bigint[])
                AND ($2::bigint IS NULL OR u.user_id <> $2)
                AND u.is_deleted = false
                AND g.user_status = 1",
        )
        .bind(&recipient_raw)
        .bind(actor_raw)
        .bind(event_id.0)
        .bind(kind)
        .bind(&truncated_detail)
        .bind(created_at)
        .execute(&self.pool)
        .await
        .map_err(db_err)?
        .rows_affected();
        Ok(inserted)
    }

    async fn notify_day_before_if_unsent(
        &self,
        recipient_ids: &[UserId],
        event_id: EventId,
        detail: &str,
        created_at: DateTime<Utc>,
    ) -> DomainResult<u64> {
        if recipient_ids.is_empty() {
            return Ok(0);
        }
        let recipient_raw: Vec<i64> = recipient_ids.iter().map(|id| id.0).collect();
        let truncated_detail: String = detail.chars().take(500).collect();

        // sd42-11・ADR-0081: 同時実行でも二重通知しないようイベント行をロックしたうえで未送信宛先のみ INSERT
        let mut tx = self.pool.begin().await.map_err(db_err)?;
        let locked: Option<(i64,)> = sqlx::query_as(
            "SELECT event_id
               FROM events
              WHERE event_id = $1 AND is_deleted = false AND event_status = 1
              FOR UPDATE",
        )
        .bind(event_id.0)
        .fetch_optional(&mut *tx)
        .await
        .map_err(db_err)?;
        if locked.is_none() {
            return Ok(0);
        }

        let inserted = sqlx::query(
            "INSERT INTO notifications
                 (to_user_id, actor_user_id, event_id, notification_kind, notification_detail, created_at)
             SELECT u.user_id, NULL, $2, $3, $4, $5
               FROM users u
               JOIN google_accounts g ON g.google_account_id = u.google_account_id
              WHERE u.user_id = ANY($1::bigint[])
                AND u.is_deleted = false
                AND g.user_status = 1
                AND u.notify_on = true
                AND NOT EXISTS (
                    SELECT 1 FROM notification_type_settings nts
                     WHERE nts.user_id = u.user_id
                       AND nts.notification_kind = $3
                )
                AND NOT EXISTS (
                    SELECT 1 FROM notifications n
                     WHERE n.to_user_id = u.user_id
                       AND n.event_id = $2
                       AND n.notification_kind = $3
                )",
        )
        .bind(&recipient_raw)
        .bind(event_id.0)
        .bind(NOTIFICATION_KIND_EVENT_REMINDER)
        .bind(&truncated_detail)
        .bind(created_at)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?
        .rows_affected();

        tx.commit().await.map_err(db_err)?;
        Ok(inserted)
    }
}
