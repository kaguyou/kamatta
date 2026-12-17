//! 施設DM・混雑度状況DM・施設利用予定DM・(sd13用)イベントDM の PostgreSQL 実装。
use std::collections::HashMap;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::PgPool;

use crate::domain::error::DomainResult;
use crate::domain::facility::{
    AdminCongestionPostItem, Building, BuildingId, CongestionLevel, CongestionStatusRepo,
    CongestionSummary, Facility, FacilityEventRepo, FacilityId, FacilityRepo, FacilityUsePlanId,
    FacilityUsePlanItem, FacilityUsePlanRepo, FloorEventItem, NewFacilityUsePlan,
};
use crate::domain::user::UserId;
use crate::infra::db_err;

// === 施設DM =========================================================================

pub struct PgFacilityRepo {
    pool: PgPool,
}

impl PgFacilityRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct BuildingRow {
    building_id: i64,
    building_name: String,
    map_position: String,
}

impl From<BuildingRow> for Building {
    fn from(r: BuildingRow) -> Self {
        Self {
            building_id: BuildingId(r.building_id),
            building_name: r.building_name,
            map_position: r.map_position,
        }
    }
}

#[derive(sqlx::FromRow)]
struct FacilityRow {
    facility_id: i64,
    building_id: Option<i64>,
    floor_number: Option<i32>,
    facility_name: String,
    facility_kind: i32,
}

impl From<FacilityRow> for Facility {
    fn from(r: FacilityRow) -> Self {
        Self {
            facility_id: FacilityId(r.facility_id),
            building_id: r.building_id.map(BuildingId),
            floor_number: r.floor_number,
            facility_name: r.facility_name,
            facility_kind: r.facility_kind,
        }
    }
}

