//! ユーザー予定DM・(sd11用)イベント読み取りDM の PostgreSQL 実装。
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::PgPool;

use crate::domain::calendar::{
    CalendarEventItem, CalendarEventRepo, CalendarPeriod, ScheduleCategory, ScheduleId,
    UserScheduleItem, UserScheduleRepo, ValidatedScheduleInput, schedule_log_detail,
};
use crate::domain::error::DomainResult;
use crate::domain::facility::FacilityId;
use crate::domain::user::UserId;
use crate::domain::user_operation_log::UserOperation;
use crate::infra::db_err;

// === ユーザー予定DM ===================================================================

pub struct PgUserScheduleRepo {
    pool: PgPool,
}

impl PgUserScheduleRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct UserScheduleRow {
    schedule_id: i64,
    user_id: i64,
    schedule_title: String,
    category: i32,
    starts_at: DateTime<Utc>,
    ends_at: DateTime<Utc>,
    all_day: bool,
    schedule_place: Option<String>,
    memo: Option<String>,
}

impl TryFrom<UserScheduleRow> for UserScheduleItem {
    type Error = crate::domain::error::DomainError;

    fn try_from(r: UserScheduleRow) -> Result<Self, Self::Error> {
        let cat = ScheduleCategory::try_from(r.category)?;
        Ok(Self {
            schedule_id: ScheduleId(r.schedule_id),
            user_id: UserId(r.user_id),
            title: r.schedule_title,
            category: cat.code(),
            category_label: cat.label().to_string(),
            starts_at: r.starts_at,
            ends_at: r.ends_at,
            all_day: r.all_day,
            place: r.schedule_place,
            memo: r.memo,
        })
    }
}

/// ユーザー操作ログを、予定の書き込みと同じトランザクションで 1 行書く(ADR-0086 の形 1)。
async fn insert_schedule_log(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user_id: UserId,
    operation: UserOperation,
    schedule_id: ScheduleId,
    now: DateTime<Utc>,
) -> DomainResult<()> {
    sqlx::query(
        "INSERT INTO user_operation_logs (user_id, logged_at, operation, operation_detail)
         VALUES ($1, $2, $3, $4)",
    )
    .bind(user_id.0)
    .bind(now)
    .bind(operation.code())
    .bind(schedule_log_detail(schedule_id))
    .execute(&mut **tx)
    .await
    .map_err(db_err)?;
    Ok(())
}

#[async_trait]
impl UserScheduleRepo for PgUserScheduleRepo {
    async fn list_by_period(
        &self,
        user_id: UserId,
        period: CalendarPeriod,
    ) -> DomainResult<Vec<UserScheduleItem>> {
        let rows = sqlx::query_as::<_, UserScheduleRow>(
            "SELECT schedule_id,
                    user_id,
                    schedule_title,
                    category,
                    starts_at,
                    ends_at,
                    all_day,
                    schedule_place,
                    memo
               FROM user_schedules
              WHERE user_id = $1
                AND is_deleted = false
                AND starts_at < $3
                AND (ends_at > $2 OR (all_day = true AND ends_at >= $2))
              ORDER BY starts_at ASC, schedule_id ASC",
        )
        .bind(user_id.0)
        .bind(period.from)
        .bind(period.to)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;

        rows.into_iter().map(UserScheduleItem::try_from).collect()
    }

    async fn find_owned(
        &self,
        user_id: UserId,
        schedule_id: ScheduleId,
    ) -> DomainResult<Option<UserScheduleItem>> {
        let row = sqlx::query_as::<_, UserScheduleRow>(
            "SELECT schedule_id,
                    user_id,
                    schedule_title,
                    category,
                    starts_at,
                    ends_at,
                    all_day,
                    schedule_place,
                    memo
               FROM user_schedules
              WHERE user_id = $1
                AND schedule_id = $2
                AND is_deleted = false",
        )
        .bind(user_id.0)
        .bind(schedule_id.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;

        row.map(UserScheduleItem::try_from).transpose()
    }

    async fn create(
        &self,
        user_id: UserId,
        input: &ValidatedScheduleInput,
        now: DateTime<Utc>,
    ) -> DomainResult<UserScheduleItem> {
        let mut tx = self.pool.begin().await.map_err(db_err)?;
        // sd12-17〜19: ユーザー予定を登録する
        let row = sqlx::query_as::<_, UserScheduleRow>(
            "INSERT INTO user_schedules (
                 user_id, schedule_title, category, starts_at, ends_at, all_day, schedule_place, memo
             )
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
             RETURNING schedule_id, user_id, schedule_title, category, starts_at, ends_at, all_day, schedule_place, memo",
        )
        .bind(user_id.0)
        .bind(&input.title)
        .bind(input.category.code())
        .bind(input.starts_at)
        .bind(input.ends_at)
        .bind(input.all_day)
        .bind(input.place.as_deref())
        .bind(input.memo.as_deref())
        .fetch_one(&mut *tx)
        .await
        .map_err(db_err)?;
        let item = UserScheduleItem::try_from(row)?;

        // sd12-23〜25: 予定の追加を記録する(同じトランザクション)
        insert_schedule_log(&mut tx, user_id, UserOperation::CreateSchedule, item.schedule_id, now)
            .await?;
        tx.commit().await.map_err(db_err)?;
        Ok(item)
    }

