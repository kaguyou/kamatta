//! sd37 学内マップ（施設状況）画面ctl(`docs/references/seqdiag/sd37-学内マップ-施設状況-画面.md`・`ctl-admin.puml` C40)。
use std::collections::HashMap;
use std::sync::Arc;

use chrono::{DateTime, TimeDelta, Utc};

use crate::app::campus_map::CONGESTION_WINDOW_MINUTES;
use crate::domain::admin_operation_log::{AdminOperation, AdminOperationLogRepo};
use crate::domain::auto_login_token::AdminId;
use crate::domain::clock::Clock;
use crate::domain::error::{DomainError, DomainResult};
use crate::domain::facility::{
    AdminBuildingFacilityStatus, AdminDeleteFacilityPostOutcome, AdminOutdoorFacilityStatus,
    Building, BuildingId, CongestionStatusRepo, CongestionSummary, FacilityId, FacilityRepo,
    FacilityUsePlanId, FacilityUsePlanRepo, SharedFacilityWithCongestion,
};
use crate::domain::user::UserId;

/// 直近 1 時間の利用予定投稿数の集計ウィンドウ(sd37-15・35)。
pub const RECENT_USE_PLAN_WINDOW_HOURS: i64 = 1;

#[derive(Clone)]
pub struct AdminFacilitiesDeps {
    pub facilities: Arc<dyn FacilityRepo>,
    pub congestion: Arc<dyn CongestionStatusRepo>,
    pub use_plans: Arc<dyn FacilityUsePlanRepo>,
    pub admin_operation_logs: Arc<dyn AdminOperationLogRepo>,
    pub clock: Arc<dyn Clock>,
}

/// sd37-2〜5: 建物一覧・位置を取得する。
pub async fn list_buildings(deps: &AdminFacilitiesDeps) -> DomainResult<Vec<Building>> {
    deps.facilities.list_buildings().await
}

async fn aggregate_building_shared(
    deps: &AdminFacilitiesDeps,
    building_id: BuildingId,
    now: DateTime<Utc>,
) -> DomainResult<Vec<SharedFacilityWithCongestion>> {
    let shared = deps.facilities.list_shared_facilities(building_id).await?;
    let shared_ids: Vec<FacilityId> = shared.iter().map(|f| f.facility_id).collect();
    let since = now - TimeDelta::minutes(CONGESTION_WINDOW_MINUTES);
    let summaries = deps.congestion.aggregate_recent(&shared_ids, None, since).await?;
    let mut summary_map: HashMap<FacilityId, CongestionSummary> =
        summaries.into_iter().map(|s| (s.facility_id, s)).collect();

    Ok(shared
        .into_iter()
        .map(|f| {
            let congestion = summary_map
                .remove(&f.facility_id)
                .unwrap_or_else(|| CongestionSummary::from_counts(f.facility_id, 0, 0, 0, None));
            SharedFacilityWithCongestion {
                facility_id: f.facility_id,
                facility_name: f.facility_name,
                floor_number: f.floor_number,
                congestion,
            }
        })
        .collect())
}

/// sd37-8〜18: 建物の施設状況(共有施設の混雑集計・直近 15 分の混雑投稿・利用予定・直近 1 時間の投稿数)を取得する。
pub async fn get_building_status(
    deps: &AdminFacilitiesDeps,
    building_id: BuildingId,
) -> DomainResult<AdminBuildingFacilityStatus> {
    let building =
        deps.facilities.find_building(building_id).await?.ok_or(DomainError::NotFound)?;
    let now = deps.clock.now();
    // sd37-9〜14: 共有施設と直近 15 分の選択を集計する
    let shared_facilities = aggregate_building_shared(deps, building_id, now).await?;
    let congestion_since = now - TimeDelta::minutes(CONGESTION_WINDOW_MINUTES);
    let congestion_posts =
        deps.congestion.list_recent_by_building(building_id, congestion_since).await?;

    // sd37-15〜17: 施設利用予定と直近 1 時間の投稿数を取得する
    let use_plans = deps.use_plans.list_by_building(building_id).await?;
    let use_plan_since = now - TimeDelta::hours(RECENT_USE_PLAN_WINDOW_HOURS);
    let recent_use_plan_count_1h =
        deps.use_plans.count_recent_by_building(building_id, use_plan_since).await?;

    Ok(AdminBuildingFacilityStatus {
        building,
        shared_facilities,
        congestion_posts,
        use_plans,
        recent_use_plan_count_1h,
    })
}

