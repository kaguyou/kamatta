//! sd14 施設の投稿画面ctl(`docs/references/seqdiag/sd14-施設の投稿画面.md`・`ctl-user.puml` C14)。
use std::sync::Arc;

use chrono::{DateTime, Utc};

use crate::domain::clock::Clock;
use crate::domain::error::{DomainError, DomainResult};
use crate::domain::facility::{
    BuildingId, Facility, FacilityId, FacilityKind, FacilityRepo, FacilityUsePlanItem,
    FacilityUsePlanRepo, NewFacilityUsePlan,
};
use crate::domain::user::UserId;
use crate::domain::user_operation_log::{UserOperation, UserOperationLogRepo};

#[derive(Clone)]
pub struct FacilityPostsDeps {
    pub facilities: Arc<dyn FacilityRepo>,
    pub use_plans: Arc<dyn FacilityUsePlanRepo>,
    pub user_operation_logs: Arc<dyn UserOperationLogRepo>,
    pub clock: Arc<dyn Clock>,
}

/// sd14-11〜14: 指定した建物の階一覧を取得する。
pub async fn list_floors(
    deps: &FacilityPostsDeps,
    building_id: BuildingId,
) -> DomainResult<Vec<i32>> {
    deps.facilities.find_building(building_id).await?.ok_or(DomainError::NotFound)?;
    deps.facilities.list_floors(building_id).await
}

/// C14(sd14・product-specs/施設.md): 指定した建物・階の選べる施設(`facility_kind = 1`)を取得する。
pub async fn list_floor_facilities(
    deps: &FacilityPostsDeps,
    building_id: BuildingId,
    floor_number: i32,
) -> DomainResult<Vec<Facility>> {
    if !deps.facilities.floor_exists(building_id, floor_number).await? {
        return Err(DomainError::NotFound);
    }
    deps.facilities.list_floor_use_plan_facilities(building_id, floor_number).await
}

/// C14(sd14・product-specs/施設.md): 屋外の施設一覧を取得する。
pub async fn list_outdoor_facilities(deps: &FacilityPostsDeps) -> DomainResult<Vec<Facility>> {
    deps.facilities.list_outdoor_facilities().await
}

