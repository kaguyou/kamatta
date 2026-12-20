//! 他機能(学内マップ sd13・管理イベント sd36/38・カレンダー sd11・検索 sd15)から
//! イベントを読み取る共通の読み取り専用 DM(`EventQueryRepo`)の PostgreSQL 実装(ADR-0096)。
//! すべてのイベント読み取りを `PgEventRepo` に集約する。
use std::collections::HashMap;

use async_trait::async_trait;
use chrono::{DateTime, Utc};

use crate::domain::admin_event::{
    AdminEventCalendarItem, AdminEventDetail, AdminEventId, AdminEventListItem,
    AdminEventStatusFilter, compute_display_status, format_event_place,
};
use crate::domain::calendar::{CalendarEventItem, CalendarPeriod};
use crate::domain::error::DomainResult;
use crate::domain::event::EventQueryRepo;
use crate::domain::facility::{BuildingId, FacilityId, FloorEventItem};
use crate::domain::post::{PostViewer, PostVisibility};
use crate::domain::search::{
    NextScheduleCandidate, NextScheduleKind, SearchEventItem, escape_like_pattern,
};
use crate::domain::user::{UserId, UserType};
use crate::infra::db_err;
use crate::infra::pg_events::PgEventRepo;

// === 学内マップ(sd13)用行 =============================================================

#[derive(sqlx::FromRow)]
struct FloorEventRow {
    event_id: i64,
    facility_id: i64,
    facility_name: String,
    event_title: String,
    organizer_id: i64,
    organizer_display_name: String,
    starts_at: DateTime<Utc>,
    ends_at: DateTime<Utc>,
    event_status: i32,
}

impl FloorEventRow {
    fn into_item(self, viewer_id: UserId) -> FloorEventItem {
        let organizer_id = UserId(self.organizer_id);
        FloorEventItem {
            event_id: self.event_id,
            facility_id: FacilityId(self.facility_id),
            facility_name: self.facility_name,
            event_title: self.event_title,
            organizer_id,
            organizer_display_name: self.organizer_display_name,
            starts_at: self.starts_at,
            ends_at: self.ends_at,
            event_status: self.event_status,
            is_mine: organizer_id == viewer_id,
        }
    }
}

// === 管理者イベント照会(sd36・sd38)用行 ==============================================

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

// === カレンダー(sd11)用行 =============================================================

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

// === 検索(sd15)用行 ===================================================================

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
impl EventQueryRepo for PgEventRepo {
    async fn list_visible_by_floor(
        &self,
        building_id: BuildingId,
        floor_number: i32,
        viewer_id: UserId,
        now: DateTime<Utc>,
    ) -> DomainResult<Vec<FloorEventItem>> {
        let rows = sqlx::query_as::<_, FloorEventRow>(
            "SELECT e.event_id,
                    e.facility_id,
                    f.facility_name,
                    e.event_title,
                    e.organizer_id,
                    e.organizer_display_name,
                    e.starts_at,
                    e.ends_at,
                    e.event_status
               FROM events e
               JOIN facilities f ON f.facility_id = e.facility_id
              WHERE e.is_deleted = false
                AND e.venue_type = 1
                AND f.building_id = $1
                AND f.floor_number = $2
                AND (
                    e.event_status = 1
                    OR (
                        e.event_status = 2
                        AND (e.starts_at AT TIME ZONE 'Asia/Tokyo')::date >= ($4 AT TIME ZONE 'Asia/Tokyo')::date
                    )
                )
                AND (
                    e.visibility = 1
                    OR e.organizer_id = $3
                    OR (
                        e.visibility = 2
                        AND EXISTS (
                            SELECT 1
                              FROM event_visibility_targets evt
                              JOIN profiles p ON p.department_id = evt.department_id
                             WHERE evt.event_id = e.event_id
                               AND p.user_id = $3
                        )
                    )
                )
              ORDER BY e.starts_at ASC, e.event_id ASC",
        )
        .bind(building_id.0)
        .bind(floor_number)
        .bind(viewer_id.0)
        .bind(now)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(rows.into_iter().map(|r| r.into_item(viewer_id)).collect())
    }

    async fn list_visible_outdoor(
        &self,
        viewer_id: UserId,
        now: DateTime<Utc>,
    ) -> DomainResult<Vec<FloorEventItem>> {
        let rows = sqlx::query_as::<_, FloorEventRow>(
            "SELECT e.event_id,
                    e.facility_id,
                    f.facility_name,
                    e.event_title,
                    e.organizer_id,
                    e.organizer_display_name,
                    e.starts_at,
                    e.ends_at,
                    e.event_status
               FROM events e
               JOIN facilities f ON f.facility_id = e.facility_id
              WHERE e.is_deleted = false
                AND e.venue_type = 1
                AND f.building_id IS NULL
                AND (
                    e.event_status = 1
                    OR (
                        e.event_status = 2
                        AND (e.starts_at AT TIME ZONE 'Asia/Tokyo')::date >= ($2 AT TIME ZONE 'Asia/Tokyo')::date
                    )
                )
                AND (
                    e.visibility = 1
                    OR e.organizer_id = $1
                    OR (
                        e.visibility = 2
                        AND EXISTS (
                            SELECT 1
                              FROM event_visibility_targets evt
                              JOIN profiles p ON p.department_id = evt.department_id
                             WHERE evt.event_id = e.event_id
                               AND p.user_id = $1
                        )
                    )
                )
              ORDER BY e.starts_at ASC, e.event_id ASC",
        )
        .bind(viewer_id.0)
        .bind(now)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(rows.into_iter().map(|r| r.into_item(viewer_id)).collect())
    }

    async fn list_admin_events(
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

    async fn find_admin_event_detail(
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

    async fn list_admin_calendar_events(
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

    async fn list_calendar_visible_by_ids_in_period(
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

    async fn list_calendar_visible_in_period(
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
