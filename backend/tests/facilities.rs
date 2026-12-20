//! 入口から通す施設・学内マップ関連(sd13・sd14・sd37)の全エンドポイント統合テスト。
mod common;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use chrono::{DateTime, TimeDelta, TimeZone, Utc};
use http_body_util::BodyExt;
use kamatta_backend::app::admin_accounts::AdminAccountsDeps;
use kamatta_backend::app::admin_auth::AdminAuthDeps;
use kamatta_backend::app::admin_facilities::AdminFacilitiesDeps;
use kamatta_backend::app::admin_logs::AdminLogsDeps;
use kamatta_backend::app::admin_permission_requests::AdminPermissionRequestsDeps;
use kamatta_backend::app::admin_profile::AdminProfileDeps;
use kamatta_backend::app::admin_suspended_users::AdminSuspendedUsersDeps;
use kamatta_backend::app::auth::AuthDeps;
use kamatta_backend::app::campus_map::CampusMapDeps;
use kamatta_backend::app::facility_posts::FacilityPostsDeps;
use kamatta_backend::app::register::RegisterDeps;
use kamatta_backend::app::settings::SettingsDeps;
use kamatta_backend::domain::account_lifecycle::{
    AccountDeletionSummary, AccountLifecycleRepo, AccountRestoreSummary,
};
use kamatta_backend::domain::admin::{Admin, AdminRepo, AdminStatus};
use kamatta_backend::domain::admin_operation_log::{
    AdminOperation, AdminOperationLogEntry, AdminOperationLogRepo,
};
use kamatta_backend::domain::auth::{IdTokenVerifier, IdentityClaims};
use kamatta_backend::domain::auto_login_token::{
    AdminId, AutoLoginToken, AutoLoginTokenRepo, Principal, RawToken, TokenGenerator, TokenHash,
    TokenHasher,
};
use kamatta_backend::domain::clock::Clock;
use kamatta_backend::domain::department::{DepartmentId, DepartmentRepo};
use kamatta_backend::domain::error::{DomainError, DomainResult};
use kamatta_backend::domain::event::EventQueryRepo;
use kamatta_backend::domain::facility::{
    AdminCongestionPostItem, Building, BuildingId, CongestionLevel, CongestionStatusRepo,
    CongestionSummary, Facility, FacilityId, FacilityRepo, FacilityUsePlanId, FacilityUsePlanItem,
    FacilityUsePlanRepo, FloorEventItem, NewFacilityUsePlan,
};
use kamatta_backend::domain::google_account::{GoogleAccount, GoogleAccountId, GoogleAccountRepo};
use kamatta_backend::domain::notification_setting::{
    NotificationKind, NotificationTypeSettingRepo,
};
use kamatta_backend::domain::permission_request::{
    ApprovalTx, NewPermissionRequest, PermissionRequestId, PermissionRequestItem,
    PermissionRequestRepo,
};
use kamatta_backend::domain::profile::{ProfileRepo, ProfileSummary};
use kamatta_backend::domain::user::{
    NewUser, SuspendedUserAccount, UserAccount, UserAccountState, UserId, UserRecord, UserRepo,
};
use kamatta_backend::domain::user_operation_log::{
    UserOperation, UserOperationLogEntry, UserOperationLogRepo,
};
use kamatta_backend::entry::{AppState, app_router};
use kamatta_backend::infra::crypto::Sha256TokenHasher;
use serde_json::{Value, json};
use tower::ServiceExt;

struct FixedClock(DateTime<Utc>);
impl Clock for FixedClock {
    fn now(&self) -> DateTime<Utc> {
        self.0
    }
}

struct UnusedVerifier;
#[async_trait]
impl IdTokenVerifier for UnusedVerifier {
    async fn verify(&self, _id_token: &str) -> DomainResult<IdentityClaims> {
        Err(DomainError::Unauthorized)
    }
}

struct UnusedTokenGen;
impl TokenGenerator for UnusedTokenGen {
    fn generate(&self) -> DomainResult<RawToken> {
        RawToken::new("a".repeat(64))
    }
}

