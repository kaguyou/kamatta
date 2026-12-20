//! 入口から通す sd02(アカウント新規登録)と sd23(設定・通知設定・ログアウト・アカウント削除)の統合テスト。
mod common;

use std::collections::{BTreeSet, HashMap};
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
use kamatta_backend::domain::google_account::{
    GoogleAccount, GoogleAccountId, GoogleAccountRepo, UserStatus,
};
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

struct FixedClock(Mutex<DateTime<Utc>>);
impl FixedClock {
    fn new(at: DateTime<Utc>) -> Self {
        Self(Mutex::new(at))
    }
    fn advance(&self, delta: TimeDelta) {
        *self.0.lock().expect("clock") += delta;
    }
}
impl Clock for FixedClock {
    fn now(&self) -> DateTime<Utc> {
        *self.0.lock().expect("clock")
    }
}

struct SeqTokenGenerator(Mutex<u64>);
impl TokenGenerator for SeqTokenGenerator {
    fn generate(&self) -> DomainResult<RawToken> {
        let mut n = self.0.lock().expect("gen");
        *n += 1;
        RawToken::new(format!("{:064x}", *n))
    }
}

struct FakeVerifier(Mutex<DomainResult<IdentityClaims>>);
impl FakeVerifier {
    fn set(&self, res: DomainResult<IdentityClaims>) {
        *self.0.lock().expect("verifier") = res;
    }
}
#[async_trait]
impl IdTokenVerifier for FakeVerifier {
    async fn verify(&self, _id_token: &str) -> DomainResult<IdentityClaims> {
        match &*self.0.lock().expect("verifier") {
            Ok(c) => Ok(c.clone()),
            Err(DomainError::Unauthorized) => Err(DomainError::Unauthorized),
            Err(e) => Err(DomainError::Internal(e.to_string())),
        }
    }
}

#[derive(Default)]
struct InMemoryGoogleAccounts(Mutex<HashMap<String, GoogleAccount>>);
#[async_trait]
impl GoogleAccountRepo for InMemoryGoogleAccounts {
    async fn find_by_id(&self, id: GoogleAccountId) -> DomainResult<Option<GoogleAccount>> {
        Ok(self.0.lock().expect("ga").values().find(|g| g.google_account_id == id).cloned())
    }
    async fn find_by_sub(&self, google_sub: &str) -> DomainResult<Option<GoogleAccount>> {
        Ok(self.0.lock().expect("ga").get(google_sub).cloned())
    }
    async fn insert(&self, google_sub: &str, google_email: &str) -> DomainResult<GoogleAccountId> {
        self.insert_if_absent(google_sub, google_email).await
    }
    async fn insert_if_absent(
        &self,
        google_sub: &str,
        google_email: &str,
    ) -> DomainResult<GoogleAccountId> {
        let mut guard = self.0.lock().expect("ga");
        let accounts = &mut guard;
        // ユーザーID・管理者ID と取り違えたらテストが落ちるように、101 から付ける
        let next = GoogleAccountId(101 + accounts.len() as i64);
        let account = accounts.entry(google_sub.to_string()).or_insert_with(|| GoogleAccount {
            google_account_id: next,
            google_sub: google_sub.to_string(),
            google_email: google_email.to_string(),
            user_status: UserStatus::Active,
        });
        Ok(account.google_account_id)
    }
}

#[derive(Clone)]
struct StoredUser {
    record: UserRecord,
    is_deleted: bool,
    deleted_at: Option<DateTime<Utc>>,
}

struct InMemoryUsers {
    google_accounts: Arc<InMemoryGoogleAccounts>,
    next_id: Mutex<i64>,
    rows: Mutex<HashMap<UserId, StoredUser>>,
}

impl InMemoryUsers {
    fn new(google_accounts: Arc<InMemoryGoogleAccounts>) -> Self {
        Self { google_accounts, next_id: Mutex::new(1), rows: Mutex::new(HashMap::new()) }
    }