/// C40(sd37・product-specs/施設.md #85): 屋外の施設状況を取得する。
pub async fn get_outdoor_status(
    deps: &AdminFacilitiesDeps,
) -> DomainResult<AdminOutdoorFacilityStatus> {
    let now = deps.clock.now();
    let facilities = deps.facilities.list_outdoor_facilities().await?;
    let use_plans = deps.use_plans.list_outdoor_for_admin().await?;
    let use_plan_since = now - TimeDelta::hours(RECENT_USE_PLAN_WINDOW_HOURS);
    let recent_use_plan_count_1h = deps.use_plans.count_recent_outdoor(use_plan_since).await?;

    Ok(AdminOutdoorFacilityStatus { facilities, use_plans, recent_use_plan_count_1h })
}

/// sd37-22〜38(混雑状況の削除): 論理削除 + 管理者操作ログ(種別 13) + 再集計・再カウント。
pub async fn delete_congestion_status(
    deps: &AdminFacilitiesDeps,
    admin_id: AdminId,
    facility_id: FacilityId,
    target_user_id: UserId,
) -> DomainResult<AdminDeleteFacilityPostOutcome> {
    let facility =
        deps.facilities.find_facility(facility_id).await?.ok_or(DomainError::NotFound)?;
    let now = deps.clock.now();

    // sd37-23〜25: 混雑度状況の投稿を論理削除する
    let deleted = deps.congestion.soft_delete(facility_id, target_user_id, now).await?;
    if !deleted {
        return Err(DomainError::NotFound);
    }

    // sd37-29〜31・admin-operation-log-targets.md 種別 13(対象=ユーザーID、施設ID は詳細に記録)
    let detail = format!("facility_id={}", facility_id.0);
    deps.admin_operation_logs
        .record(
            admin_id,
            AdminOperation::DeleteCongestionStatus,
            target_user_id.0,
            Some(&detail),
            now,
        )
        .await?;

    // sd37-32〜37: 直近 15 分の再集計・直近 1 時間の投稿数を数え直す
    let use_plan_since = now - TimeDelta::hours(RECENT_USE_PLAN_WINDOW_HOURS);
    let (shared_facilities, recent_use_plan_count_1h) = match facility.building_id {
        Some(bid) => (
            aggregate_building_shared(deps, bid, now).await?,
            deps.use_plans.count_recent_by_building(bid, use_plan_since).await?,
        ),
        None => (vec![], deps.use_plans.count_recent_outdoor(use_plan_since).await?),
    };

    Ok(AdminDeleteFacilityPostOutcome {
        deleted_kind: "congestion",
        shared_facilities,
        recent_use_plan_count_1h,
    })
}