#[derive(Default)]
struct MemStore {
    user_states: HashMap<UserId, UserAccountState>,
    admins: HashMap<AdminId, Admin>,
    tokens: HashMap<TokenHash, AutoLoginToken>,
    buildings: Vec<Building>,
    floors: Vec<(BuildingId, i32)>,
    facilities: Vec<Facility>,
    congestion: Vec<(FacilityId, UserId, CongestionLevel, DateTime<Utc>, bool)>,
    use_plans: Vec<(FacilityUsePlanItem, bool)>,
    events: Vec<(Option<BuildingId>, Option<i32>, FloorEventItem)>,
    user_logs: Vec<(UserId, UserOperation, Option<String>)>,
    admin_logs: Vec<(AdminId, AdminOperation, i64, Option<String>)>,
}

#[derive(Clone)]
struct MemRepos(Arc<Mutex<MemStore>>);

#[async_trait]
impl GoogleAccountRepo for MemRepos {
    async fn find_by_id(&self, _id: GoogleAccountId) -> DomainResult<Option<GoogleAccount>> {
        Ok(None)
    }
    async fn find_by_sub(&self, _sub: &str) -> DomainResult<Option<GoogleAccount>> {
        Ok(None)
    }
    async fn insert(&self, _sub: &str, _email: &str) -> DomainResult<GoogleAccountId> {
        Ok(GoogleAccountId(101))
    }
    async fn insert_if_absent(&self, _sub: &str, _email: &str) -> DomainResult<GoogleAccountId> {
        Ok(GoogleAccountId(101))
    }
}

#[async_trait]
impl UserRepo for MemRepos {
    async fn find_state(&self, user_id: UserId) -> DomainResult<Option<UserAccountState>> {
        Ok(self.0.lock().expect("lock").user_states.get(&user_id).copied())
    }
    async fn find_latest_by_google_account(
        &self,
        _google_account_id: GoogleAccountId,
    ) -> DomainResult<Option<UserAccount>> {
        Ok(None)
    }
    async fn find_by_id(&self, _user_id: UserId) -> DomainResult<Option<UserRecord>> {
        Ok(None)
    }
    async fn insert(&self, _new_user: &NewUser) -> DomainResult<UserId> {
        Err(DomainError::Internal("unused".into()))
    }
    async fn update_notify_on(&self, _user_id: UserId, _notify_on: bool) -> DomainResult<()> {
        Ok(())
    }
    async fn list_suspended(&self) -> DomainResult<Vec<SuspendedUserAccount>> {
        Ok(vec![])
    }
    async fn unsuspend_by_user_id(&self, _user_id: UserId) -> DomainResult<bool> {
        Ok(false)
    }
}

#[async_trait]
impl DepartmentRepo for MemRepos {
    async fn find_by_student_number(
        &self,
        _student_number: &str,
    ) -> DomainResult<Option<DepartmentId>> {
        Ok(None)
    }
}

#[async_trait]
impl ProfileRepo for MemRepos {
    async fn create(
        &self,
        _user_id: UserId,
        _display_name: &str,
        _department_id: Option<DepartmentId>,
    ) -> DomainResult<()> {
        Ok(())
    }
    async fn find_summary_by_user_id(
        &self,
        _user_id: UserId,
    ) -> DomainResult<Option<ProfileSummary>> {
        Ok(None)
    }
}

#[async_trait]
impl NotificationTypeSettingRepo for MemRepos {
    async fn find_disabled_kinds(&self, _user_id: UserId) -> DomainResult<Vec<NotificationKind>> {
        Ok(vec![])
    }
    async fn disable_kind(&self, _user_id: UserId, _kind: NotificationKind) -> DomainResult<()> {
        Ok(())
    }
    async fn enable_kind(&self, _user_id: UserId, _kind: NotificationKind) -> DomainResult<()> {
        Ok(())
    }
}

#[async_trait]
impl AccountLifecycleRepo for MemRepos {
    async fn create_user_with_profile(
        &self,
        new_user: &NewUser,
        display_name: &str,
        department_id: Option<DepartmentId>,
    ) -> DomainResult<UserId> {
        let user_id = UserRepo::insert(self, new_user).await?;
        ProfileRepo::create(self, user_id, display_name, department_id).await?;
        Ok(user_id)
    }