    fn status_of(&self, id: GoogleAccountId) -> UserStatus {
        self.google_accounts
            .0
            .lock()
            .expect("ga")
            .values()
            .find(|g| g.google_account_id == id)
            .map(|g| g.user_status)
            .unwrap_or(UserStatus::Active)
    }
}

#[async_trait]
impl UserRepo for InMemoryUsers {
    async fn find_state(&self, user_id: UserId) -> DomainResult<Option<UserAccountState>> {
        let row = self.rows.lock().expect("u").get(&user_id).cloned();
        Ok(row.map(|u| {
            UserAccountState::from_flags(self.status_of(u.record.google_account_id), u.is_deleted)
        }))
    }

    async fn find_latest_by_google_account(
        &self,
        google_account_id: GoogleAccountId,
    ) -> DomainResult<Option<UserAccount>> {
        let rows = self.rows.lock().expect("u");
        let latest = rows
            .values()
            .filter(|u| u.record.google_account_id == google_account_id)
            .max_by_key(|u| u.record.generation)
            .cloned();
        Ok(latest.map(|u| UserAccount {
            user_id: u.record.user_id,
            generation: u.record.generation,
            state: UserAccountState::from_flags(self.status_of(google_account_id), u.is_deleted),
            deleted_at: u.deleted_at,
        }))
    }

    async fn find_by_id(&self, user_id: UserId) -> DomainResult<Option<UserRecord>> {
        Ok(self
            .rows
            .lock()
            .expect("u")
            .get(&user_id)
            .filter(|u| !u.is_deleted)
            .map(|u| u.record.clone()))
    }

    async fn insert(&self, new_user: &NewUser) -> DomainResult<UserId> {
        let mut next = self.next_id.lock().expect("next");
        let id = UserId(*next);
        *next += 1;
        self.rows.lock().expect("u").insert(
            id,
            StoredUser {
                record: UserRecord {
                    user_id: id,
                    google_account_id: new_user.google_account_id,
                    generation: new_user.generation,
                    user_type: new_user.user_type,
                    student_number: new_user.student_number.clone(),
                    notify_on: new_user.notify_on,
                },
                is_deleted: false,
                deleted_at: None,
            },
        );
        Ok(id)
    }

    async fn update_notify_on(&self, user_id: UserId, notify_on: bool) -> DomainResult<()> {
        if let Some(u) = self.rows.lock().expect("u").get_mut(&user_id) {
            u.record.notify_on = notify_on;
        }
        Ok(())
    }

    async fn list_suspended(&self) -> DomainResult<Vec<SuspendedUserAccount>> {
        Ok(vec![])
    }

    async fn unsuspend_by_user_id(&self, _user_id: UserId) -> DomainResult<bool> {
        Ok(false)
    }
}

struct InMemoryDepartments;
#[async_trait]
impl DepartmentRepo for InMemoryDepartments {
    async fn find_by_student_number(
        &self,
        _student_number: &str,
    ) -> DomainResult<Option<DepartmentId>> {
        Ok(None)
    }
}

#[derive(Default)]
struct InMemoryProfiles(Mutex<HashMap<UserId, ProfileSummary>>);
#[async_trait]
impl ProfileRepo for InMemoryProfiles {
    async fn create(
        &self,
        user_id: UserId,
        display_name: &str,
        _department_id: Option<DepartmentId>,
    ) -> DomainResult<()> {
        self.0.lock().expect("p").insert(
            user_id,
            ProfileSummary {
                user_id,
                display_name: display_name.to_string(),
                college: None,
                department_name: None,
                grade: None,
            },
        );
        Ok(())
    }

    async fn find_summary_by_user_id(
        &self,
        user_id: UserId,
    ) -> DomainResult<Option<ProfileSummary>> {
        Ok(self.0.lock().expect("p").get(&user_id).cloned())
    }
}

