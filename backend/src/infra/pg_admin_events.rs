//! sd36(イベント画面・管理者)・sd38(イベントカレンダー画面・管理者)の照会 PostgreSQL 実装。
//! イベント削除は sd40(`infra::pg_events`)を再利用する。`EventRepo` への統合は #152 で整理する。
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::PgPool;

use crate::domain::admin_event::{
    AdminEventCalendarItem, AdminEventDetail, AdminEventId, AdminEventListItem,
    AdminEventQueryRepo, AdminEventStatusFilter, compute_display_status, format_event_place,
};
use crate::domain::error::DomainResult;
use crate::domain::user::UserId;
use crate::infra::db_err;

pub struct PgAdminEventQueryRepo {
    pool: PgPool,
}

impl PgAdminEventQueryRepo {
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
struct AdminEventListRow {
    event_id: i64,
    event_title: String,
    organizer_id: i64,
    organizer_display_name: String,
    starts_at: DateTime<Utc>,
    ends_at: DateTime<Utc>,
    venue_type: i32,
    building_name: Option<String>,
    floor_number: Option<i32>,
    facility_name: Option<String>,
    event_place: Option<String>,
    visibility: i32,
    has_capacity: bool,
    capacity: Option<i32>,
    participant_count: i64,
    event_status: i32,
    cancel_reason: Option<String>,
    report_count: i64,
    pending_report_count: i64,
}

#[derive(sqlx::FromRow)]
struct AdminEventDetailRow {
    event_id: i64,
    event_title: String,
    organizer_id: i64,
    organizer_display_name: String,
    starts_at: DateTime<Utc>,
    ends_at: DateTime<Utc>,
    doors_open_at: Option<DateTime<Utc>>,
    entry_deadline: Option<DateTime<Utc>>,
    venue_type: i32,
    building_name: Option<String>,
    floor_number: Option<i32>,
    facility_name: Option<String>,
    event_place: Option<String>,
    visibility: i32,
    has_capacity: bool,
    capacity: Option<i32>,
    participant_count: i64,
    description: Option<String>,
    event_status: i32,
    cancel_reason: Option<String>,
    canceled_at: Option<DateTime<Utc>>,
    like_count: i32,
    share_count: i32,
    posted_at: DateTime<Utc>,
    report_count: i64,
    pending_report_count: i64,
}

#[derive(sqlx::FromRow)]
struct AdminEventCalendarRow {
    event_id: i64,
    event_title: String,
    organizer_id: i64,
    organizer_display_name: String,
    starts_at: DateTime<Utc>,
    ends_at: DateTime<Utc>,
    venue_type: i32,
    building_name: Option<String>,
    floor_number: Option<i32>,
    facility_name: Option<String>,
    event_place: Option<String>,
    has_capacity: bool,
    capacity: Option<i32>,
    participant_count: i64,
    event_status: i32,
    cancel_reason: Option<String>,
    report_count: i64,
    pending_report_count: i64,
}

#[async_trait]
impl AdminEventQueryRepo for PgAdminEventQueryRepo {
    async fn list_events(
        &self,
        keyword: Option<&str>,
        status: AdminEventStatusFilter,
        now: DateTime<Utc>,
    ) -> DomainResult<Vec<AdminEventListItem>> {
        let pattern = keyword.map(escape_like_pattern);
        let status_code = match status {
            AdminEventStatusFilter::All => "all",
            AdminEventStatusFilter::Upcoming => "upcoming",
            AdminEventStatusFilter::Canceled => "canceled",
            AdminEventStatusFilter::Ended => "ended",
            AdminEventStatusFilter::Reported => "reported",
        };

        let rows = sqlx::query_as::<_, AdminEventListRow>(
            "SELECT e.event_id,
                    e.event_title,
                    e.organizer_id,
                    e.organizer_display_name,
                    e.starts_at,
                    e.ends_at,
                    e.venue_type,
                    b.building_name,
                    f.floor_number,
                    f.facility_name,
                    e.event_place,
                    e.visibility,
                    e.has_capacity,
                    e.capacity,
                    (SELECT COUNT(*)
                       FROM event_participations ep
                      WHERE ep.event_id = e.event_id
                        AND ep.participation_status = 1
                        AND ep.is_deleted = false) AS participant_count,
                    e.event_status,
                    e.cancel_reason,
                    (SELECT COUNT(*)
                       FROM event_reports er
                      WHERE er.event_id = e.event_id) AS report_count,
                    (SELECT COUNT(*)
                       FROM event_reports er
                       JOIN reports r ON r.report_id = er.report_id
                      WHERE er.event_id = e.event_id
                        AND r.report_status = 1) AS pending_report_count
               FROM events e
               LEFT JOIN facilities f ON f.facility_id = e.facility_id
               LEFT JOIN buildings b ON b.building_id = f.building_id
              WHERE e.is_deleted = false
                AND (
                    $1::TEXT IS NULL
                    OR e.event_title ILIKE $1 ESCAPE '\\'
                    OR e.organizer_display_name ILIKE $1 ESCAPE '\\'
                )
                AND (
                    $2 = 'all'
                    OR ($2 = 'upcoming' AND e.event_status = 1 AND e.ends_at > $3)
                    OR ($2 = 'canceled' AND e.event_status = 2)
                    OR ($2 = 'ended' AND e.event_status = 1 AND e.ends_at <= $3)
                    OR ($2 = 'reported' AND EXISTS (
                        SELECT 1 FROM event_reports er WHERE er.event_id = e.event_id
                    ))
                )
              ORDER BY e.starts_at DESC, e.event_id DESC",
        )
        .bind(pattern.as_deref())
        .bind(status_code)
        .bind(now)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;

        rows.into_iter()
            .map(|r| {
                let display_status = compute_display_status(r.event_status, r.ends_at, now)?;
                let place_display = format_event_place(
                    r.venue_type,
                    r.building_name.as_deref(),
                    r.floor_number,
                    r.facility_name.as_deref(),
                    r.event_place.as_deref(),
                );
                Ok(AdminEventListItem {
                    event_id: AdminEventId(r.event_id),
                    event_title: r.event_title,
                    organizer_id: UserId(r.organizer_id),
                    organizer_display_name: r.organizer_display_name,
                    starts_at: r.starts_at,
                    ends_at: r.ends_at,
                    venue_type: r.venue_type,
                    place_display,
                    visibility: r.visibility,
                    has_capacity: r.has_capacity,
                    capacity: r.capacity,
                    participant_count: r.participant_count,
                    event_status: r.event_status,
                    display_status,
                    cancel_reason: r.cancel_reason,
                    report_count: r.report_count,
                    pending_report_count: r.pending_report_count,
                })
            })
            .collect()
    }