    async fn soft_delete_user_data(
        &self,
        _user_id: UserId,
        _deleted_at: DateTime<Utc>,
    ) -> DomainResult<AccountDeletionSummary> {
        Ok(AccountDeletionSummary::default())
    }
    async fn restore_user_data(
        &self,
        _user_id: UserId,
        _deleted_at: DateTime<Utc>,
    ) -> DomainResult<AccountRestoreSummary> {
        Ok(AccountRestoreSummary::default())
    }
}

#[async_trait]
impl AdminRepo for MemRepos {
    async fn find_by_id(&self, admin_id: AdminId) -> DomainResult<Option<Admin>> {
        Ok(self.0.lock().expect("lock").admins.get(&admin_id).cloned())
    }
    async fn find_status(&self, admin_id: AdminId) -> DomainResult<Option<AdminStatus>> {
        Ok(self.0.lock().expect("lock").admins.get(&admin_id).map(|a| a.admin_status))
    }
    async fn find_by_google_account(&self, _id: GoogleAccountId) -> DomainResult<Option<Admin>> {
        Ok(None)
    }
    async fn find_unlinked_by_email(&self, _email: &str) -> DomainResult<Option<Admin>> {
        Ok(None)
    }
    async fn exists_by_email(&self, _email: &str) -> DomainResult<bool> {
        Ok(false)
    }
    async fn link_google_account(&self, _id: AdminId, _gid: GoogleAccountId) -> DomainResult<()> {
        Ok(())
    }
    async fn update_last_login_at(&self, _id: AdminId, _at: DateTime<Utc>) -> DomainResult<()> {
        Ok(())
    }
    async fn list_all(&self) -> DomainResult<Vec<Admin>> {
        Ok(vec![])
    }
    async fn update_image_url(
        &self,
        _id: AdminId,
        _url: Option<&str>,
    ) -> DomainResult<Option<Admin>> {
        Ok(None)
    }
}

#[async_trait]
impl AutoLoginTokenRepo for MemRepos {
    async fn find_by_hash(&self, hash: &TokenHash) -> DomainResult<Option<AutoLoginToken>> {
        Ok(self.0.lock().expect("lock").tokens.get(hash).cloned())
    }
    async fn insert(&self, token: &AutoLoginToken) -> DomainResult<()> {
        self.0.lock().expect("lock").tokens.insert(token.token_hash.clone(), token.clone());
        Ok(())
    }
    async fn delete_by_hash(&self, hash: &TokenHash) -> DomainResult<()> {
        self.0.lock().expect("lock").tokens.remove(hash);
        Ok(())
    }
    async fn delete_all_by_user(&self, user_id: UserId) -> DomainResult<()> {
        self.0.lock().expect("lock").tokens.retain(|_, t| t.owner != Principal::User(user_id));
        Ok(())
    }
}