#[derive(Default)]
struct InMemoryNotificationTypes(Mutex<HashMap<UserId, BTreeSet<NotificationKind>>>);
#[async_trait]
impl NotificationTypeSettingRepo for InMemoryNotificationTypes {
    async fn find_disabled_kinds(&self, user_id: UserId) -> DomainResult<Vec<NotificationKind>> {
        Ok(self
            .0
            .lock()
            .expect("ns")
            .get(&user_id)
            .map(|s| s.iter().copied().collect())
            .unwrap_or_default())
    }
    async fn disable_kind(&self, user_id: UserId, kind: NotificationKind) -> DomainResult<()> {
        self.0.lock().expect("ns").entry(user_id).or_default().insert(kind);
        Ok(())
    }
    async fn enable_kind(&self, user_id: UserId, kind: NotificationKind) -> DomainResult<()> {
        if let Some(s) = self.0.lock().expect("ns").get_mut(&user_id) {
            s.remove(&kind);
        }
        Ok(())
    }
}

struct InMemoryLifecycle {
    users: Arc<InMemoryUsers>,
    profiles: Arc<InMemoryProfiles>,
}
#[async_trait]
impl AccountLifecycleRepo for InMemoryLifecycle {
    async fn create_user_with_profile(
        &self,
        new_user: &NewUser,
        display_name: &str,
        department_id: Option<DepartmentId>,
    ) -> DomainResult<UserId> {
        let user_id = self.users.insert(new_user).await?;
        self.profiles.create(user_id, display_name, department_id).await?;
        Ok(user_id)
    }

    async fn soft_delete_user_data(
        &self,
        user_id: UserId,
        deleted_at: DateTime<Utc>,
    ) -> DomainResult<AccountDeletionSummary> {
        if let Some(u) = self.users.rows.lock().expect("u").get_mut(&user_id) {
            u.is_deleted = true;
            u.deleted_at = Some(deleted_at);
        }
        Ok(AccountDeletionSummary::default())
    }

    async fn restore_user_data(
        &self,
        user_id: UserId,
        deleted_at: DateTime<Utc>,
    ) -> DomainResult<AccountRestoreSummary> {
        if let Some(u) = self.users.rows.lock().expect("u").get_mut(&user_id)
            && u.is_deleted
            && u.deleted_at == Some(deleted_at)
        {
            u.is_deleted = false;
            u.deleted_at = None;
        }
        Ok(AccountRestoreSummary::default())
    }
}

#[derive(Default)]
struct InMemoryTokens(Mutex<HashMap<TokenHash, AutoLoginToken>>);
#[async_trait]
impl AutoLoginTokenRepo for InMemoryTokens {
    async fn find_by_hash(&self, token_hash: &TokenHash) -> DomainResult<Option<AutoLoginToken>> {
        Ok(self.0.lock().expect("t").get(token_hash).cloned())
    }
    async fn insert(&self, token: &AutoLoginToken) -> DomainResult<()> {
        self.0.lock().expect("t").insert(token.token_hash.clone(), token.clone());
        Ok(())
    }
    async fn delete_by_hash(&self, token_hash: &TokenHash) -> DomainResult<()> {
        self.0.lock().expect("t").remove(token_hash);
        Ok(())
    }
    async fn delete_all_by_user(&self, user_id: UserId) -> DomainResult<()> {
        self.0.lock().expect("t").retain(|_, t| t.owner != Principal::User(user_id));
        Ok(())
    }
}