#[async_trait]
impl FacilityRepo for PgFacilityRepo {
    async fn list_buildings(&self) -> DomainResult<Vec<Building>> {
        let rows = sqlx::query_as::<_, BuildingRow>(
            "SELECT building_id, building_name, map_position
               FROM buildings
              ORDER BY building_id ASC",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(rows.into_iter().map(Building::from).collect())
    }

    async fn find_building(&self, building_id: BuildingId) -> DomainResult<Option<Building>> {
        let row = sqlx::query_as::<_, BuildingRow>(
            "SELECT building_id, building_name, map_position
               FROM buildings
              WHERE building_id = $1",
        )
        .bind(building_id.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(row.map(Building::from))
    }

    async fn list_floors(&self, building_id: BuildingId) -> DomainResult<Vec<i32>> {
        let rows: Vec<(i32,)> = sqlx::query_as(
            "SELECT floor_number
               FROM floors
              WHERE building_id = $1
              ORDER BY floor_number ASC",
        )
        .bind(building_id.0)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(rows.into_iter().map(|(n,)| n).collect())
    }

    async fn floor_exists(&self, building_id: BuildingId, floor_number: i32) -> DomainResult<bool> {
        let row: Option<(i32,)> = sqlx::query_as(
            "SELECT 1
               FROM floors
              WHERE building_id = $1 AND floor_number = $2",
        )
        .bind(building_id.0)
        .bind(floor_number)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(row.is_some())
    }

    async fn list_shared_facilities(&self, building_id: BuildingId) -> DomainResult<Vec<Facility>> {
        let rows = sqlx::query_as::<_, FacilityRow>(
            "SELECT facility_id, building_id, floor_number, facility_name, facility_kind
               FROM facilities
              WHERE building_id = $1 AND facility_kind = 2
              ORDER BY floor_number ASC, facility_id ASC",
        )
        .bind(building_id.0)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(rows.into_iter().map(Facility::from).collect())
    }

    async fn list_floor_use_plan_facilities(
        &self,
        building_id: BuildingId,
        floor_number: i32,
    ) -> DomainResult<Vec<Facility>> {
        let rows = sqlx::query_as::<_, FacilityRow>(
            "SELECT facility_id, building_id, floor_number, facility_name, facility_kind
               FROM facilities
              WHERE building_id = $1 AND floor_number = $2 AND facility_kind = 1
              ORDER BY facility_name ASC, facility_id ASC",
        )
        .bind(building_id.0)
        .bind(floor_number)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(rows.into_iter().map(Facility::from).collect())
    }

    async fn list_outdoor_facilities(&self) -> DomainResult<Vec<Facility>> {
        let rows = sqlx::query_as::<_, FacilityRow>(
            "SELECT facility_id, building_id, floor_number, facility_name, facility_kind
               FROM facilities
              WHERE building_id IS NULL
              ORDER BY facility_id ASC",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(rows.into_iter().map(Facility::from).collect())
    }

    async fn find_facility(&self, facility_id: FacilityId) -> DomainResult<Option<Facility>> {
        let row = sqlx::query_as::<_, FacilityRow>(
            "SELECT facility_id, building_id, floor_number, facility_name, facility_kind
               FROM facilities
              WHERE facility_id = $1",
        )
        .bind(facility_id.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(row.map(Facility::from))
    }
}

// === 混雑度状況DM ===================================================================

pub struct PgCongestionStatusRepo {
    pool: PgPool,
}

impl PgCongestionStatusRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct CongestionAggRow {
    facility_id: i64,
    empty_count: i64,
    moderate_count: i64,
    crowded_count: i64,
    my_level: Option<i32>,
}

#[derive(sqlx::FromRow)]
struct AdminCongestionRow {
    facility_id: i64,
    facility_name: String,
    floor_number: Option<i32>,
    user_id: i64,
    display_name: Option<String>,
    level: i32,
    selected_at: DateTime<Utc>,
}

#[async_trait]
impl CongestionStatusRepo for PgCongestionStatusRepo {
    async fn aggregate_recent(
        &self,
        facility_ids: &[FacilityId],
        viewer_id: Option<UserId>,
        since: DateTime<Utc>,
    ) -> DomainResult<Vec<CongestionSummary>> {
        if facility_ids.is_empty() {
            return Ok(vec![]);
        }
        let ids: Vec<i64> = facility_ids.iter().map(|id| id.0).collect();
        let rows = sqlx::query_as::<_, CongestionAggRow>(
            "SELECT cs.facility_id,
                    COUNT(*) FILTER (WHERE cs.level = 1) AS empty_count,
                    COUNT(*) FILTER (WHERE cs.level = 2) AS moderate_count,
                    COUNT(*) FILTER (WHERE cs.level = 3) AS crowded_count,
                    MAX(CASE WHEN cs.user_id = $3 THEN cs.level END) AS my_level
               FROM congestion_statuses cs
              WHERE cs.facility_id = ANY($1)
                AND cs.is_deleted = false
                AND cs.selected_at >= $2
              GROUP BY cs.facility_id",
        )
        .bind(&ids)
        .bind(since)
        .bind(viewer_id.map(|u| u.0))
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;

        let mut by_id: HashMap<FacilityId, CongestionSummary> = HashMap::with_capacity(rows.len());
        for r in rows {
            let my = r.my_level.map(CongestionLevel::try_from).transpose()?;
            let fid = FacilityId(r.facility_id);
            by_id.insert(
                fid,
                CongestionSummary::from_counts(
                    fid,
                    r.empty_count,
                    r.moderate_count,
                    r.crowded_count,
                    my,
                ),
            );
        }

        Ok(facility_ids
            .iter()
            .map(|&fid| {
                by_id
                    .remove(&fid)
                    .unwrap_or_else(|| CongestionSummary::from_counts(fid, 0, 0, 0, None))
            })
            .collect())
    }

    async fn upsert(
        &self,
        facility_id: FacilityId,
        user_id: UserId,
        level: CongestionLevel,
        selected_at: DateTime<Utc>,
    ) -> DomainResult<()> {
        sqlx::query(
            "INSERT INTO congestion_statuses (facility_id, user_id, level, selected_at, is_deleted, deleted_at)
             VALUES ($1, $2, $3, $4, false, NULL)
             ON CONFLICT (facility_id, user_id) DO UPDATE
               SET level = EXCLUDED.level,
                   selected_at = EXCLUDED.selected_at,
                   is_deleted = false,
                   deleted_at = NULL",
        )
        .bind(facility_id.0)
        .bind(user_id.0)
        .bind(level.code())
        .bind(selected_at)
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(())
    }

    async fn list_recent_by_building(
        &self,
        building_id: BuildingId,
        since: DateTime<Utc>,
    ) -> DomainResult<Vec<AdminCongestionPostItem>> {
        let rows = sqlx::query_as::<_, AdminCongestionRow>(
            "SELECT cs.facility_id,
                    f.facility_name,
                    f.floor_number,
                    cs.user_id,
                    p.display_name,
                    cs.level,
                    cs.selected_at
               FROM congestion_statuses cs
               JOIN facilities f ON f.facility_id = cs.facility_id
               LEFT JOIN profiles p ON p.user_id = cs.user_id
              WHERE f.building_id = $1
                AND cs.is_deleted = false
                AND cs.selected_at >= $2
              ORDER BY cs.selected_at DESC, cs.facility_id ASC, cs.user_id ASC",
        )
        .bind(building_id.0)
        .bind(since)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;

        rows.into_iter()
            .map(|r| {
                let level = CongestionLevel::try_from(r.level)?;
                Ok(AdminCongestionPostItem {
                    facility_id: FacilityId(r.facility_id),
                    facility_name: r.facility_name,
                    floor_number: r.floor_number,
                    user_id: UserId(r.user_id),
                    user_display_name: r.display_name,
                    level: level.code(),
                    level_label: level.label().to_string(),
                    selected_at: r.selected_at,
                })
            })
            .collect()
    }

    async fn soft_delete(
        &self,
        facility_id: FacilityId,
        user_id: UserId,
        deleted_at: DateTime<Utc>,
    ) -> DomainResult<bool> {
        let res = sqlx::query(
            "UPDATE congestion_statuses
                SET is_deleted = true, deleted_at = $3
              WHERE facility_id = $1 AND user_id = $2 AND is_deleted = false",
        )
        .bind(facility_id.0)
        .bind(user_id.0)
        .bind(deleted_at)
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(res.rows_affected() > 0)
    }
}

// === 施設利用予定DM =================================================================

pub struct PgFacilityUsePlanRepo {
    pool: PgPool,
}

impl PgFacilityUsePlanRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct UsePlanRow {
    use_plan_id: i64,
    facility_id: i64,
    facility_name: String,
    building_id: Option<i64>,
    floor_number: Option<i32>,
    author_id: i64,
    display_name: Option<String>,
    starts_at: DateTime<Utc>,
    ends_at: DateTime<Utc>,
    comment: String,
    posted_at: DateTime<Utc>,
}

impl UsePlanRow {
    fn into_item(self, viewer_id: Option<UserId>) -> FacilityUsePlanItem {
        let author_id = UserId(self.author_id);
        FacilityUsePlanItem {
            use_plan_id: FacilityUsePlanId(self.use_plan_id),
            facility_id: FacilityId(self.facility_id),
            facility_name: self.facility_name,
            building_id: self.building_id.map(BuildingId),
            floor_number: self.floor_number,
            author_id,
            author_display_name: self.display_name,
            starts_at: self.starts_at,
            ends_at: self.ends_at,
            comment: self.comment,
            posted_at: self.posted_at,
            is_mine: viewer_id == Some(author_id),
        }
    }
}

#[async_trait]
impl FacilityUsePlanRepo for PgFacilityUsePlanRepo {
    async fn list_by_floor(
        &self,
        building_id: BuildingId,
        floor_number: i32,
        viewer_id: UserId,
    ) -> DomainResult<Vec<FacilityUsePlanItem>> {
        let rows = sqlx::query_as::<_, UsePlanRow>(
            "SELECT up.use_plan_id,
                    up.facility_id,
                    f.facility_name,
                    f.building_id,
                    f.floor_number,
                    up.author_id,
                    p.display_name,
                    up.starts_at,
                    up.ends_at,
                    up.comment,
                    up.posted_at
               FROM facility_use_plans up
               JOIN facilities f ON f.facility_id = up.facility_id
               LEFT JOIN profiles p ON p.user_id = up.author_id
              WHERE up.is_deleted = false
                AND f.building_id = $1
                AND f.floor_number = $2
              ORDER BY up.starts_at ASC, up.use_plan_id ASC",
        )
        .bind(building_id.0)
        .bind(floor_number)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(rows.into_iter().map(|r| r.into_item(Some(viewer_id))).collect())
    }

    async fn list_outdoor(&self, viewer_id: UserId) -> DomainResult<Vec<FacilityUsePlanItem>> {
        let rows = sqlx::query_as::<_, UsePlanRow>(
            "SELECT up.use_plan_id,
                    up.facility_id,
                    f.facility_name,
                    f.building_id,
                    f.floor_number,
                    up.author_id,
                    p.display_name,
                    up.starts_at,
                    up.ends_at,
                    up.comment,
                    up.posted_at
               FROM facility_use_plans up
               JOIN facilities f ON f.facility_id = up.facility_id
               LEFT JOIN profiles p ON p.user_id = up.author_id
              WHERE up.is_deleted = false
                AND f.building_id IS NULL
              ORDER BY up.starts_at ASC, up.use_plan_id ASC",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(rows.into_iter().map(|r| r.into_item(Some(viewer_id))).collect())
    }

    async fn create(
        &self,
        plan: &NewFacilityUsePlan,
        posted_at: DateTime<Utc>,
    ) -> DomainResult<FacilityUsePlanItem> {
        let row = sqlx::query_as::<_, UsePlanRow>(
            "WITH inserted AS (
                 INSERT INTO facility_use_plans (author_id, facility_id, starts_at, ends_at, comment, posted_at)
                 VALUES ($1, $2, $3, $4, $5, $6)
                 RETURNING use_plan_id, author_id, facility_id, starts_at, ends_at, comment, posted_at
             )
             SELECT i.use_plan_id,
                    i.facility_id,
                    f.facility_name,
                    f.building_id,
                    f.floor_number,
                    i.author_id,
                    p.display_name,
                    i.starts_at,
                    i.ends_at,
                    i.comment,
                    i.posted_at
               FROM inserted i
               JOIN facilities f ON f.facility_id = i.facility_id
               LEFT JOIN profiles p ON p.user_id = i.author_id",
        )
        .bind(plan.author_id.0)
        .bind(plan.facility_id.0)
        .bind(plan.starts_at)
        .bind(plan.ends_at)
        .bind(&plan.comment)
        .bind(posted_at)
        .fetch_one(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(row.into_item(Some(plan.author_id)))
    }

    async fn list_by_building(
        &self,
        building_id: BuildingId,
    ) -> DomainResult<Vec<FacilityUsePlanItem>> {
        let rows = sqlx::query_as::<_, UsePlanRow>(
            "SELECT up.use_plan_id,
                    up.facility_id,
                    f.facility_name,
                    f.building_id,
                    f.floor_number,
                    up.author_id,
                    p.display_name,
                    up.starts_at,
                    up.ends_at,
                    up.comment,
                    up.posted_at
               FROM facility_use_plans up
               JOIN facilities f ON f.facility_id = up.facility_id
               LEFT JOIN profiles p ON p.user_id = up.author_id
              WHERE up.is_deleted = false
                AND f.building_id = $1
              ORDER BY up.posted_at DESC, up.use_plan_id DESC",
        )
        .bind(building_id.0)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(rows.into_iter().map(|r| r.into_item(None)).collect())
    }

    async fn list_outdoor_for_admin(&self) -> DomainResult<Vec<FacilityUsePlanItem>> {
        let rows = sqlx::query_as::<_, UsePlanRow>(
            "SELECT up.use_plan_id,
                    up.facility_id,
                    f.facility_name,
                    f.building_id,
                    f.floor_number,
                    up.author_id,
                    p.display_name,
                    up.starts_at,
                    up.ends_at,
                    up.comment,
                    up.posted_at
               FROM facility_use_plans up
               JOIN facilities f ON f.facility_id = up.facility_id
               LEFT JOIN profiles p ON p.user_id = up.author_id
              WHERE up.is_deleted = false
                AND f.building_id IS NULL
              ORDER BY up.posted_at DESC, up.use_plan_id DESC",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(rows.into_iter().map(|r| r.into_item(None)).collect())
    }

    async fn count_recent_by_building(
        &self,
        building_id: BuildingId,
        since: DateTime<Utc>,
    ) -> DomainResult<i64> {
        let (count,): (i64,) = sqlx::query_as(
            "SELECT COUNT(*)
               FROM facility_use_plans up
               JOIN facilities f ON f.facility_id = up.facility_id
              WHERE up.is_deleted = false
                AND f.building_id = $1
                AND up.posted_at >= $2",
        )
        .bind(building_id.0)
        .bind(since)
        .fetch_one(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(count)
    }

    async fn count_recent_outdoor(&self, since: DateTime<Utc>) -> DomainResult<i64> {
        let (count,): (i64,) = sqlx::query_as(
            "SELECT COUNT(*)
               FROM facility_use_plans up
               JOIN facilities f ON f.facility_id = up.facility_id
              WHERE up.is_deleted = false
                AND f.building_id IS NULL
                AND up.posted_at >= $1",
        )
        .bind(since)
        .fetch_one(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(count)
    }

    async fn find_active(
        &self,
        use_plan_id: FacilityUsePlanId,
    ) -> DomainResult<Option<FacilityUsePlanItem>> {
        let row = sqlx::query_as::<_, UsePlanRow>(
            "SELECT up.use_plan_id,
                    up.facility_id,
                    f.facility_name,
                    f.building_id,
                    f.floor_number,
                    up.author_id,
                    p.display_name,
                    up.starts_at,
                    up.ends_at,
                    up.comment,
                    up.posted_at
               FROM facility_use_plans up
               JOIN facilities f ON f.facility_id = up.facility_id
               LEFT JOIN profiles p ON p.user_id = up.author_id
              WHERE up.use_plan_id = $1
                AND up.is_deleted = false",
        )
        .bind(use_plan_id.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(row.map(|r| r.into_item(None)))
    }

    async fn soft_delete(
        &self,
        use_plan_id: FacilityUsePlanId,
        deleted_at: DateTime<Utc>,
    ) -> DomainResult<bool> {
        let res = sqlx::query(
            "UPDATE facility_use_plans
                SET is_deleted = true, deleted_at = $2
              WHERE use_plan_id = $1 AND is_deleted = false",
        )
        .bind(use_plan_id.0)
        .bind(deleted_at)
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(res.rows_affected() > 0)
    }
}

// === sd13 用イベントDM(読み取り専用) =================================================

pub struct PgFacilityEventRepo {
    pool: PgPool,
}

impl PgFacilityEventRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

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

#[async_trait]
impl FacilityEventRepo for PgFacilityEventRepo {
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
}
