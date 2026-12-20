//! sd13 学内マップ画面ctl(`docs/references/seqdiag/sd13-学内マップ画面.md`)。
use std::collections::HashMap;
use std::sync::Arc;

use chrono::TimeDelta;

use crate::domain::clock::Clock;
use crate::domain::error::{DomainError, DomainResult};
use crate::domain::event::EventQueryRepo;
use crate::domain::facility::{
    Building, BuildingId, BuildingInfo, CONGESTION_WINDOW_MINUTES, CongestionLevel,
    CongestionStatusRepo, CongestionSummary, FacilityId, FacilityKind, FacilityRepo,
    FacilityUsePlanRepo, FloorScheduleResponse, SharedFacilityWithCongestion,
};
use crate::domain::user::UserId;
use crate::domain::user_operation_log::{UserOperation, UserOperationLogRepo};

#[derive(Clone)]
pub struct CampusMapDeps {
    pub facilities: Arc<dyn FacilityRepo>,
    pub congestion: Arc<dyn CongestionStatusRepo>,
    pub use_plans: Arc<dyn FacilityUsePlanRepo>,
    pub events: Arc<dyn EventQueryRepo>,
    pub user_operation_logs: Arc<dyn UserOperationLogRepo>,
    pub clock: Arc<dyn Clock>,
}

/// sd13-2〜5: 主要施設(建物一覧・位置)を取得する。
pub async fn list_buildings(deps: &CampusMapDeps) -> DomainResult<Vec<Building>> {
    deps.facilities.list_buildings().await
}

/// sd13-8〜14: 建物の情報(階一覧・共有施設一覧・直近 15 分の混雑状況と自分の選択)を取得する。
pub async fn get_building_info(
    deps: &CampusMapDeps,
    viewer_id: UserId,
    building_id: BuildingId,
) -> DomainResult<BuildingInfo> {
    let building =
        deps.facilities.find_building(building_id).await?.ok_or(DomainError::NotFound)?;
    // sd13-9〜11: 階と共有施設を取得する(建物ID)
    let floors = deps.facilities.list_floors(building_id).await?;
    let shared = deps.facilities.list_shared_facilities(building_id).await?;
    let shared_ids: Vec<FacilityId> = shared.iter().map(|f| f.facility_id).collect();

    // sd13-12〜14: 直近 15 分の選択を集計する
    let since = deps.clock.now() - TimeDelta::minutes(CONGESTION_WINDOW_MINUTES);
    let summaries = deps.congestion.aggregate_recent(&shared_ids, Some(viewer_id), since).await?;
    let mut summary_map: HashMap<FacilityId, CongestionSummary> =
        summaries.into_iter().map(|s| (s.facility_id, s)).collect();

    let shared_facilities = shared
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
        .collect();

    Ok(BuildingInfo { building, floors, shared_facilities })
}

/// sd13-17〜26: 共有施設の混雑状況の選択を切り替える(上書き・ログ記録・直近 15 分の再集計)。
pub async fn select_congestion(
    deps: &CampusMapDeps,
    user_id: UserId,
    facility_id: FacilityId,
    level_code: i32,
) -> DomainResult<CongestionSummary> {
    let level = CongestionLevel::try_from(level_code)?;
    let facility =
        deps.facilities.find_facility(facility_id).await?.ok_or(DomainError::NotFound)?;
    if facility.kind()? != FacilityKind::Shared {
        return Err(DomainError::Invalid("混雑状況を選択できるのは共有施設のみ".to_string()));
    }

    let now = deps.clock.now();
    // sd13-18〜20・ADR-0012・ADR-0043: 自分の選択を上書きする(削除フラグも外す)
    deps.congestion.upsert(facility_id, user_id, level, now).await?;

    // sd13-21〜23: 混雑状況の選択をユーザー操作ログに記録する
    let detail = format!("facility_id={},level={}", facility_id.0, level.code());
    deps.user_operation_logs
        .record(user_id, UserOperation::SelectCongestion, Some(&detail), now)
        .await?;

    // sd13-24〜26: 直近 15 分の選択を集計し直す
    let since = now - TimeDelta::minutes(CONGESTION_WINDOW_MINUTES);
    let summaries = deps.congestion.aggregate_recent(&[facility_id], Some(user_id), since).await?;
    Ok(summaries
        .into_iter()
        .next()
        .unwrap_or_else(|| CongestionSummary::from_counts(facility_id, 0, 0, 0, Some(level))))
}