#[async_trait]
impl UserOperationLogRepo for MemRepos {
    async fn record(
        &self,
        user_id: UserId,
        operation: UserOperation,
        detail: Option<&str>,
        _logged_at: DateTime<Utc>,
    ) -> DomainResult<()> {
        self.0.lock().expect("lock").user_logs.push((user_id, operation, detail.map(String::from)));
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

#[async_trait]
impl AdminOperationLogRepo for MemRepos {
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

#[async_trait]
impl PermissionRequestRepo for MemRepos {
    async fn create(&self, _req: &NewPermissionRequest) -> DomainResult<PermissionRequestId> {
        Err(DomainError::Internal("unused".into()))
    }
    async fn list_pending_suspend_target_ids(&self) -> DomainResult<Vec<AdminId>> {
        Ok(vec![])
    }
    async fn list_by_others(&self, _viewer: AdminId) -> DomainResult<Vec<PermissionRequestItem>> {
        Ok(vec![])
    }
    async fn list_by_requester(
        &self,
        _viewer: AdminId,
    ) -> DomainResult<Vec<PermissionRequestItem>> {
        Ok(vec![])
    }
    async fn begin_approval(&self) -> DomainResult<Box<dyn ApprovalTx>> {
        Err(DomainError::Internal("unused".into()))
    }
}

#[async_trait]
impl FacilityRepo for MemRepos {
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
    async fn floor_exists(&self, building_id: BuildingId, floor_number: i32) -> DomainResult<bool> {
        Ok(self.0.lock().expect("lock").floors.contains(&(building_id, floor_number)))
    }
    async fn list_shared_facilities(&self, building_id: BuildingId) -> DomainResult<Vec<Facility>> {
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
impl CongestionStatusRepo for MemRepos {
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
                let e = active.iter().filter(|x| x.2 == CongestionLevel::Empty).count() as i64;
                let m = active.iter().filter(|x| x.2 == CongestionLevel::Moderate).count() as i64;
                let c = active.iter().filter(|x| x.2 == CongestionLevel::Crowded).count() as i64;
                let my = viewer_id.and_then(|vid| active.iter().find(|x| x.1 == vid).map(|x| x.2));
                CongestionSummary::from_counts(fid, e, m, c, my)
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
                    user_display_name: Some("学生太郎".into()),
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
impl FacilityUsePlanRepo for MemRepos {
    async fn list_by_floor(
        &self,
        building_id: BuildingId,
        floor_number: i32,
        viewer_id: UserId,
    ) -> DomainResult<Vec<FacilityUsePlanItem>> {
        Ok(self
            .0
            .lock()
            .expect("lock")
            .use_plans
            .iter()
            .filter(|(p, del)| {
                !*del && p.building_id == Some(building_id) && p.floor_number == Some(floor_number)
            })
            .map(|(p, _)| {
                let mut item = p.clone();
                item.is_mine = item.author_id == viewer_id;
                item
            })
            .collect())
    }
    async fn list_outdoor(&self, viewer_id: UserId) -> DomainResult<Vec<FacilityUsePlanItem>> {
        Ok(self
            .0
            .lock()
            .expect("lock")
            .use_plans
            .iter()
            .filter(|(p, del)| !*del && p.building_id.is_none())
            .map(|(p, _)| {
                let mut item = p.clone();
                item.is_mine = item.author_id == viewer_id;
                item
            })
            .collect())
    }
    async fn create(
        &self,
        plan: &NewFacilityUsePlan,
        posted_at: DateTime<Utc>,
    ) -> DomainResult<FacilityUsePlanItem> {
        let mut s = self.0.lock().expect("lock");
        let id = FacilityUsePlanId(s.use_plans.len() as i64 + 1);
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
            author_display_name: Some("学生太郎".into()),
            starts_at: plan.starts_at,
            ends_at: plan.ends_at,
            comment: plan.comment.clone(),
            posted_at,
            is_mine: true,
        };
        s.use_plans.push((item.clone(), false));
        s.user_logs.push((
            plan.author_id,
            UserOperation::CreateFacilityUsePlan,
            Some(kamatta_backend::domain::facility::facility_use_plan_log_detail(
                id,
                plan.facility_id,
            )),
        ));
        Ok(item)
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
            .filter(|(p, del)| !*del && p.building_id == Some(building_id) && p.posted_at >= since)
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
impl EventQueryRepo for MemRepos {
    async fn list_visible_by_floor(
        &self,
        building_id: BuildingId,
        floor_number: i32,
        _viewer_id: UserId,
        _now: DateTime<Utc>,
    ) -> DomainResult<Vec<FloorEventItem>> {
        Ok(self
            .0
            .lock()
            .expect("lock")
            .events
            .iter()
            .filter(|(b, f, _)| *b == Some(building_id) && *f == Some(floor_number))
            .map(|(_, _, e)| e.clone())
            .collect())
    }
    async fn list_visible_outdoor(
        &self,
        _viewer_id: UserId,
        _now: DateTime<Utc>,
    ) -> DomainResult<Vec<FloorEventItem>> {
        Ok(self
            .0
            .lock()
            .expect("lock")
            .events
            .iter()
            .filter(|(b, _, _)| b.is_none())
            .map(|(_, _, e)| e.clone())
            .collect())
    }
    async fn list_admin_events(
        &self,
        _keyword: Option<&str>,
        _status: kamatta_backend::domain::admin_event::AdminEventStatusFilter,
        _now: DateTime<Utc>,
    ) -> DomainResult<Vec<kamatta_backend::domain::admin_event::AdminEventListItem>> {
        Ok(vec![])
    }
    async fn find_admin_event_detail(
        &self,
        _event_id: kamatta_backend::domain::admin_event::AdminEventId,
        _now: DateTime<Utc>,
    ) -> DomainResult<Option<kamatta_backend::domain::admin_event::AdminEventDetail>> {
        Ok(None)
    }
    async fn list_admin_calendar_events(
        &self,
        _range_start: DateTime<Utc>,
        _range_end: DateTime<Utc>,
        _now: DateTime<Utc>,
    ) -> DomainResult<Vec<kamatta_backend::domain::admin_event::AdminEventCalendarItem>> {
        Ok(vec![])
    }
    async fn list_participating_event_ids(&self, _user_id: UserId) -> DomainResult<Vec<i64>> {
        Ok(vec![])
    }
    async fn list_calendar_visible_by_ids_in_period(
        &self,
        _event_ids: &[i64],
        _viewer_id: UserId,
        _period: kamatta_backend::domain::calendar::CalendarPeriod,
        _now: DateTime<Utc>,
    ) -> DomainResult<Vec<kamatta_backend::domain::calendar::CalendarEventItem>> {
        Ok(vec![])
    }
    async fn list_calendar_visible_in_period(
        &self,
        _viewer_id: UserId,
        _period: kamatta_backend::domain::calendar::CalendarPeriod,
        _now: DateTime<Utc>,
    ) -> DomainResult<Vec<kamatta_backend::domain::calendar::CalendarEventItem>> {
        Ok(vec![])
    }
    async fn list_upcoming_user_events(
        &self,
        _viewer: &kamatta_backend::domain::post::PostViewer,
        _now: DateTime<Utc>,
    ) -> DomainResult<Vec<kamatta_backend::domain::search::NextScheduleCandidate>> {
        Ok(vec![])
    }
    async fn search_visible_events(
        &self,
        _viewer: &kamatta_backend::domain::post::PostViewer,
        _keyword: &str,
        _limit: i64,
        _offset: i64,
    ) -> DomainResult<Vec<kamatta_backend::domain::search::SearchEventItem>> {
        Ok(vec![])
    }
    async fn count_today_visible_events_by_facility(
        &self,
        _viewer: &kamatta_backend::domain::post::PostViewer,
        _facility_ids: &[FacilityId],
        _day_start_utc: DateTime<Utc>,
        _day_end_utc: DateTime<Utc>,
    ) -> DomainResult<HashMap<FacilityId, i64>> {
        Ok(HashMap::new())
    }
}

fn build_app() -> (Router, Arc<Mutex<MemStore>>, String, String) {
    let now = Utc.with_ymd_and_hms(2026, 12, 17, 12, 0, 0).single().expect("valid");
    let store = Arc::new(Mutex::new(MemStore::default()));
    let user_token = "u".repeat(64);
    let admin_token = "a".repeat(64);
    {
        let mut s = store.lock().expect("lock");
        s.user_states.insert(UserId(10), UserAccountState::Active);
        s.admins.insert(
            AdminId(1),
            Admin {
                admin_id: AdminId(1),
                google_account_id: Some(GoogleAccountId(101)),
                admin_email: "dev-admin@g.neec.ac.jp".into(),
                admin_name: "管理者".into(),
                image_url: None,
                admin_status: AdminStatus::Active,
                created_at: now - TimeDelta::days(1),
                last_login_at: Some(now),
            },
        );
        let hasher = Sha256TokenHasher;
        s.tokens.insert(
            hasher.hash(&user_token),
            AutoLoginToken::issue(hasher.hash(&user_token), Principal::User(UserId(10)), now),
        );
        s.tokens.insert(
            hasher.hash(&admin_token),
            AutoLoginToken::issue(hasher.hash(&admin_token), Principal::Admin(AdminId(1)), now),
        );
        s.buildings.push(Building {
            building_id: BuildingId(1),
            building_name: "3号館".into(),
            map_position: "x:65,y:55".into(),
        });
        s.floors.push((BuildingId(1), 3));
        s.floors.push((BuildingId(1), 4));
        s.facilities.push(Facility {
            facility_id: FacilityId(10),
            building_id: Some(BuildingId(1)),
            floor_number: Some(4),
            facility_name: "図書館".into(),
            facility_kind: 2,
        });
        s.facilities.push(Facility {
            facility_id: FacilityId(11),
            building_id: Some(BuildingId(1)),
            floor_number: Some(3),
            facility_name: "305".into(),
            facility_kind: 1,
        });
        s.facilities.push(Facility {
            facility_id: FacilityId(30),
            building_id: None,
            floor_number: None,
            facility_name: "中央広場".into(),
            facility_kind: 1,
        });
        s.events.push((
            Some(BuildingId(1)),
            Some(3),
            FloorEventItem {
                event_id: 500,
                facility_id: FacilityId(11),
                facility_name: "305".into(),
                event_title: "読書会".into(),
                organizer_id: UserId(10),
                organizer_display_name: "学生太郎".into(),
                starts_at: now + TimeDelta::hours(1),
                ends_at: now + TimeDelta::hours(2),
                event_status: 1,
                is_mine: true,
            },
        ));
    }

    let repos = Arc::new(MemRepos(store.clone()));
    let clock = Arc::new(FixedClock(now));
    let verifier = Arc::new(UnusedVerifier);
    let token_gen = Arc::new(UnusedTokenGen);
    let hasher = Arc::new(Sha256TokenHasher);

    let state = AppState {
        auth: AuthDeps {
            verifier: verifier.clone(),
            google_accounts: repos.clone(),
            users: repos.clone(),
            admins: repos.clone(),
            auto_login_tokens: repos.clone(),
            user_operation_logs: repos.clone(),
            clock: clock.clone(),
            token_generator: token_gen.clone(),
            token_hasher: hasher.clone(),
            allowed_hd: "g.neec.ac.jp".into(),
        },
        register: RegisterDeps {
            verifier: verifier.clone(),
            google_accounts: repos.clone(),
            users: repos.clone(),
            departments: repos.clone(),
            account_lifecycle: repos.clone(),
            auto_login_tokens: repos.clone(),
            user_operation_logs: repos.clone(),
            clock: clock.clone(),
            token_generator: token_gen.clone(),
            token_hasher: hasher.clone(),
            allowed_hd: "g.neec.ac.jp".into(),
        },
        settings: SettingsDeps {
            users: repos.clone(),
            profiles: repos.clone(),
            google_accounts: repos.clone(),
            notification_type_settings: repos.clone(),
            account_lifecycle: repos.clone(),
            auto_login_tokens: repos.clone(),
            user_operation_logs: repos.clone(),
            clock: clock.clone(),
            token_hasher: hasher.clone(),
        },
        admin_auth: AdminAuthDeps {
            verifier,
            google_accounts: repos.clone(),
            admins: repos.clone(),
            auto_login_tokens: repos.clone(),
            admin_operation_logs: repos.clone(),
            clock: clock.clone(),
            token_generator: token_gen.clone(),
            token_hasher: hasher.clone(),
            allowed_hd: "g.neec.ac.jp".into(),
        },
        admin_logs: AdminLogsDeps {
            user_operation_logs: repos.clone(),
            admin_operation_logs: repos.clone(),
        },
        admin_accounts: AdminAccountsDeps {
            admins: repos.clone(),
            permission_requests: repos.clone(),
            admin_operation_logs: repos.clone(),
            media_storage: common::noop_media_storage(),
            clock: clock.clone(),
            allowed_hd: "g.neec.ac.jp".into(),
        },
        admin_suspended_users: AdminSuspendedUsersDeps {
            users: repos.clone(),
            admin_operation_logs: repos.clone(),
            clock: clock.clone(),
        },
        admin_permission_requests: AdminPermissionRequestsDeps {
            permission_requests: repos.clone(),
            clock: clock.clone(),
        },
        admin_profile: AdminProfileDeps {
            admins: repos.clone(),
            auto_login_tokens: repos.clone(),
            admin_operation_logs: repos.clone(),
            media_storage: common::noop_media_storage(),
            token_generator: token_gen.clone(),
            token_hasher: hasher,
            clock: clock.clone(),
        },
        campus_map: CampusMapDeps {
            facilities: repos.clone(),
            congestion: repos.clone(),
            use_plans: repos.clone(),
            events: repos.clone(),
            user_operation_logs: repos.clone(),
            clock: clock.clone(),
        },
        facility_posts: FacilityPostsDeps {
            facilities: repos.clone(),
            use_plans: repos.clone(),
            clock: clock.clone(),
        },
        admin_facilities: AdminFacilitiesDeps {
            facilities: repos.clone(),
            congestion: repos.clone(),
            use_plans: repos.clone(),
            admin_operation_logs: repos.clone(),
            clock: clock.clone(),
        },
        posts: common::noop_posts_deps(
            repos.clone(),
            token_gen.clone(),
            repos.clone(),
            clock.clone(),
        ),
        events: common::noop_events_deps(
            repos.clone(),
            token_gen.clone(),
            repos.clone(),
            repos.clone(),
            clock.clone(),
        ),
        dev_media_storage: kamatta_backend::entry::DevMediaStorage(None),
        social: common::noop_social_deps(token_gen.clone(), repos.clone(), clock.clone()),
        search: common::noop_search_deps(clock.clone()),
        dm: common::noop_dm_deps(token_gen, clock.clone()),
        calendar: common::noop_calendar_deps(clock.clone()).0,
        schedule_editor: common::noop_calendar_deps(clock.clone()).1,
        admin_reports: common::noop_admin_reports_deps(clock.clone()),
        admin_browsing: common::noop_admin_browsing_deps(),
        admin_events: common::noop_admin_events_deps(clock),
    };
    (app_router(state), store, user_token, admin_token)
}

async fn send(
    app: Router,
    method: Method,
    uri: &str,
    bearer: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut b = Request::builder().method(method).uri(uri);
    if let Some(tok) = bearer {
        b = b.header(header::AUTHORIZATION, format!("Bearer {tok}"));
    }
    let req = if let Some(v) = body {
        b.header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(v.to_string()))
            .expect("req")
    } else {
        b.body(Body::empty()).expect("req")
    };
    let res = app.oneshot(req).await.expect("res");
    let status = res.status();
    let bytes = res.into_body().collect().await.expect("body").to_bytes();
    let v: Value = serde_json::from_slice(&bytes).expect("json");
    (status, v)
}

#[tokio::test]
async fn sd13_sd14_sd37_の全エンドポイントが認証と操作ログ込みで一貫して動く() {
    let (app, store, user_tok, admin_tok) = build_app();

    // 未認証は 401、権限違いは 403
    let (st, _) = send(app.clone(), Method::GET, "/facilities/buildings", None, None).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
    let (st, _) =
        send(app.clone(), Method::GET, "/facilities/buildings", Some(&admin_tok), None).await;
    assert_eq!(st, StatusCode::FORBIDDEN);
    let (st, _) =
        send(app.clone(), Method::GET, "/admin/facilities/buildings", Some(&user_tok), None).await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    // 1. GET /facilities/buildings (sd13-2)
    let (st, v) =
        send(app.clone(), Method::GET, "/facilities/buildings", Some(&user_tok), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(v["buildings"][0]["building_name"], "3号館");

    // 2. GET /facilities/buildings/1 (sd13-8)
    let (st, v) =
        send(app.clone(), Method::GET, "/facilities/buildings/1", Some(&user_tok), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(v["floors"], json!([3, 4]));
    assert_eq!(v["shared_facilities"][0]["facility_name"], "図書館");
    assert!(v["shared_facilities"][0]["congestion"]["current_level"].is_null());

    // 3. PUT /facilities/10/congestion (sd13-17)
    let (st, v) = send(
        app.clone(),
        Method::PUT,
        "/facilities/10/congestion",
        Some(&user_tok),
        Some(json!({ "level": 2 })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(v["current_level"], 2);
    assert_eq!(v["my_level"], 2);

    // 4. sd14 の選択肢取得: floors, floor facilities, outdoor
    let (st, v) =
        send(app.clone(), Method::GET, "/facilities/buildings/1/floors", Some(&user_tok), None)
            .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(v["floors"], json!([3, 4]));

    let (st, v) = send(
        app.clone(),
        Method::GET,
        "/facilities/buildings/1/floors/3/facilities",
        Some(&user_tok),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(v["facilities"][0]["facility_name"], "305");

    let (st, v) =
        send(app.clone(), Method::GET, "/facilities/outdoor", Some(&user_tok), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(v["facilities"][0]["facility_name"], "中央広場");

    // 5. POST /facilities/use-plans (sd14-18: 屋内と屋外を 1 件ずつ作成)
    let (st, v) = send(
        app.clone(),
        Method::POST,
        "/facilities/use-plans",
        Some(&user_tok),
        Some(json!({
            "facility_id": 11,
            "starts_at": "2026-12-17T13:00:00Z",
            "ends_at": "2026-12-17T15:00:00Z",
            "comment": "テスト勉強会"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let indoor_plan_id = v["use_plan_id"].as_i64().expect("id");

    let (st, v) = send(
        app.clone(),
        Method::POST,
        "/facilities/use-plans",
        Some(&user_tok),
        Some(json!({
            "facility_id": 30,
            "starts_at": "2026-12-17T13:00:00Z",
            "ends_at": "2026-12-17T14:00:00Z",
            "comment": "屋外ランチ"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let outdoor_plan_id = v["use_plan_id"].as_i64().expect("id");

    // 6. GET floor & outdoor schedules (sd13-29 & C13)
    let (st, v) = send(
        app.clone(),
        Method::GET,
        "/facilities/buildings/1/floors/3/schedules",
        Some(&user_tok),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(v["events"].as_array().expect("arr").len(), 1);
    assert_eq!(v["events"][0]["is_mine"], true);
    assert_eq!(v["use_plans"].as_array().expect("arr").len(), 1);

    let (st, v) =
        send(app.clone(), Method::GET, "/facilities/outdoor/schedules", Some(&user_tok), None)
            .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(v["use_plans"].as_array().expect("arr").len(), 1);

    // 7. sd37: 管理者エンドポイント
    let (st, v) =
        send(app.clone(), Method::GET, "/admin/facilities/buildings", Some(&admin_tok), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(v["buildings"].as_array().expect("arr").len(), 1);

    let (st, v) = send(
        app.clone(),
        Method::GET,
        "/admin/facilities/buildings/1/status",
        Some(&admin_tok),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(v["congestion_posts"].as_array().expect("arr").len(), 1);
    assert_eq!(v["use_plans"].as_array().expect("arr").len(), 1);
    assert_eq!(v["recent_use_plan_count_1h"], 1);

    let (st, v) =
        send(app.clone(), Method::GET, "/admin/facilities/outdoor/status", Some(&admin_tok), None)
            .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(v["use_plans"].as_array().expect("arr").len(), 1);
    assert_eq!(v["recent_use_plan_count_1h"], 1);

    // 8. DELETE congestion & use plans (sd37-22〜38)
    let (st, v) = send(
        app.clone(),
        Method::DELETE,
        "/admin/facilities/10/congestion/10",
        Some(&admin_tok),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(v["deleted_kind"], "congestion");
    assert!(v["shared_facilities"][0]["congestion"]["current_level"].is_null());

    let (st, v) = send(
        app.clone(),
        Method::DELETE,
        &format!("/admin/facilities/use-plans/{indoor_plan_id}"),
        Some(&admin_tok),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(v["deleted_kind"], "use_plan");
    assert_eq!(v["recent_use_plan_count_1h"], 0);

    let (st, v) = send(
        app.clone(),
        Method::DELETE,
        &format!("/admin/facilities/use-plans/{outdoor_plan_id}"),
        Some(&admin_tok),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(v["recent_use_plan_count_1h"], 0);

    // 操作ログの検証
    let s = store.lock().expect("lock");
    assert_eq!(s.user_logs.len(), 3);
    assert_eq!(s.user_logs[0].1, UserOperation::SelectCongestion);
    assert_eq!(s.user_logs[1].1, UserOperation::CreateFacilityUsePlan);
    assert_eq!(s.user_logs[2].1, UserOperation::CreateFacilityUsePlan);

    assert_eq!(s.admin_logs.len(), 3);
    assert_eq!(s.admin_logs[0].1, AdminOperation::DeleteCongestionStatus);
    assert_eq!(s.admin_logs[0].2, 10);
    assert_eq!(s.admin_logs[0].3.as_deref(), Some("facility_id=10"));
    assert_eq!(s.admin_logs[1].1, AdminOperation::DeleteFacilityUsePlan);
    assert_eq!(s.admin_logs[1].2, indoor_plan_id);
    assert_eq!(s.admin_logs[2].1, AdminOperation::DeleteFacilityUsePlan);
    assert_eq!(s.admin_logs[2].2, outdoor_plan_id);
}