    async fn update(
        &self,
        user_id: UserId,
        schedule_id: ScheduleId,
        input: &ValidatedScheduleInput,
        now: DateTime<Utc>,
    ) -> DomainResult<Option<UserScheduleItem>> {
        let mut tx = self.pool.begin().await.map_err(db_err)?;
        // sd12-20〜22: ユーザー予定を更新する
        let row = sqlx::query_as::<_, UserScheduleRow>(
            "UPDATE user_schedules
                SET schedule_title = $3,
                    category = $4,
                    starts_at = $5,
                    ends_at = $6,
                    all_day = $7,
                    schedule_place = $8,
                    memo = $9
              WHERE user_id = $1
                AND schedule_id = $2
                AND is_deleted = false
             RETURNING schedule_id, user_id, schedule_title, category, starts_at, ends_at, all_day, schedule_place, memo",
        )
        .bind(user_id.0)
        .bind(schedule_id.0)
        .bind(&input.title)
        .bind(input.category.code())
        .bind(input.starts_at)
        .bind(input.ends_at)
        .bind(input.all_day)
        .bind(input.place.as_deref())
        .bind(input.memo.as_deref())
        .fetch_optional(&mut *tx)
        .await
        .map_err(db_err)?;
        let Some(row) = row else {
            // 対象が無い: 何も書かずに終わる(トランザクションは drop で取り消す)
            return Ok(None);
        };
        let item = UserScheduleItem::try_from(row)?;

        // sd12-23〜25: 予定の編集を記録する(同じトランザクション)
        insert_schedule_log(&mut tx, user_id, UserOperation::UpdateSchedule, item.schedule_id, now)
            .await?;
        tx.commit().await.map_err(db_err)?;
        Ok(Some(item))
    }

    async fn delete(
        &self,
        user_id: UserId,
        schedule_id: ScheduleId,
        now: DateTime<Utc>,
    ) -> DomainResult<bool> {
        let mut tx = self.pool.begin().await.map_err(db_err)?;
        // sd11-44〜45: ユーザー予定を削除する
        let res = sqlx::query(
            "DELETE FROM user_schedules
              WHERE user_id = $1
                AND schedule_id = $2
                AND is_deleted = false",
        )
        .bind(user_id.0)
        .bind(schedule_id.0)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;
        if res.rows_affected() == 0 {
            return Ok(false);
        }

        // sd11-46〜48: 予定の削除を記録する(同じトランザクション)
        insert_schedule_log(&mut tx, user_id, UserOperation::DeleteSchedule, schedule_id, now)
            .await?;
        tx.commit().await.map_err(db_err)?;
        Ok(true)
    }
}

// === sd11 用イベント読み取りDM =========================================================

pub struct PgCalendarEventRepo {
    pool: PgPool,
}

impl PgCalendarEventRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct CalendarEventRow {
    event_id: i64,
    event_title: String,
    organizer_id: i64,
    organizer_display_name: String,
    starts_at: DateTime<Utc>,
    ends_at: DateTime<Utc>,
    venue_type: i32,
    facility_id: Option<i64>,
    building_name: Option<String>,
    floor_number: Option<i32>,
    facility_name: Option<String>,
    event_place: Option<String>,
    event_status: i32,
    cancel_reason: Option<String>,
    is_participating: bool,
}

impl CalendarEventRow {
    fn into_item(self, viewer_id: UserId) -> CalendarEventItem {
        let organizer_id = UserId(self.organizer_id);
        let place = if self.venue_type == 1 {
            match (self.building_name, self.floor_number, self.facility_name) {
                (Some(b), Some(fl), Some(f)) => format!("{b} {fl}F {f}"),
                (_, _, Some(f)) => f,
                _ => String::new(),
            }
        } else {
            self.event_place.unwrap_or_default()
        };
        CalendarEventItem {
            event_id: self.event_id,
            event_title: self.event_title,
            organizer_id,
            organizer_display_name: self.organizer_display_name,
            starts_at: self.starts_at,
            ends_at: self.ends_at,
            venue_type: self.venue_type,
            facility_id: self.facility_id.map(FacilityId),
            place,
            event_status: self.event_status,
            cancel_reason: self.cancel_reason,
            is_participating: self.is_participating,
            is_mine: organizer_id == viewer_id,
        }
    }
}

#[async_trait]
impl CalendarEventRepo for PgCalendarEventRepo {
    async fn list_participating_event_ids(&self, user_id: UserId) -> DomainResult<Vec<i64>> {
        let rows: Vec<(i64,)> = sqlx::query_as(
            "SELECT event_id
               FROM event_participations
              WHERE user_id = $1
                AND participation_status = 1
                AND is_deleted = false
              ORDER BY event_id ASC",
        )
        .bind(user_id.0)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;

        Ok(rows.into_iter().map(|(id,)| id).collect())
    }