/// sd13-29〜35: その階のイベント・施設利用予定を取得する。
pub async fn get_floor_schedules(
    deps: &CampusMapDeps,
    viewer_id: UserId,
    building_id: BuildingId,
    floor_number: i32,
) -> DomainResult<FloorScheduleResponse> {
    if !deps.facilities.floor_exists(building_id, floor_number).await? {
        return Err(DomainError::NotFound);
    }
    let now = deps.clock.now();
    // sd13-30〜32: その階のイベントを取得する
    let events =
        deps.events.list_visible_by_floor(building_id, floor_number, viewer_id, now).await?;
    // sd13-33〜35: その階の施設利用予定を取得する
    let use_plans = deps.use_plans.list_by_floor(building_id, floor_number, viewer_id).await?;
    Ok(FloorScheduleResponse { events, use_plans })
}

/// C13(sd13・product-specs/施設.md): 屋外のイベント・施設利用予定を取得する。
pub async fn get_outdoor_schedules(
    deps: &CampusMapDeps,
    viewer_id: UserId,
) -> DomainResult<FloorScheduleResponse> {
    let now = deps.clock.now();
    let events = deps.events.list_visible_outdoor(viewer_id, now).await?;
    let use_plans = deps.use_plans.list_outdoor(viewer_id).await?;
    Ok(FloorScheduleResponse { events, use_plans })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    use async_trait::async_trait;
    use chrono::{DateTime, TimeZone, Utc};

    use crate::domain::facility::{
        AdminCongestionPostItem, Facility, FacilityUsePlanId, FacilityUsePlanItem, FloorEventItem,
        NewFacilityUsePlan,
    };
    use crate::domain::user_operation_log::UserOperationLogEntry;

    struct FixedClock(DateTime<Utc>);
    impl Clock for FixedClock {
        fn now(&self) -> DateTime<Utc> {
            self.0
        }
    }

    #[derive(Default)]
    struct FakeStore {
        buildings: Vec<Building>,
        floors: Vec<(BuildingId, i32)>,
        facilities: Vec<Facility>,
        congestion: Vec<(FacilityId, UserId, CongestionLevel, DateTime<Utc>, bool)>,
        events: Vec<FloorEventItem>,
        use_plans: Vec<FacilityUsePlanItem>,
        logs: Vec<(UserId, UserOperation, Option<String>)>,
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
        async fn list_floors(&self, building_id: BuildingId) -> DomainResult<Vec<i32>> {
            let mut fs: Vec<i32> = self
                .0
                .lock()
                .expect("lock")
                .floors
                .iter()
                .filter(|(b, _)| *b == building_id)
                .map(|(_, f)| *f)
                .collect();
            fs.sort_unstable();
            Ok(fs)
        }
        async fn floor_exists(
            &self,
            building_id: BuildingId,
            floor_number: i32,
        ) -> DomainResult<bool> {
            Ok(self.0.lock().expect("lock").floors.contains(&(building_id, floor_number)))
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
            building_id: BuildingId,
            floor_number: i32,
        ) -> DomainResult<Vec<Facility>> {
            Ok(self
                .0
                .lock()
                .expect("lock")
                .facilities
                .iter()
                .filter(|f| {
                    f.building_id == Some(building_id)
                        && f.floor_number == Some(floor_number)
                        && f.facility_kind == 1
                })
                .cloned()
                .collect())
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
            viewer_id: Option<UserId>,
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
                    let empty =
                        active.iter().filter(|x| x.2 == CongestionLevel::Empty).count() as i64;
                    let moderate =
                        active.iter().filter(|x| x.2 == CongestionLevel::Moderate).count() as i64;
                    let crowded =
                        active.iter().filter(|x| x.2 == CongestionLevel::Crowded).count() as i64;
                    let my =
                        viewer_id.and_then(|vid| active.iter().find(|x| x.1 == vid).map(|x| x.2));
                    CongestionSummary::from_counts(fid, empty, moderate, crowded, my)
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
            let mut s = self.0.lock().expect("lock");
            if let Some(entry) =
                s.congestion.iter_mut().find(|(f, u, _, _, _)| *f == facility_id && *u == user_id)
            {
                entry.2 = level;
                entry.3 = selected_at;
                entry.4 = false;
            } else {
                s.congestion.push((facility_id, user_id, level, selected_at, false));
            }
            Ok(())
        }

        async fn list_recent_by_building(
            &self,
            _building_id: BuildingId,
            _since: DateTime<Utc>,
        ) -> DomainResult<Vec<AdminCongestionPostItem>> {
            Ok(vec![])
        }

        async fn soft_delete(
            &self,
            _facility_id: FacilityId,
            _user_id: UserId,
            _deleted_at: DateTime<Utc>,
        ) -> DomainResult<bool> {
            Ok(false)
        }
    }

    #[async_trait]
    impl FacilityUsePlanRepo for FakeRepos {
        async fn list_by_floor(
            &self,
            building_id: BuildingId,
            floor_number: i32,
            _viewer_id: UserId,
        ) -> DomainResult<Vec<FacilityUsePlanItem>> {
            Ok(self
                .0
                .lock()
                .expect("lock")
                .use_plans
                .iter()
                .filter(|p| {
                    p.building_id == Some(building_id) && p.floor_number == Some(floor_number)
                })
                .cloned()
                .collect())
        }
        async fn list_outdoor(&self, _viewer_id: UserId) -> DomainResult<Vec<FacilityUsePlanItem>> {
            Ok(self
                .0
                .lock()
                .expect("lock")
                .use_plans
                .iter()
                .filter(|p| p.building_id.is_none())
                .cloned()
                .collect())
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
            _building_id: BuildingId,
        ) -> DomainResult<Vec<FacilityUsePlanItem>> {
            Ok(vec![])
        }
        async fn list_outdoor_for_admin(&self) -> DomainResult<Vec<FacilityUsePlanItem>> {
            Ok(vec![])
        }
        async fn count_recent_by_building(
            &self,
            _building_id: BuildingId,
            _since: DateTime<Utc>,
        ) -> DomainResult<i64> {
            Ok(0)
        }
        async fn count_recent_outdoor(&self, _since: DateTime<Utc>) -> DomainResult<i64> {
            Ok(0)
        }
        async fn find_active(
            &self,
            _use_plan_id: FacilityUsePlanId,
        ) -> DomainResult<Option<FacilityUsePlanItem>> {
            Ok(None)
        }
        async fn soft_delete(
            &self,
            _use_plan_id: FacilityUsePlanId,
            _deleted_at: DateTime<Utc>,
        ) -> DomainResult<bool> {
            Ok(false)
        }
    }

    #[async_trait]
    impl EventQueryRepo for FakeRepos {
        async fn list_visible_by_floor(
            &self,
            _building_id: BuildingId,
            _floor_number: i32,
            _viewer_id: UserId,
            _now: DateTime<Utc>,
        ) -> DomainResult<Vec<FloorEventItem>> {
            Ok(self.0.lock().expect("lock").events.clone())
        }
        async fn list_visible_outdoor(
            &self,
            _viewer_id: UserId,
            _now: DateTime<Utc>,
        ) -> DomainResult<Vec<FloorEventItem>> {
            Ok(self.0.lock().expect("lock").events.clone())
        }
        async fn list_admin_events(
            &self,
            _keyword: Option<&str>,
            _status: crate::domain::admin_event::AdminEventStatusFilter,
            _now: DateTime<Utc>,
        ) -> DomainResult<Vec<crate::domain::admin_event::AdminEventListItem>> {
            Ok(vec![])
        }
        async fn find_admin_event_detail(
            &self,
            _event_id: crate::domain::admin_event::AdminEventId,
            _now: DateTime<Utc>,
        ) -> DomainResult<Option<crate::domain::admin_event::AdminEventDetail>> {
            Ok(None)
        }
        async fn list_admin_calendar_events(
            &self,
            _range_start: DateTime<Utc>,
            _range_end: DateTime<Utc>,
            _now: DateTime<Utc>,
        ) -> DomainResult<Vec<crate::domain::admin_event::AdminEventCalendarItem>> {
            Ok(vec![])
        }
        async fn list_participating_event_ids(&self, _user_id: UserId) -> DomainResult<Vec<i64>> {
            Ok(vec![])
        }
        async fn list_calendar_visible_by_ids_in_period(
            &self,
            _event_ids: &[i64],
            _viewer_id: UserId,
            _period: crate::domain::calendar::CalendarPeriod,
            _now: DateTime<Utc>,
        ) -> DomainResult<Vec<crate::domain::calendar::CalendarEventItem>> {
            Ok(vec![])
        }
        async fn list_calendar_visible_in_period(
            &self,
            _viewer_id: UserId,
            _period: crate::domain::calendar::CalendarPeriod,
            _now: DateTime<Utc>,
        ) -> DomainResult<Vec<crate::domain::calendar::CalendarEventItem>> {
            Ok(vec![])
        }
        async fn list_upcoming_user_events(
            &self,
            _viewer: &crate::domain::post::PostViewer,
            _now: DateTime<Utc>,
        ) -> DomainResult<Vec<crate::domain::search::NextScheduleCandidate>> {
            Ok(vec![])
        }
        async fn search_visible_events(
            &self,
            _viewer: &crate::domain::post::PostViewer,
            _keyword: &str,
            _limit: i64,
            _offset: i64,
        ) -> DomainResult<Vec<crate::domain::search::SearchEventItem>> {
            Ok(vec![])
        }
        async fn count_today_visible_events_by_facility(
            &self,
            _viewer: &crate::domain::post::PostViewer,
            _facility_ids: &[FacilityId],
            _day_start_utc: DateTime<Utc>,
            _day_end_utc: DateTime<Utc>,
        ) -> DomainResult<HashMap<FacilityId, i64>> {
            Ok(HashMap::new())
        }
    }

    #[async_trait]
    impl UserOperationLogRepo for FakeRepos {
        async fn record(
            &self,
            user_id: UserId,
            operation: UserOperation,
            detail: Option<&str>,
            _logged_at: DateTime<Utc>,
        ) -> DomainResult<()> {
            self.0.lock().expect("lock").logs.push((user_id, operation, detail.map(String::from)));
            Ok(())
        }
        async fn list_recent(
            &self,
            _limit: i64,
            _offset: i64,
        ) -> DomainResult<Vec<UserOperationLogEntry>> {
            Ok(vec![])
        }
    }

    fn setup() -> (CampusMapDeps, Arc<Mutex<FakeStore>>, DateTime<Utc>) {
        let now = Utc.with_ymd_and_hms(2026, 12, 17, 12, 0, 0).single().expect("valid");
        let store = Arc::new(Mutex::new(FakeStore {
            buildings: vec![Building {
                building_id: BuildingId(1),
                building_name: "3号館".into(),
                map_position: "x:65,y:55".into(),
            }],
            floors: vec![(BuildingId(1), 2), (BuildingId(1), 3), (BuildingId(1), 4)],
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
            ],
            ..Default::default()
        }));
        let repos = FakeRepos(store.clone());
        let deps = CampusMapDeps {
            facilities: Arc::new(repos.clone()),
            congestion: Arc::new(repos.clone()),
            use_plans: Arc::new(repos.clone()),
            events: Arc::new(repos.clone()),
            user_operation_logs: Arc::new(repos),
            clock: Arc::new(FixedClock(now)),
        };
        (deps, store, now)
    }

    #[tokio::test]
    async fn 建物一覧と建物詳細が直近15分の混雑度つきで返る() {
        let (deps, store, now) = setup();
        {
            let mut s = store.lock().expect("lock");
            // 直近 15 分以内
            s.congestion.push((
                FacilityId(10),
                UserId(1),
                CongestionLevel::Empty,
                now - TimeDelta::minutes(5),
                false,
            ));
            // 16 分前(集計外)
            s.congestion.push((
                FacilityId(10),
                UserId(2),
                CongestionLevel::Crowded,
                now - TimeDelta::minutes(16),
                false,
            ));
            // 削除済み(集計外)
            s.congestion.push((
                FacilityId(10),
                UserId(3),
                CongestionLevel::Crowded,
                now - TimeDelta::minutes(1),
                true,
            ));
        }

        let buildings = list_buildings(&deps).await.expect("list");
        assert_eq!(buildings.len(), 1);

        let info = get_building_info(&deps, UserId(1), BuildingId(1)).await.expect("info");
        assert_eq!(info.floors, vec![2, 3, 4]);
        assert_eq!(info.shared_facilities.len(), 1);
        let c = &info.shared_facilities[0].congestion;
        assert_eq!(c.current_level, Some(1));
        assert_eq!(c.total_votes, 1);
        assert_eq!(c.my_level, Some(1));
    }

    #[tokio::test]
    async fn 存在しない建物は_not_found_を返す() {
        let (deps, _, _) = setup();
        let err = get_building_info(&deps, UserId(1), BuildingId(999)).await.expect_err("404");
        assert!(matches!(err, DomainError::NotFound));
    }

    #[tokio::test]
    async fn 混雑状況の選択は上書きと操作ログ記録を行い再集計を返す() {
        let (deps, store, now) = setup();
        // 削除済みの旧行があっても選び直しで復活・上書きされる(ADR-0043)
        store.lock().expect("lock").congestion.push((
            FacilityId(10),
            UserId(1),
            CongestionLevel::Empty,
            now - TimeDelta::minutes(2),
            true,
        ));

        let summary = select_congestion(&deps, UserId(1), FacilityId(10), 3).await.expect("select");
        assert_eq!(summary.current_level, Some(3));
        assert_eq!(summary.my_level, Some(3));
        assert_eq!(summary.crowded_count, 1);

        let logs = &store.lock().expect("lock").logs;
        assert_eq!(logs.len(), 1);
        assert_eq!(logs[0].0, UserId(1));
        assert_eq!(logs[0].1, UserOperation::SelectCongestion);
        assert_eq!(logs[0].2.as_deref(), Some("facility_id=10,level=3"));
    }

    #[tokio::test]
    async fn 共有施設以外への混雑度選択と範囲外の値は拒否する() {
        let (deps, _, _) = setup();
        // 部屋施設(facility_kind=1)
        let err =
            select_congestion(&deps, UserId(1), FacilityId(11), 2).await.expect_err("invalid");
        assert!(matches!(err, DomainError::Invalid(_)));

        // 不正な混雑度コード
        let err =
            select_congestion(&deps, UserId(1), FacilityId(10), 9).await.expect_err("invalid");
        assert!(matches!(err, DomainError::Invalid(_)));

        // 存在しない施設
        let err =
            select_congestion(&deps, UserId(1), FacilityId(999), 1).await.expect_err("not found");
        assert!(matches!(err, DomainError::NotFound));
    }

    #[tokio::test]
    async fn 階と屋外のスケジュール取得は存在しない階で_not_found_を返す() {
        let (deps, store, now) = setup();
        store.lock().expect("lock").use_plans.push(FacilityUsePlanItem {
            use_plan_id: FacilityUsePlanId(1),
            facility_id: FacilityId(11),
            facility_name: "305".into(),
            building_id: Some(BuildingId(1)),
            floor_number: Some(3),
            author_id: UserId(1),
            author_display_name: Some("学生".into()),
            starts_at: now,
            ends_at: now + TimeDelta::hours(1),
            comment: "勉強会".into(),
            posted_at: now,
            is_mine: true,
        });

        let ok = get_floor_schedules(&deps, UserId(1), BuildingId(1), 3).await.expect("ok");
        assert_eq!(ok.use_plans.len(), 1);

        let err = get_floor_schedules(&deps, UserId(1), BuildingId(1), 99).await.expect_err("404");
        assert!(matches!(err, DomainError::NotFound));

        let outdoor = get_outdoor_schedules(&deps, UserId(1)).await.expect("outdoor");
        assert!(outdoor.use_plans.is_empty());
    }
}