/// sd14-18〜24: 施設利用予定を登録し、ユーザー操作ログに記録する。
pub async fn create_use_plan(
    deps: &FacilityPostsDeps,
    author_id: UserId,
    facility_id: FacilityId,
    starts_at: DateTime<Utc>,
    ends_at: DateTime<Utc>,
    comment: &str,
) -> DomainResult<FacilityUsePlanItem> {
    // 入力の検証(終了 > 開始、ひとこと必須・50文字以内)
    let new_plan = NewFacilityUsePlan::new(author_id, facility_id, starts_at, ends_at, comment)?;

    // 登録済みの施設(利用予定を書く場所: facility_kind = 1)から選ばれているか確認(product-specs/施設.md)
    let facility =
        deps.facilities.find_facility(facility_id).await?.ok_or(DomainError::NotFound)?;
    if facility.kind()? != FacilityKind::UsePlanPlace {
        return Err(DomainError::Invalid(
            "施設利用予定は利用予定用の施設(部屋・屋外)にのみ登録できる".to_string(),
        ));
    }

    let now = deps.clock.now();
    // sd14-19〜21: 施設利用予定を登録する
    let created = deps.use_plans.create(&new_plan, now).await?;

    // sd14-22〜24: 施設利用予定の投稿を記録する
    let detail = format!("use_plan_id={},facility_id={}", created.use_plan_id.0, facility_id.0);
    deps.user_operation_logs
        .record(author_id, UserOperation::CreateFacilityUsePlan, Some(&detail), now)
        .await?;

    Ok(created)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    use async_trait::async_trait;
    use chrono::{TimeDelta, TimeZone};

    use crate::domain::facility::{Building, FacilityUsePlanId};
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
        created: Vec<FacilityUsePlanItem>,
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
            Ok(self
                .0
                .lock()
                .expect("lock")
                .floors
                .iter()
                .filter(|(b, _)| *b == building_id)
                .map(|(_, f)| *f)
                .collect())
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
            _building_id: BuildingId,
        ) -> DomainResult<Vec<Facility>> {
            Ok(vec![])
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
            plan: &NewFacilityUsePlan,
            posted_at: DateTime<Utc>,
        ) -> DomainResult<FacilityUsePlanItem> {
            let mut s = self.0.lock().expect("lock");
            let id = FacilityUsePlanId(s.created.len() as i64 + 1);
            let fac = s
                .facilities
                .iter()
                .find(|f| f.facility_id == plan.facility_id)
                .cloned()
                .expect("facility");
            let item = FacilityUsePlanItem {
                use_plan_id: id,
                facility_id: plan.facility_id,
                facility_name: fac.facility_name,
                building_id: fac.building_id,
                floor_number: fac.floor_number,
                author_id: plan.author_id,
                author_display_name: Some("学生".into()),
                starts_at: plan.starts_at,
                ends_at: plan.ends_at,
                comment: plan.comment.clone(),
                posted_at,
                is_mine: true,
            };
            s.created.push(item.clone());
            Ok(item)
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

    fn setup() -> (FacilityPostsDeps, Arc<Mutex<FakeStore>>, DateTime<Utc>) {
        let now = Utc.with_ymd_and_hms(2026, 12, 17, 12, 0, 0).single().expect("valid");
        let store = Arc::new(Mutex::new(FakeStore {
            buildings: vec![Building {
                building_id: BuildingId(1),
                building_name: "3号館".into(),
                map_position: "x:65,y:55".into(),
            }],
            floors: vec![(BuildingId(1), 3)],
            facilities: vec![
                Facility {
                    facility_id: FacilityId(10),
                    building_id: Some(BuildingId(1)),
                    floor_number: Some(3),
                    facility_name: "305".into(),
                    facility_kind: 1,
                },
                Facility {
                    facility_id: FacilityId(20),
                    building_id: Some(BuildingId(1)),
                    floor_number: Some(3),
                    facility_name: "図書館".into(),
                    facility_kind: 2,
                },
                Facility {
                    facility_id: FacilityId(30),
                    building_id: None,
                    floor_number: None,
                    facility_name: "中央広場".into(),
                    facility_kind: 1,
                },
            ],
            ..Default::default()
        }));
        let repos = FakeRepos(store.clone());
        let deps = FacilityPostsDeps {
            facilities: Arc::new(repos.clone()),
            use_plans: Arc::new(repos.clone()),
            user_operation_logs: Arc::new(repos),
            clock: Arc::new(FixedClock(now)),
        };
        (deps, store, now)
    }

    #[tokio::test]
    async fn 施設利用予定を登録でき操作ログが記録される() {
        let (deps, store, now) = setup();
        let created = create_use_plan(
            &deps,
            UserId(7),
            FacilityId(10),
            now + TimeDelta::hours(1),
            now + TimeDelta::hours(2),
            "  友達と勉強会  ",
        )
        .await
        .expect("created");
        assert_eq!(created.comment, "友達と勉強会");
        assert_eq!(created.facility_id, FacilityId(10));

        let logs = &store.lock().expect("lock").logs;
        assert_eq!(logs.len(), 1);
        assert_eq!(logs[0].0, UserId(7));
        assert_eq!(logs[0].1, UserOperation::CreateFacilityUsePlan);
        assert_eq!(logs[0].2.as_deref(), Some("use_plan_id=1,facility_id=10"));
    }

    #[tokio::test]
    async fn 共有施設や存在しない施設や不正な入力は登録を拒否する() {
        let (deps, _, now) = setup();
        let s = now + TimeDelta::hours(1);
        let e = now + TimeDelta::hours(2);

        // 共有施設には登録できない
        let err = create_use_plan(&deps, UserId(7), FacilityId(20), s, e, "勉強会")
            .await
            .expect_err("shared rejected");
        assert!(matches!(err, DomainError::Invalid(_)));

        // 存在しない施設
        let err = create_use_plan(&deps, UserId(7), FacilityId(999), s, e, "勉強会")
            .await
            .expect_err("not found");
        assert!(matches!(err, DomainError::NotFound));

        // 空のひとこと
        let err = create_use_plan(&deps, UserId(7), FacilityId(10), s, e, " ")
            .await
            .expect_err("empty comment");
        assert!(matches!(err, DomainError::Invalid(_)));

        // 終了 <= 開始
        let err = create_use_plan(&deps, UserId(7), FacilityId(10), e, s, "勉強会")
            .await
            .expect_err("bad time");
        assert!(matches!(err, DomainError::Invalid(_)));
    }

    #[tokio::test]
    async fn 階と施設と屋外の選択肢を取得できる() {
        let (deps, _, _) = setup();
        assert_eq!(list_floors(&deps, BuildingId(1)).await.expect("floors"), vec![3]);
        assert!(matches!(
            list_floors(&deps, BuildingId(999)).await.expect_err("404"),
            DomainError::NotFound
        ));

        let rooms = list_floor_facilities(&deps, BuildingId(1), 3).await.expect("rooms");
        assert_eq!(rooms.len(), 1);
        assert_eq!(rooms[0].facility_name, "305");
        assert!(matches!(
            list_floor_facilities(&deps, BuildingId(1), 99).await.expect_err("404"),
            DomainError::NotFound
        ));

        let outdoor = list_outdoor_facilities(&deps).await.expect("outdoor");
        assert_eq!(outdoor.len(), 1);
        assert_eq!(outdoor[0].facility_name, "中央広場");
    }
}