    async fn list_visible_by_ids_in_period(
        &self,
        event_ids: &[i64],
        viewer_id: UserId,
        period: CalendarPeriod,
        now: DateTime<Utc>,
    ) -> DomainResult<Vec<CalendarEventItem>> {
        if event_ids.is_empty() {
            return Ok(Vec::new());
        }
        let rows = sqlx::query_as::<_, CalendarEventRow>(
            "SELECT e.event_id,
                    e.event_title,
                    e.organizer_id,
                    e.organizer_display_name,
                    e.starts_at,
                    e.ends_at,
                    e.venue_type,
                    e.facility_id,
                    b.building_name,
                    f.floor_number,
                    f.facility_name,
                    e.event_place,
                    e.event_status,
                    e.cancel_reason,
                    EXISTS (
                        SELECT 1
                          FROM event_participations ep
                         WHERE ep.event_id = e.event_id
                           AND ep.user_id = $2
                           AND ep.participation_status = 1
                           AND ep.is_deleted = false
                    ) AS is_participating
               FROM events e
               LEFT JOIN facilities f ON f.facility_id = e.facility_id
               LEFT JOIN buildings b ON b.building_id = f.building_id
              WHERE e.event_id = ANY($1::bigint[])
                AND e.is_deleted = false
                AND e.starts_at < $4
                AND e.ends_at > $3
                AND (
                    e.event_status = 1
                    OR (
                        e.event_status = 2
                        AND (e.starts_at AT TIME ZONE 'Asia/Tokyo')::date >= ($5 AT TIME ZONE 'Asia/Tokyo')::date
                    )
                )
                AND (
                    e.visibility = 1
                    OR e.organizer_id = $2
                    OR EXISTS (
                        SELECT 1
                          FROM users u
                         WHERE u.user_id = $2
                           AND u.user_type = 2
                    )
                    OR (
                        e.visibility = 2
                        AND EXISTS (
                            SELECT 1
                              FROM event_visibility_targets evt
                              JOIN profiles pr ON pr.department_id = evt.department_id
                             WHERE evt.event_id = e.event_id
                               AND pr.user_id = $2
                        )
                    )
                )
              ORDER BY e.starts_at ASC, e.event_id ASC",
        )
        .bind(event_ids)
        .bind(viewer_id.0)
        .bind(period.from)
        .bind(period.to)
        .bind(now)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;

        Ok(rows.into_iter().map(|r| r.into_item(viewer_id)).collect())
    }

    async fn list_visible_in_period(
        &self,
        viewer_id: UserId,
        period: CalendarPeriod,
        now: DateTime<Utc>,
    ) -> DomainResult<Vec<CalendarEventItem>> {
        let rows = sqlx::query_as::<_, CalendarEventRow>(
            "SELECT e.event_id,
                    e.event_title,
                    e.organizer_id,
                    e.organizer_display_name,
                    e.starts_at,
                    e.ends_at,
                    e.venue_type,
                    e.facility_id,
                    b.building_name,
                    f.floor_number,
                    f.facility_name,
                    e.event_place,
                    e.event_status,
                    e.cancel_reason,
                    EXISTS (
                        SELECT 1
                          FROM event_participations ep
                         WHERE ep.event_id = e.event_id
                           AND ep.user_id = $1
                           AND ep.participation_status = 1
                           AND ep.is_deleted = false
                    ) AS is_participating
               FROM events e
               LEFT JOIN facilities f ON f.facility_id = e.facility_id
               LEFT JOIN buildings b ON b.building_id = f.building_id
              WHERE e.is_deleted = false
                AND e.starts_at < $3
                AND e.ends_at > $2
                AND (
                    e.event_status = 1
                    OR (
                        e.event_status = 2
                        AND (e.starts_at AT TIME ZONE 'Asia/Tokyo')::date >= ($4 AT TIME ZONE 'Asia/Tokyo')::date
                    )
                )
                AND (
                    e.visibility = 1
                    OR e.organizer_id = $1
                    OR EXISTS (
                        SELECT 1
                          FROM users u
                         WHERE u.user_id = $1
                           AND u.user_type = 2
                    )
                    OR (
                        e.visibility = 2
                        AND EXISTS (
                            SELECT 1
                              FROM event_visibility_targets evt
                              JOIN profiles pr ON pr.department_id = evt.department_id
                             WHERE evt.event_id = e.event_id
                               AND pr.user_id = $1
                        )
                    )
                )
              ORDER BY e.starts_at ASC, e.event_id ASC",
        )
        .bind(viewer_id.0)
        .bind(period.from)
        .bind(period.to)
        .bind(now)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;

        Ok(rows.into_iter().map(|r| r.into_item(viewer_id)).collect())
    }
}