#[derive(Default)]
struct InMemoryLogs(Mutex<Vec<(UserId, UserOperation)>>);
#[async_trait]
impl UserOperationLogRepo for InMemoryLogs {
    async fn record(
        &self,
        user_id: UserId,
        operation: UserOperation,
        _detail: Option<&str>,
        _logged_at: DateTime<Utc>,
    ) -> DomainResult<()> {
        self.0.lock().expect("l").push((user_id, operation));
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

struct NoopAdminRepos;
#[async_trait]
impl AdminRepo for NoopAdminRepos {
    async fn find_by_id(&self, _admin_id: AdminId) -> DomainResult<Option<Admin>> {
        Ok(None)
    }
    async fn find_status(&self, _admin_id: AdminId) -> DomainResult<Option<AdminStatus>> {
        Ok(None)
    }
    async fn find_by_google_account(&self, _sub: GoogleAccountId) -> DomainResult<Option<Admin>> {
        Ok(None)
    }
    async fn find_unlinked_by_email(&self, _email: &str) -> DomainResult<Option<Admin>> {
        Ok(None)
    }
    async fn exists_by_email(&self, _email: &str) -> DomainResult<bool> {
        Ok(false)
    }
    async fn list_all(&self) -> DomainResult<Vec<Admin>> {
        Ok(vec![])
    }
    async fn link_google_account(&self, _id: AdminId, _sub: GoogleAccountId) -> DomainResult<()> {
        Ok(())
    }
    async fn update_last_login_at(&self, _id: AdminId, _at: DateTime<Utc>) -> DomainResult<()> {
        Ok(())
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
impl AdminOperationLogRepo for NoopAdminRepos {
    async fn record(
        &self,
        _admin_id: AdminId,
        _operation: AdminOperation,
        _target_id: i64,
        _detail: Option<&str>,
        _logged_at: DateTime<Utc>,
    ) -> DomainResult<()> {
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
impl PermissionRequestRepo for NoopAdminRepos {
    async fn create(&self, _req: &NewPermissionRequest) -> DomainResult<PermissionRequestId> {
        Ok(PermissionRequestId(1))
    }
    async fn list_pending_suspend_target_ids(&self) -> DomainResult<Vec<AdminId>> {
        Ok(vec![])
    }
    async fn list_by_others(&self, _admin_id: AdminId) -> DomainResult<Vec<PermissionRequestItem>> {
        Ok(vec![])
    }
    async fn list_by_requester(
        &self,
        _admin_id: AdminId,
    ) -> DomainResult<Vec<PermissionRequestItem>> {
        Ok(vec![])
    }
    async fn begin_approval(&self) -> DomainResult<Box<dyn ApprovalTx>> {
        Err(DomainError::Internal("unused in accounts test".into()))
    }
}

#[async_trait]
impl FacilityRepo for NoopAdminRepos {
    async fn list_buildings(&self) -> DomainResult<Vec<Building>> {
        Ok(vec![])
    }
    async fn find_building(&self, _building_id: BuildingId) -> DomainResult<Option<Building>> {
        Ok(None)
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
        _building_id: BuildingId,
    ) -> DomainResult<Vec<Facility>> {
        Ok(vec![])
    }
    async fn list_floor_use_plan_facilities(
        &self,
        _building_id: BuildingId,
        _floor_number: i32,
    ) -> DomainResult<Vec<Facility>> {
        Ok(vec![])
    }
    async fn list_outdoor_facilities(&self) -> DomainResult<Vec<Facility>> {
        Ok(vec![])
    }
    async fn find_facility(&self, _facility_id: FacilityId) -> DomainResult<Option<Facility>> {
        Ok(None)
    }
}

#[async_trait]
impl CongestionStatusRepo for NoopAdminRepos {
    async fn aggregate_recent(
        &self,
        _facility_ids: &[FacilityId],
        _viewer_id: Option<UserId>,
        _since: DateTime<Utc>,
    ) -> DomainResult<Vec<CongestionSummary>> {
        Ok(vec![])
    }
    async fn upsert(
        &self,
        _facility_id: FacilityId,
        _user_id: UserId,
        _level: CongestionLevel,
        _selected_at: DateTime<Utc>,
    ) -> DomainResult<()> {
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
impl FacilityUsePlanRepo for NoopAdminRepos {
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
        Err(DomainError::Internal("unused in accounts test".into()))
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
impl EventQueryRepo for NoopAdminRepos {
    async fn list_visible_by_floor(
        &self,
        _building_id: BuildingId,
        _floor_number: i32,
        _viewer_id: UserId,
        _now: DateTime<Utc>,
    ) -> DomainResult<Vec<FloorEventItem>> {
        Ok(vec![])
    }
    async fn list_visible_outdoor(
        &self,
        _viewer_id: UserId,
        _now: DateTime<Utc>,
    ) -> DomainResult<Vec<FloorEventItem>> {
        Ok(vec![])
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
    ) -> DomainResult<std::collections::HashMap<FacilityId, i64>> {
        Ok(std::collections::HashMap::new())
    }
}

struct TestEnv {
    verifier: Arc<FakeVerifier>,
    google_accounts: Arc<InMemoryGoogleAccounts>,
    users: Arc<InMemoryUsers>,
    profiles: Arc<InMemoryProfiles>,
    notification_types: Arc<InMemoryNotificationTypes>,
    tokens: Arc<InMemoryTokens>,
    logs: Arc<InMemoryLogs>,
    clock: Arc<FixedClock>,
}

impl TestEnv {
    fn new() -> Self {
        let now = Utc.with_ymd_and_hms(2026, 12, 17, 10, 0, 0).single().expect("valid");
        let google_accounts = Arc::new(InMemoryGoogleAccounts::default());
        let users = Arc::new(InMemoryUsers::new(google_accounts.clone()));
        Self {
            verifier: Arc::new(FakeVerifier(Mutex::new(Ok(IdentityClaims {
                sub: "sub-s1".into(),
                email: "a024c0001@g.neec.ac.jp".into(),
                email_verified: true,
                hd: Some("g.neec.ac.jp".into()),
                name: Some("田中 太郎".into()),
            })))),
            google_accounts,
            users,
            profiles: Arc::new(InMemoryProfiles::default()),
            notification_types: Arc::new(InMemoryNotificationTypes::default()),
            tokens: Arc::new(InMemoryTokens::default()),
            logs: Arc::new(InMemoryLogs::default()),
            clock: Arc::new(FixedClock::new(now)),
        }
    }

    fn app(&self) -> Router {
        let token_gen: Arc<dyn TokenGenerator> = Arc::new(SeqTokenGenerator(Mutex::new(0)));
        let token_hasher: Arc<dyn kamatta_backend::domain::auto_login_token::TokenHasher> =
            Arc::new(Sha256TokenHasher);
        let lifecycle: Arc<dyn AccountLifecycleRepo> = Arc::new(InMemoryLifecycle {
            users: self.users.clone(),
            profiles: self.profiles.clone(),
        });
        let noop_admin = Arc::new(NoopAdminRepos);
        let auth = AuthDeps {
            verifier: self.verifier.clone(),
            google_accounts: self.google_accounts.clone(),
            users: self.users.clone(),
            admins: noop_admin.clone(),
            auto_login_tokens: self.tokens.clone(),
            user_operation_logs: self.logs.clone(),
            clock: self.clock.clone(),
            token_generator: token_gen.clone(),
            token_hasher: token_hasher.clone(),
            allowed_hd: "g.neec.ac.jp".into(),
        };
        let register = RegisterDeps {
            verifier: self.verifier.clone(),
            google_accounts: self.google_accounts.clone(),
            users: self.users.clone(),
            departments: Arc::new(InMemoryDepartments),
            account_lifecycle: lifecycle.clone(),
            auto_login_tokens: self.tokens.clone(),
            user_operation_logs: self.logs.clone(),
            clock: self.clock.clone(),
            token_generator: token_gen.clone(),
            token_hasher: token_hasher.clone(),
            allowed_hd: "g.neec.ac.jp".into(),
        };
        let settings = SettingsDeps {
            users: self.users.clone(),
            profiles: self.profiles.clone(),
            google_accounts: self.google_accounts.clone(),
            notification_type_settings: self.notification_types.clone(),
            account_lifecycle: lifecycle,
            auto_login_tokens: self.tokens.clone(),
            user_operation_logs: self.logs.clone(),
            clock: self.clock.clone(),
            token_hasher: token_hasher.clone(),
        };
        let admin_auth = AdminAuthDeps {
            verifier: self.verifier.clone(),
            google_accounts: self.google_accounts.clone(),
            admins: noop_admin.clone(),
            auto_login_tokens: self.tokens.clone(),
            admin_operation_logs: noop_admin.clone(),
            clock: self.clock.clone(),
            token_generator: token_gen.clone(),
            token_hasher: token_hasher.clone(),
            allowed_hd: "g.neec.ac.jp".into(),
        };
        let admin_logs = AdminLogsDeps {
            user_operation_logs: self.logs.clone(),
            admin_operation_logs: noop_admin.clone(),
        };
        let admin_accounts = AdminAccountsDeps {
            admins: noop_admin.clone(),
            permission_requests: noop_admin.clone(),
            admin_operation_logs: noop_admin.clone(),
            media_storage: common::noop_media_storage(),
            clock: self.clock.clone(),
            allowed_hd: "g.neec.ac.jp".into(),
        };
        let admin_suspended_users = AdminSuspendedUsersDeps {
            users: self.users.clone(),
            admin_operation_logs: noop_admin.clone(),
            clock: self.clock.clone(),
        };
        let admin_permission_requests = AdminPermissionRequestsDeps {
            permission_requests: noop_admin.clone(),
            clock: self.clock.clone(),
        };
        let admin_profile = AdminProfileDeps {
            admins: noop_admin.clone(),
            auto_login_tokens: self.tokens.clone(),
            admin_operation_logs: noop_admin.clone(),
            media_storage: common::noop_media_storage(),
            token_generator: token_gen.clone(),
            token_hasher,
            clock: self.clock.clone(),
        };
        let posts = common::noop_posts_deps(
            Arc::new(InMemoryDepartments),
            token_gen.clone(),
            self.logs.clone(),
            self.clock.clone(),
        );
        let campus_map = CampusMapDeps {
            facilities: noop_admin.clone(),
            congestion: noop_admin.clone(),
            use_plans: noop_admin.clone(),
            events: noop_admin.clone(),
            user_operation_logs: self.logs.clone(),
            clock: self.clock.clone(),
        };
        let facility_posts = FacilityPostsDeps {
            facilities: noop_admin.clone(),
            use_plans: noop_admin.clone(),
            clock: self.clock.clone(),
        };
        let admin_facilities = AdminFacilitiesDeps {
            facilities: noop_admin.clone(),
            congestion: noop_admin.clone(),
            use_plans: noop_admin.clone(),
            admin_operation_logs: noop_admin.clone(),
            clock: self.clock.clone(),
        };
        let events = common::noop_events_deps(
            Arc::new(InMemoryDepartments),
            token_gen.clone(),
            self.logs.clone(),
            noop_admin,
            self.clock.clone(),
        );
        let (calendar, schedule_editor) = common::noop_calendar_deps(self.clock.clone());
        app_router(AppState {
            auth,
            register,
            settings,
            admin_auth,
            admin_logs,
            admin_accounts,
            admin_suspended_users,
            admin_permission_requests,
            admin_profile,
            posts,
            dev_media_storage: kamatta_backend::entry::DevMediaStorage(None),
            campus_map,
            facility_posts,
            admin_facilities,
            social: common::noop_social_deps(
                token_gen.clone(),
                self.logs.clone(),
                self.clock.clone(),
            ),
            events,
            search: common::noop_search_deps(self.clock.clone()),
            dm: common::noop_dm_deps(token_gen, self.clock.clone()),
            calendar,
            schedule_editor,
            admin_reports: common::noop_admin_reports_deps(self.clock.clone()),
            admin_browsing: common::noop_admin_browsing_deps(),
            admin_events: common::noop_admin_events_deps(self.clock.clone()),
        })
    }
}

async fn send_json(
    app: Router,
    method: Method,
    uri: &str,
    bearer: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(tok) = bearer {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {tok}"));
    }
    let req = if let Some(b) = body {
        builder
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(b.to_string()))
            .expect("req")
    } else {
        builder.body(Body::empty()).expect("req")
    };
    let res = app.oneshot(req).await.expect("res");
    let status = res.status();
    let bytes = res.into_body().collect().await.expect("body").to_bytes();
    let v: Value = serde_json::from_slice(&bytes).expect("json");
    (status, v)
}

#[tokio::test]
async fn 新規登録から設定更新とログアウトと削除と30日以内復活まで全エンドポイントが一貫して動く() {
    let env = TestEnv::new();

    // 1. POST /auth/register/check → unregistered
    let (status, body) = send_json(
        env.app(),
        Method::POST,
        "/auth/register/check",
        None,
        Some(json!({ "id_token": "jwt" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "unregistered");
    assert_eq!(body["user_type"], "student");
    assert_eq!(body["student_number"], "a024c0001");

    // 2. POST /auth/register → success + token
    let (status, body) = send_json(
        env.app(),
        Method::POST,
        "/auth/register",
        None,
        Some(json!({ "id_token": "jwt" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "success");
    assert_eq!(body["user_id"], 1);
    let token = body["token"].as_str().expect("token").to_string();

    // 3. GET /settings
    let (status, body) = send_json(env.app(), Method::GET, "/settings", Some(&token), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["display_name"], "田中 太郎");
    assert_eq!(body["user_type"], "student");
    assert_eq!(body["email"], "a024c0001@g.neec.ac.jp");
    assert_eq!(body["notify_on"], true);
    assert_eq!(body["disabled_notification_kinds"], json!([]));

    // 4. PATCH /settings/notifications
    let (status, body) = send_json(
        env.app(),
        Method::PATCH,
        "/settings/notifications",
        Some(&token),
        Some(json!({ "notify_on": false })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["notify_on"], false);

    // 5. PUT /settings/notifications/kinds/1 (disable) と不正種別(10 → 400)
    let (status, body) = send_json(
        env.app(),
        Method::PUT,
        "/settings/notifications/kinds/1",
        Some(&token),
        Some(json!({ "enabled": false })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({ "kind": 1, "enabled": false }));

    let (status, _) = send_json(
        env.app(),
        Method::PUT,
        "/settings/notifications/kinds/10",
        Some(&token),
        Some(json!({ "enabled": false })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // 6. POST /auth/logout → 以降は 401
    let (status, body) =
        send_json(env.app(), Method::POST, "/auth/logout", Some(&token), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "logged_out");

    let (status, _) = send_json(env.app(), Method::GET, "/settings", Some(&token), None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // 7. 再ログインして DELETE /account
    let (status, login_body) =
        send_json(env.app(), Method::POST, "/auth/login", None, Some(json!({ "id_token": "jwt" })))
            .await;
    assert_eq!(status, StatusCode::OK);
    let token2 = login_body["token"].as_str().expect("token2").to_string();

    let (status, body) =
        send_json(env.app(), Method::DELETE, "/account", Some(&token2), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "deleted");

    // 削除直後は /settings が 401
    let (status, _) = send_json(env.app(), Method::GET, "/settings", Some(&token2), None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // 8. 5 日後に /auth/register/check → deleted_within_30_days
    env.clock.advance(TimeDelta::days(5));
    let (status, body) = send_json(
        env.app(),
        Method::POST,
        "/auth/register/check",
        None,
        Some(json!({ "id_token": "jwt" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "deleted_within_30_days");

    // 9. POST /auth/register/choice (restore) → 同じ user_id=1 で復活
    let (status, body) = send_json(
        env.app(),
        Method::POST,
        "/auth/register/choice",
        None,
        Some(json!({ "id_token": "jwt", "choice": "restore" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "success");
    assert_eq!(body["user_id"], 1);
    let token3 = body["token"].as_str().expect("token3").to_string();

    // 復活後は再び /settings を読める
    let (status, body) = send_json(env.app(), Method::GET, "/settings", Some(&token3), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["user_id"], 1);
    assert_eq!(body["disabled_notification_kinds"], json!([1]));
}

#[tokio::test]
async fn 未認証で設定や削除を叩くと401を返し不正idトークンは登録確認で401を返す() {
    let env = TestEnv::new();
    for (method, path) in
        [(Method::GET, "/settings"), (Method::POST, "/auth/logout"), (Method::DELETE, "/account")]
    {
        let (status, _) = send_json(env.app(), method, path, None, None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{path}");
    }

    env.verifier.set(Err(DomainError::Unauthorized));
    let (status, _) = send_json(
        env.app(),
        Method::POST,
        "/auth/register/check",
        None,
        Some(json!({ "id_token": "bad" })),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}