    async fn find_event_detail(
        &self,
        event_id: AdminEventId,
        now: DateTime<Utc>,
    ) -> DomainResult<Option<AdminEventDetail>> {
        let row = sqlx::query_as::<_, AdminEventDetailRow>(
            "SELECT e.event_id,
                    e.event_title,
                    e.organizer_id,
                    e.organizer_display_name,
                    e.starts_at,
                    e.ends_at,
                    e.doors_open_at,
                    e.entry_deadline,
                    e.venue_type,
                    b.building_name,
                    f.floor_number,
                    f.facility_name,
                    e.event_place,
                    e.visibility,
                    e.has_capacity,
                    e.capacity,
                    (SELECT COUNT(*)
                       FROM event_participations ep
                      WHERE ep.event_id = e.event_id
                        AND ep.participation_status = 1
                        AND ep.is_deleted = false) AS participant_count,
                    e.description,
                    e.event_status,
                    e.cancel_reason,
                    e.canceled_at,
                    e.like_count,
                    e.share_count,
                    e.posted_at,
                    (SELECT COUNT(*)
                       FROM event_reports er
                      WHERE er.event_id = e.event_id) AS report_count,
                    (SELECT COUNT(*)
                       FROM event_reports er
                       JOIN reports r ON r.report_id = er.report_id
                      WHERE er.event_id = e.event_id
                        AND r.report_status = 1) AS pending_report_count
               FROM events e
               LEFT JOIN facilities f ON f.facility_id = e.facility_id
               LEFT JOIN buildings b ON b.building_id = f.building_id
              WHERE e.event_id = $1
                AND e.is_deleted = false",
        )
        .bind(event_id.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;

        let Some(r) = row else {
            return Ok(None);
        };

        let dept_rows: Vec<(String,)> = sqlx::query_as(
            "SELECT d.department_name
               FROM event_visibility_targets evt
               JOIN departments d ON d.department_id = evt.department_id
              WHERE evt.event_id = $1
              ORDER BY d.department_id ASC",
        )
        .bind(event_id.0)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;

        let display_status = compute_display_status(r.event_status, r.ends_at, now)?;
        let place_display = format_event_place(
            r.venue_type,
            r.building_name.as_deref(),
            r.floor_number,
            r.facility_name.as_deref(),
            r.event_place.as_deref(),
        );

        Ok(Some(AdminEventDetail {
            event_id: AdminEventId(r.event_id),
            event_title: r.event_title,
            organizer_id: UserId(r.organizer_id),
            organizer_display_name: r.organizer_display_name,
            starts_at: r.starts_at,
            ends_at: r.ends_at,
            doors_open_at: r.doors_open_at,
            entry_deadline: r.entry_deadline,
            venue_type: r.venue_type,
            place_display,
            visibility: r.visibility,
            visibility_department_names: dept_rows.into_iter().map(|(n,)| n).collect(),
            has_capacity: r.has_capacity,
            capacity: r.capacity,
            participant_count: r.participant_count,
            description: r.description,
            event_status: r.event_status,
            display_status,
            cancel_reason: r.cancel_reason,
            canceled_at: r.canceled_at,
            like_count: r.like_count,
            share_count: r.share_count,
            posted_at: r.posted_at,
            report_count: r.report_count,
            pending_report_count: r.pending_report_count,
        }))
    }

    async fn list_calendar_events(
        &self,
        range_start: DateTime<Utc>,
        range_end: DateTime<Utc>,
        now: DateTime<Utc>,
    ) -> DomainResult<Vec<AdminEventCalendarItem>> {
        let rows = sqlx::query_as::<_, AdminEventCalendarRow>(
            "SELECT e.event_id,
                    e.event_title,
                    e.organizer_id,
                    e.organizer_display_name,
                    e.starts_at,
                    e.ends_at,
                    e.venue_type,
                    b.building_name,
                    f.floor_number,
                    f.facility_name,
                    e.event_place,
                    e.has_capacity,
                    e.capacity,
                    (SELECT COUNT(*)
                       FROM event_participations ep
                      WHERE ep.event_id = e.event_id
                        AND ep.participation_status = 1
                        AND ep.is_deleted = false) AS participant_count,
                    e.event_status,
                    e.cancel_reason,
                    (SELECT COUNT(*)
                       FROM event_reports er
                      WHERE er.event_id = e.event_id) AS report_count,
                    (SELECT COUNT(*)
                       FROM event_reports er
                       JOIN reports r ON r.report_id = er.report_id
                      WHERE er.event_id = e.event_id
                        AND r.report_status = 1) AS pending_report_count
               FROM events e
               LEFT JOIN facilities f ON f.facility_id = e.facility_id
               LEFT JOIN buildings b ON b.building_id = f.building_id
              WHERE e.is_deleted = false
                AND e.starts_at < $2
                AND e.ends_at > $1
              ORDER BY e.starts_at ASC, e.event_id ASC",
        )
        .bind(range_start)
        .bind(range_end)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;

        rows.into_iter()
            .map(|r| {
                let display_status = compute_display_status(r.event_status, r.ends_at, now)?;
                let place_display = format_event_place(
                    r.venue_type,
                    r.building_name.as_deref(),
                    r.floor_number,
                    r.facility_name.as_deref(),
                    r.event_place.as_deref(),
                );
                Ok(AdminEventCalendarItem {
                    event_id: AdminEventId(r.event_id),
                    event_title: r.event_title,
                    organizer_id: UserId(r.organizer_id),
                    organizer_display_name: r.organizer_display_name,
                    starts_at: r.starts_at,
                    ends_at: r.ends_at,
                    venue_type: r.venue_type,
                    place_display,
                    has_capacity: r.has_capacity,
                    capacity: r.capacity,
                    participant_count: r.participant_count,
                    event_status: r.event_status,
                    display_status,
                    cancel_reason: r.cancel_reason,
                    report_count: r.report_count,
                    pending_report_count: r.pending_report_count,
                })
            })
            .collect()
    }
}