/// sd37-22〜38(施設利用予定の削除): 論理削除 + 管理者操作ログ(種別 12) + 再集計・再カウント。
pub async fn delete_use_plan(
    deps: &AdminFacilitiesDeps,
    admin_id: AdminId,
    use_plan_id: FacilityUsePlanId,
) -> DomainResult<AdminDeleteFacilityPostOutcome> {
    let existing = deps.use_plans.find_active(use_plan_id).await?.ok_or(DomainError::NotFound)?;
    let now = deps.clock.now();

    // sd37-26〜28: 施設利用予定の投稿を論理削除する
    let deleted = deps.use_plans.soft_delete(use_plan_id, now).await?;
    if !deleted {
        return Err(DomainError::NotFound);
    }

    // sd37-29〜31・admin-operation-log-targets.md 種別 12(対象=施設利用予定ID)
    deps.admin_operation_logs
        .record(admin_id, AdminOperation::DeleteFacilityUsePlan, use_plan_id.0, None, now)
        .await?;

    // sd37-32〜37: 直近 15 分の再集計・直近 1 時間の投稿数を数え直す
    let use_plan_since = now - TimeDelta::hours(RECENT_USE_PLAN_WINDOW_HOURS);
    let (shared_facilities, recent_use_plan_count_1h) = match existing.building_id {
        Some(bid) => (
            aggregate_building_shared(deps, bid, now).await?,
            deps.use_plans.count_recent_by_building(bid, use_plan_since).await?,
        ),
        None => (vec![], deps.use_plans.count_recent_outdoor(use_plan_since).await?),
    };

    Ok(AdminDeleteFacilityPostOutcome {
        deleted_kind: "use_plan",
        shared_facilities,
        recent_use_plan_count_1h,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    use async_trait::async_trait;
    use chrono::TimeZone;

    use crate::domain::admin_operation_log::AdminOperationLogEntry;
    use crate::domain::facility::{
        AdminCongestionPostItem, CongestionLevel, Facility, FacilityUsePlanItem, NewFacilityUsePlan,
    };

    struct FixedClock(DateTime<Utc>);
    impl Clock for FixedClock {
        fn now(&self) -> DateTime<Utc> {
            self.0
        }
    }

    #[derive(Default)]
    struct FakeStore {
        buildings: Vec<Building>,
        facilities: Vec<Facility>,
        congestion: Vec<(FacilityId, UserId, CongestionLevel, DateTime<Utc>, bool)>,
        use_plans: Vec<(FacilityUsePlanItem, bool)>,
        admin_logs: Vec<(AdminId, AdminOperation, i64, Option<String>)>,
    }

    #[derive(Clone)]
    struct FakeRepos(Arc<Mutex<FakeStore>>);

    #[async_trait]
    impl FacilityRepo for FakeRepos {
        async fn list_buildings(&self) -> DomainResult<Vec<Building>> {
            Ok(self.0.lock().expect("lock").buildings.clone())
        }
        async fn find_building(&self, building_id: BuildingId) -> DomainResult<Option<Building>> {
            Ok(self
                .0
                .lock()
                .expect("lock")
                .buildings
                .iter()
                .find(|b| b.building_id == building_id)
                .cloned())
        }
        async fn list_floors(&self, _building_id: BuildingId) -> DomainResult<Vec<i32>> {
            Ok(vec![])
        }
        async fn floor_exists(
            &self,
            _building_id: BuildingId,
            _floor_number: i32,
        ) -> DomainResult<bool> {
            Ok(false)
        }
        async fn list_shared_facilities(
            &self,
            building_id: BuildingId,
        ) -> DomainResult<Vec<Facility>> {
            Ok(self
                .0
                .lock()
                .expect("lock")
                .facilities
                .iter()
                .filter(|f| f.building_id == Some(building_id) && f.facility_kind == 2)
                .cloned()
                .collect())
        }
        async fn list_floor_use_plan_facilities(
            &self,
            _building_id: BuildingId,
            _floor_number: i32,
        ) -> DomainResult<Vec<Facility>> {
            Ok(vec![])
        }
        async fn list_outdoor_facilities(&self) -> DomainResult<Vec<Facility>> {
            Ok(self
                .0
                .lock()
                .expect("lock")
                .facilities
                .iter()
                .filter(|f| f.building_id.is_none())
                .cloned()
                .collect())
        }
        async fn find_facility(&self, facility_id: FacilityId) -> DomainResult<Option<Facility>> {
            Ok(self
                .0
                .lock()
                .expect("lock")
                .facilities
                .iter()
                .find(|f| f.facility_id == facility_id)
                .cloned())
        }
    }

    #[async_trait]
    impl CongestionStatusRepo for FakeRepos {
        async fn aggregate_recent(
            &self,
            facility_ids: &[FacilityId],
            _viewer_id: Option<UserId>,
            since: DateTime<Utc>,
        ) -> DomainResult<Vec<CongestionSummary>> {
            let s = self.0.lock().expect("lock");
            Ok(facility_ids
                .iter()
                .map(|&fid| {
                    let active: Vec<_> = s
                        .congestion
                        .iter()
                        .filter(|(f, _, _, at, del)| *f == fid && !*del && *at >= since)
                        .collect();
                    let e = active.iter().filter(|x| x.2 == CongestionLevel::Empty).count() as i64;
                    let m =
                        active.iter().filter(|x| x.2 == CongestionLevel::Moderate).count() as i64;
                    let c =
                        active.iter().filter(|x| x.2 == CongestionLevel::Crowded).count() as i64;
                    CongestionSummary::from_counts(fid, e, m, c, None)
                })
                .collect())
        }
        async fn upsert(
            &self,
            _facility_id: FacilityId,
            _user_id: UserId,
            _level: CongestionLevel,
            _selected_at: DateTime<Utc>,
        ) -> DomainResult<()> {
            unreachable!()
        }
        async fn list_recent_by_building(
            &self,
            building_id: BuildingId,
            since: DateTime<Utc>,
        ) -> DomainResult<Vec<AdminCongestionPostItem>> {
            let s = self.0.lock().expect("lock");
            let mut out = vec![];
            for (fid, uid, level, at, del) in &s.congestion {
                if *del || *at < since {
                    continue;
                }
                if let Some(fac) = s.facilities.iter().find(|f| f.facility_id == *fid)
                    && fac.building_id == Some(building_id)
                {
                    out.push(AdminCongestionPostItem {
                        facility_id: *fid,
                        facility_name: fac.facility_name.clone(),
                        floor_number: fac.floor_number,
                        user_id: *uid,
                        user_display_name: Some("学生".into()),
                        level: level.code(),
                        level_label: level.label().into(),
                        selected_at: *at,
                    });
                }
            }
            Ok(out)
        }
        async fn soft_delete(
            &self,
            facility_id: FacilityId,
            user_id: UserId,
            _deleted_at: DateTime<Utc>,
        ) -> DomainResult<bool> {
            let mut s = self.0.lock().expect("lock");
            if let Some(row) = s
                .congestion
                .iter_mut()
                .find(|(f, u, _, _, del)| *f == facility_id && *u == user_id && !*del)
            {
                row.4 = true;
                return Ok(true);
            }
            Ok(false)
        }
    }

    #[async_trait]
    impl FacilityUsePlanRepo for FakeRepos {
        async fn list_by_floor(
            &self,
            _building_id: BuildingId,
            _floor_number: i32,
            _viewer_id: UserId,
        ) -> DomainResult<Vec<FacilityUsePlanItem>> {
            Ok(vec![])
        }
        async fn list_outdoor(&self, _viewer_id: UserId) -> DomainResult<Vec<FacilityUsePlanItem>> {
            Ok(vec![])
        }
        async fn create(
            &self,
            _plan: &NewFacilityUsePlan,
            _posted_at: DateTime<Utc>,
        ) -> DomainResult<FacilityUsePlanItem> {
            unreachable!()
        }
        async fn list_by_building(
            &self,
            building_id: BuildingId,
        ) -> DomainResult<Vec<FacilityUsePlanItem>> {
            Ok(self
                .0
                .lock()
                .expect("lock")
                .use_plans
                .iter()
                .filter(|(p, del)| !*del && p.building_id == Some(building_id))
                .map(|(p, _)| p.clone())
                .collect())
        }
        async fn list_outdoor_for_admin(&self) -> DomainResult<Vec<FacilityUsePlanItem>> {
            Ok(self
                .0
                .lock()
                .expect("lock")
                .use_plans
                .iter()
                .filter(|(p, del)| !*del && p.building_id.is_none())
                .map(|(p, _)| p.clone())
                .collect())
        }
        async fn count_recent_by_building(
            &self,
            building_id: BuildingId,
            since: DateTime<Utc>,
        ) -> DomainResult<i64> {
            Ok(self
                .0
                .lock()
                .expect("lock")
                .use_plans
                .iter()
                .filter(|(p, del)| {
                    !*del && p.building_id == Some(building_id) && p.posted_at >= since
                })
                .count() as i64)
        }
        async fn count_recent_outdoor(&self, since: DateTime<Utc>) -> DomainResult<i64> {
            Ok(self
                .0
                .lock()
                .expect("lock")
                .use_plans
                .iter()
                .filter(|(p, del)| !*del && p.building_id.is_none() && p.posted_at >= since)
                .count() as i64)
        }
        async fn find_active(
            &self,
            use_plan_id: FacilityUsePlanId,
        ) -> DomainResult<Option<FacilityUsePlanItem>> {
            Ok(self
                .0
                .lock()
                .expect("lock")
                .use_plans
                .iter()
                .find(|(p, del)| !*del && p.use_plan_id == use_plan_id)
                .map(|(p, _)| p.clone()))
        }
        async fn soft_delete(
            &self,
            use_plan_id: FacilityUsePlanId,
            _deleted_at: DateTime<Utc>,
        ) -> DomainResult<bool> {
            let mut s = self.0.lock().expect("lock");
            if let Some(row) =
                s.use_plans.iter_mut().find(|(p, del)| !*del && p.use_plan_id == use_plan_id)
            {
                row.1 = true;
                return Ok(true);
            }
            Ok(false)
        }
    }

    #[async_trait]
    impl AdminOperationLogRepo for FakeRepos {
        async fn record(
            &self,
            admin_id: AdminId,
            operation: AdminOperation,
            target_id: i64,
            detail: Option<&str>,
            _logged_at: DateTime<Utc>,
        ) -> DomainResult<()> {
            self.0.lock().expect("lock").admin_logs.push((
                admin_id,
                operation,
                target_id,
                detail.map(String::from),
            ));
            Ok(())
        }
        async fn list_recent(
            &self,
            _limit: i64,
            _offset: i64,
        ) -> DomainResult<Vec<AdminOperationLogEntry>> {
            Ok(vec![])
        }
    }

    fn setup() -> (AdminFacilitiesDeps, Arc<Mutex<FakeStore>>, DateTime<Utc>) {
        let now = Utc.with_ymd_and_hms(2026, 12, 17, 12, 0, 0).single().expect("valid");
        let store = Arc::new(Mutex::new(FakeStore {
            buildings: vec![Building {
                building_id: BuildingId(1),
                building_name: "3号館".into(),
                map_position: "x:65,y:55".into(),
            }],
            facilities: vec![
                Facility {
                    facility_id: FacilityId(10),
                    building_id: Some(BuildingId(1)),
                    floor_number: Some(4),
                    facility_name: "図書館".into(),
                    facility_kind: 2,
                },
                Facility {
                    facility_id: FacilityId(11),
                    building_id: Some(BuildingId(1)),
                    floor_number: Some(3),
                    facility_name: "305".into(),
                    facility_kind: 1,
                },
                Facility {
                    facility_id: FacilityId(30),
                    building_id: None,
                    floor_number: None,
                    facility_name: "中央広場".into(),
                    facility_kind: 1,
                },
            ],
            congestion: vec![(
                FacilityId(10),
                UserId(42),
                CongestionLevel::Crowded,
                now - TimeDelta::minutes(3),
                false,
            )],
            use_plans: vec![
                (
                    FacilityUsePlanItem {
                        use_plan_id: FacilityUsePlanId(100),
                        facility_id: FacilityId(11),
                        facility_name: "305".into(),
                        building_id: Some(BuildingId(1)),
                        floor_number: Some(3),
                        author_id: UserId(42),
                        author_display_name: Some("学生".into()),
                        starts_at: now + TimeDelta::hours(1),
                        ends_at: now + TimeDelta::hours(2),
                        comment: "勉強会".into(),
                        posted_at: now - TimeDelta::minutes(10),
                        is_mine: false,
                    },
                    false,
                ),
                (
                    FacilityUsePlanItem {
                        use_plan_id: FacilityUsePlanId(101),
                        facility_id: FacilityId(30),
                        facility_name: "中央広場".into(),
                        building_id: None,
                        floor_number: None,
                        author_id: UserId(42),
                        author_display_name: Some("学生".into()),
                        starts_at: now + TimeDelta::hours(1),
                        ends_at: now + TimeDelta::hours(2),
                        comment: "ランチ".into(),
                        posted_at: now - TimeDelta::minutes(5),
                        is_mine: false,
                    },
                    false,
                ),
            ],
            admin_logs: vec![],
        }));
        let repos = FakeRepos(store.clone());
        let deps = AdminFacilitiesDeps {
            facilities: Arc::new(repos.clone()),
            congestion: Arc::new(repos.clone()),
            use_plans: Arc::new(repos.clone()),
            admin_operation_logs: Arc::new(repos),
            clock: Arc::new(FixedClock(now)),
        };
        (deps, store, now)
    }

    #[tokio::test]
    async fn 建物と屋外の施設状況が取得できる() {
        let (deps, _, _) = setup();
        let status = get_building_status(&deps, BuildingId(1)).await.expect("status");
        assert_eq!(status.shared_facilities.len(), 1);
        assert_eq!(status.shared_facilities[0].congestion.current_level, Some(3));
        assert_eq!(status.congestion_posts.len(), 1);
        assert_eq!(status.use_plans.len(), 1);
        assert_eq!(status.recent_use_plan_count_1h, 1);

        let outdoor = get_outdoor_status(&deps).await.expect("outdoor");
        assert_eq!(outdoor.facilities.len(), 1);
        assert_eq!(outdoor.use_plans.len(), 1);
        assert_eq!(outdoor.recent_use_plan_count_1h, 1);

        assert!(matches!(
            get_building_status(&deps, BuildingId(999)).await.expect_err("404"),
            DomainError::NotFound
        ));
    }

    #[tokio::test]
    async fn 混雑度の削除は種別13の管理者操作ログを残し再集計を返す() {
        let (deps, store, _) = setup();
        let out = delete_congestion_status(&deps, AdminId(5), FacilityId(10), UserId(42))
            .await
            .expect("deleted");
        assert_eq!(out.deleted_kind, "congestion");
        assert_eq!(out.shared_facilities[0].congestion.current_level, None);
        assert_eq!(out.shared_facilities[0].congestion.total_votes, 0);
        assert_eq!(out.recent_use_plan_count_1h, 1);

        {
            let logs = &store.lock().expect("lock").admin_logs;
            assert_eq!(
                logs[0],
                (
                    AdminId(5),
                    AdminOperation::DeleteCongestionStatus,
                    42,
                    Some("facility_id=10".into()),
                )
            );
        }

        // 二重削除は 404
        assert!(matches!(
            delete_congestion_status(&deps, AdminId(5), FacilityId(10), UserId(42))
                .await
                .expect_err("404"),
            DomainError::NotFound
        ));
    }

    #[tokio::test]
    async fn 施設利用予定の削除は種別12の管理者操作ログを残し投稿数を数え直す() {
        let (deps, store, _) = setup();
        let out = delete_use_plan(&deps, AdminId(5), FacilityUsePlanId(100))
            .await
            .expect("deleted indoor");
        assert_eq!(out.deleted_kind, "use_plan");
        assert_eq!(out.recent_use_plan_count_1h, 0);
        assert_eq!(out.shared_facilities.len(), 1);

        let out_outdoor = delete_use_plan(&deps, AdminId(5), FacilityUsePlanId(101))
            .await
            .expect("deleted outdoor");
        assert_eq!(out_outdoor.recent_use_plan_count_1h, 0);
        assert!(out_outdoor.shared_facilities.is_empty());

        {
            let logs = &store.lock().expect("lock").admin_logs;
            assert_eq!(logs[0], (AdminId(5), AdminOperation::DeleteFacilityUsePlan, 100, None));
            assert_eq!(logs[1], (AdminId(5), AdminOperation::DeleteFacilityUsePlan, 101, None));
        }

        assert!(matches!(
            delete_use_plan(&deps, AdminId(5), FacilityUsePlanId(100)).await.expect_err("404"),
            DomainError::NotFound
        ));
    }
}
