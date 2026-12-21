//! 入口から通す管理者アカウント関連(sd24・sd29〜sd35)の全エンドポイント統合テスト。
mod common;

use std::collections::{HashMap, HashSet};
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
use kamatta_backend::domain::google_account::{
    GoogleAccount, GoogleAccountId, GoogleAccountRepo, UserStatus,
};
use kamatta_backend::domain::notification_setting::{
    NotificationKind, NotificationTypeSettingRepo,
};
use kamatta_backend::domain::permission_request::{
    ApprovalTx, LockedPermissionRequest, NewPermissionRequest, PermissionRequestId,
    PermissionRequestItem, PermissionRequestRepo, PermissionRequestStatus, PermissionRequestTarget,
};
use kamatta_backend::domain::profile::{ProfileRepo, ProfileSummary};
use kamatta_backend::domain::user::{
    NewUser, SuspendedUserAccount, UserAccount, UserAccountState, UserId, UserRecord, UserRepo,
};
use kamatta_backend::domain::user_operation_log::{
    UserOperation, UserOperationLogEntry, UserOperationLogRepo, user_log_target,
};
use kamatta_backend::entry::{AppState, app_router};
use kamatta_backend::infra::crypto::Sha256TokenHasher;
use serde_json::{Value, json};
use tower::ServiceExt;

struct FixedClock(Mutex<DateTime<Utc>>);
impl Clock for FixedClock {
    fn now(&self) -> DateTime<Utc> {
        *self.0.lock().expect("clock")
    }
}

struct SeqTokenGenerator(Mutex<u64>);
impl TokenGenerator for SeqTokenGenerator {
    fn generate(&self) -> DomainResult<RawToken> {
        let mut n = self.0.lock().expect("seq");
        *n += 1;
        RawToken::new(format!("{:064x}", *n))
    }
}

struct DevStyleVerifier;
#[async_trait]
impl IdTokenVerifier for DevStyleVerifier {
    async fn verify(&self, id_token: &str) -> DomainResult<IdentityClaims> {
        let Some(rest) = id_token.strip_prefix("dev:") else {
            return Err(DomainError::Unauthorized);
        };
        let Some((sub, email)) = rest.split_once(':') else {
            return Err(DomainError::Unauthorized);
        };
        let hd = email.rsplit_once('@').map(|(_, d)| d.to_string());
        Ok(IdentityClaims {
            sub: sub.into(),
            email: email.into(),
            email_verified: true,
            hd,
            name: None,
        })
    }
}

#[derive(Default)]
struct MemStore {
    google_accounts: HashMap<String, GoogleAccount>,
    user_states: HashMap<UserId, UserAccountState>,
    suspended_users: Vec<SuspendedUserAccount>,
    admins: HashMap<AdminId, Admin>,
    next_admin_id: i64,
    tokens: HashMap<TokenHash, AutoLoginToken>,
    user_logs: Vec<UserOperationLogEntry>,
    admin_logs: Vec<AdminOperationLogEntry>,
    requests: HashMap<PermissionRequestId, StoredReq>,
    approvals: HashMap<PermissionRequestId, HashSet<AdminId>>,
    next_req_id: i64,
}

#[derive(Clone)]
struct StoredReq {
    requester_id: AdminId,
    target: PermissionRequestTarget,
    reason: String,
    requested_at: DateTime<Utc>,
    status: PermissionRequestStatus,
}

#[derive(Clone)]
struct MemRepos(Arc<Mutex<MemStore>>);

#[async_trait]
impl GoogleAccountRepo for MemRepos {
    async fn find_by_id(&self, id: GoogleAccountId) -> DomainResult<Option<GoogleAccount>> {
        Ok(self
            .0
            .lock()
            .expect("lock")
            .google_accounts
            .values()
            .find(|g| g.google_account_id == id)
            .cloned())
    }
    async fn find_by_sub(&self, google_sub: &str) -> DomainResult<Option<GoogleAccount>> {
        Ok(self.0.lock().expect("lock").google_accounts.get(google_sub).cloned())
    }
    async fn insert(&self, google_sub: &str, google_email: &str) -> DomainResult<GoogleAccountId> {
        self.insert_if_absent(google_sub, google_email).await
    }
    async fn insert_if_absent(
        &self,
        google_sub: &str,
        google_email: &str,
    ) -> DomainResult<GoogleAccountId> {
        let mut guard = self.0.lock().expect("lock");
        let accounts = &mut guard.google_accounts;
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

#[async_trait]
impl UserRepo for MemRepos {
    async fn find_state(&self, user_id: UserId) -> DomainResult<Option<UserAccountState>> {
        Ok(self.0.lock().expect("lock").user_states.get(&user_id).copied())
    }
    async fn find_latest_by_google_account(
        &self,
        _sub: GoogleAccountId,
    ) -> DomainResult<Option<UserAccount>> {
        Ok(None)
    }
    async fn find_by_id(&self, _user_id: UserId) -> DomainResult<Option<UserRecord>> {
        Ok(None)
    }
    async fn insert(&self, _new_user: &NewUser) -> DomainResult<UserId> {
        Ok(UserId(1))
    }
    async fn update_notify_on(&self, _user_id: UserId, _notify_on: bool) -> DomainResult<()> {
        Ok(())
    }
    async fn list_suspended(&self) -> DomainResult<Vec<SuspendedUserAccount>> {
        Ok(self.0.lock().expect("lock").suspended_users.clone())
    }
    async fn unsuspend_by_user_id(&self, user_id: UserId) -> DomainResult<bool> {
        // 停止中の行だけを書き換える(PgUserRepo と同じ)
        let mut s = self.0.lock().expect("lock");
        if s.user_states.get(&user_id) != Some(&UserAccountState::Suspended) {
            return Ok(false);
        }
        s.user_states.insert(user_id, UserAccountState::Active);
        s.suspended_users.retain(|u| u.user_id != user_id);
        Ok(true)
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
    async fn find_by_google_account(&self, id: GoogleAccountId) -> DomainResult<Option<Admin>> {
        Ok(self
            .0
            .lock()
            .expect("lock")
            .admins
            .values()
            .find(|a| a.google_account_id == Some(id))
            .cloned())
    }
    async fn find_unlinked_by_email(&self, email: &str) -> DomainResult<Option<Admin>> {
        Ok(self
            .0
            .lock()
            .expect("lock")
            .admins
            .values()
            .find(|a| a.google_account_id.is_none() && a.admin_email.eq_ignore_ascii_case(email))
            .cloned())
    }
    async fn exists_by_email(&self, email: &str) -> DomainResult<bool> {
        Ok(self
            .0
            .lock()
            .expect("lock")
            .admins
            .values()
            .any(|a| a.admin_email.eq_ignore_ascii_case(email)))
    }
    async fn list_all(&self) -> DomainResult<Vec<Admin>> {
        let mut list: Vec<_> = self.0.lock().expect("lock").admins.values().cloned().collect();
        list.sort_by_key(|a| a.admin_id.0);
        Ok(list)
    }
    async fn link_google_account(
        &self,
        id: AdminId,
        google_account_id: GoogleAccountId,
    ) -> DomainResult<()> {
        if let Some(a) = self.0.lock().expect("lock").admins.get_mut(&id) {
            a.google_account_id = Some(google_account_id);
        }
        Ok(())
    }
    async fn update_last_login_at(&self, id: AdminId, at: DateTime<Utc>) -> DomainResult<()> {
        if let Some(a) = self.0.lock().expect("lock").admins.get_mut(&id) {
            a.last_login_at = Some(at);
        }
        Ok(())
    }
    async fn update_image_url(
        &self,
        id: AdminId,
        url: Option<&str>,
    ) -> DomainResult<Option<Admin>> {
        let mut s = self.0.lock().expect("lock");
        if let Some(a) = s.admins.get_mut(&id) {
            a.image_url = url.map(String::from);
            return Ok(Some(a.clone()));
        }
        Ok(None)
    }
}

#[async_trait]
impl AutoLoginTokenRepo for MemRepos {
    async fn find_by_hash(&self, h: &TokenHash) -> DomainResult<Option<AutoLoginToken>> {
        Ok(self.0.lock().expect("lock").tokens.get(h).cloned())
    }
    async fn insert(&self, t: &AutoLoginToken) -> DomainResult<()> {
        self.0.lock().expect("lock").tokens.insert(t.token_hash.clone(), t.clone());
        Ok(())
    }
    async fn delete_by_hash(&self, h: &TokenHash) -> DomainResult<()> {
        self.0.lock().expect("lock").tokens.remove(h);
        Ok(())
    }
    async fn delete_all_by_user(&self, user_id: UserId) -> DomainResult<()> {
        self.0.lock().expect("lock").tokens.retain(|_, t| t.owner != Principal::User(user_id));
        Ok(())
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
        _new_user: &NewUser,
        _display_name: &str,
        _department_id: Option<DepartmentId>,
    ) -> DomainResult<UserId> {
        Ok(UserId(1))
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
impl UserOperationLogRepo for MemRepos {
    async fn record(
        &self,
        user_id: UserId,
        operation: UserOperation,
        detail: Option<&str>,
        logged_at: DateTime<Utc>,
    ) -> DomainResult<()> {
        let mut s = self.0.lock().expect("lock");
        let log_id = (s.user_logs.len() as i64) + 1;
        s.user_logs.push(UserOperationLogEntry {
            log_id,
            user_id,
            user_display_name: Some("学生".into()),
            user_email: "a024c0001@g.neec.ac.jp".into(),
            logged_at,
            operation: operation.code(),
            operation_label: UserOperation::label_for(operation.code()).into(),
            operation_detail: detail.map(String::from),
            target_type: user_log_target(operation.code(), detail).map(|t| t.target_type.into()),
            target_id: user_log_target(operation.code(), detail).map(|t| t.target_id),
        });
        Ok(())
    }
    async fn list_recent(
        &self,
        limit: i64,
        offset: i64,
    ) -> DomainResult<Vec<UserOperationLogEntry>> {
        let mut list = self.0.lock().expect("lock").user_logs.clone();
        list.reverse();
        Ok(list.into_iter().skip(offset as usize).take(limit as usize).collect())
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
        logged_at: DateTime<Utc>,
    ) -> DomainResult<()> {
        let mut s = self.0.lock().expect("lock");
        let (name, email) = s
            .admins
            .get(&admin_id)
            .map(|a| (a.admin_name.clone(), a.admin_email.clone()))
            .unwrap_or_else(|| ("不明".into(), "unknown@g.neec.ac.jp".into()));
        let log_id = (s.admin_logs.len() as i64) + 1;
        s.admin_logs.push(AdminOperationLogEntry {
            log_id,
            admin_id,
            admin_name: name,
            admin_email: email,
            logged_at,
            operation: operation.code(),
            operation_label: operation.label().into(),
            target_type: operation.target_type().into(),
            target_id,
            operation_detail: detail.map(String::from),
        });
        Ok(())
    }
    async fn list_recent(
        &self,
        limit: i64,
        offset: i64,
    ) -> DomainResult<Vec<AdminOperationLogEntry>> {
        let mut list = self.0.lock().expect("lock").admin_logs.clone();
        list.reverse();
        Ok(list.into_iter().skip(offset as usize).take(limit as usize).collect())
    }
}

type PendingLog = (AdminId, AdminOperation, i64, Option<String>, DateTime<Utc>);

struct MemApprovalTx {
    store: Arc<Mutex<MemStore>>,
    inserts: Vec<(PermissionRequestId, AdminId)>,
    executed_req: Option<PermissionRequestId>,
    new_admin: Option<(String, String, DateTime<Utc>)>,
    suspended_admin: Option<AdminId>,
    log: Option<PendingLog>,
}

#[async_trait]
impl ApprovalTx for MemApprovalTx {
    async fn lock_request(
        &mut self,
        request_id: PermissionRequestId,
        approver_id: AdminId,
    ) -> DomainResult<Option<LockedPermissionRequest>> {
        let s = self.store.lock().expect("lock");
        let Some(r) = s.requests.get(&request_id) else {
            return Ok(None);
        };
        let approved = s.approvals.get(&request_id).is_some_and(|set| set.contains(&approver_id));
        Ok(Some(LockedPermissionRequest {
            request_id,
            requester_id: r.requester_id,
            target: r.target.clone(),
            request_status: r.status,
            already_approved_by_me: approved,
        }))
    }
    async fn insert_approval(
        &mut self,
        request_id: PermissionRequestId,
        approver_id: AdminId,
        _decided_at: DateTime<Utc>,
    ) -> DomainResult<()> {
        self.inserts.push((request_id, approver_id));
        Ok(())
    }
    async fn count_approvals(&mut self, request_id: PermissionRequestId) -> DomainResult<i64> {
        let s = self.store.lock().expect("lock");
        let base = s.approvals.get(&request_id).map_or(0, HashSet::len);
        let added = self.inserts.iter().filter(|(id, _)| *id == request_id).count();
        Ok((base + added) as i64)
    }
    async fn mark_executed_if_pending(
        &mut self,
        request_id: PermissionRequestId,
    ) -> DomainResult<bool> {
        let s = self.store.lock().expect("lock");
        if s.requests.get(&request_id).is_some_and(|r| r.status == PermissionRequestStatus::Pending)
        {
            self.executed_req = Some(request_id);
            Ok(true)
        } else {
            Ok(false)
        }
    }
    async fn create_admin(
        &mut self,
        admin_name: &str,
        admin_email: &str,
        created_at: DateTime<Utc>,
    ) -> DomainResult<AdminId> {
        let s = self.store.lock().expect("lock");
        if s.admins.values().any(|a| a.admin_email.eq_ignore_ascii_case(admin_email)) {
            return Err(DomainError::Conflict("すでに登録済み".into()));
        }
        let next_id = AdminId(s.next_admin_id + 1);
        self.new_admin = Some((admin_name.into(), admin_email.into(), created_at));
        Ok(next_id)
    }
    async fn suspend_admin(&mut self, target_admin_id: AdminId) -> DomainResult<()> {
        self.suspended_admin = Some(target_admin_id);
        Ok(())
    }
    async fn record_admin_log(
        &mut self,
        admin_id: AdminId,
        operation: AdminOperation,
        target_id: i64,
        detail: Option<&str>,
        logged_at: DateTime<Utc>,
    ) -> DomainResult<()> {
        self.log = Some((admin_id, operation, target_id, detail.map(String::from), logged_at));
        Ok(())
    }
    async fn commit(self: Box<Self>) -> DomainResult<()> {
        let mut s = self.store.lock().expect("lock");
        for (req_id, appr_id) in self.inserts {
            s.approvals.entry(req_id).or_default().insert(appr_id);
        }
        if let Some(req_id) = self.executed_req
            && let Some(r) = s.requests.get_mut(&req_id)
        {
            r.status = PermissionRequestStatus::Executed;
        }
        if let Some((name, email, created_at)) = self.new_admin {
            s.next_admin_id += 1;
            let id = AdminId(s.next_admin_id);
            s.admins.insert(
                id,
                Admin {
                    admin_id: id,
                    google_account_id: None,
                    admin_email: email,
                    admin_name: name,
                    image_url: None,
                    admin_status: AdminStatus::Active,
                    created_at,
                    last_login_at: None,
                },
            );
        }
        if let Some(target_id) = self.suspended_admin {
            if let Some(a) = s.admins.get_mut(&target_id) {
                a.admin_status = AdminStatus::Suspended;
            }
            s.tokens.retain(|_, t| t.owner != Principal::Admin(target_id));
        }
        if let Some((admin_id, op, target_id, detail, logged_at)) = self.log {
            let (name, email) = s
                .admins
                .get(&admin_id)
                .map(|a| (a.admin_name.clone(), a.admin_email.clone()))
                .unwrap_or_else(|| ("不明".into(), "unknown@g.neec.ac.jp".into()));
            let log_id = (s.admin_logs.len() as i64) + 1;
            s.admin_logs.push(AdminOperationLogEntry {
                log_id,
                admin_id,
                admin_name: name,
                admin_email: email,
                logged_at,
                operation: op.code(),
                operation_label: op.label().into(),
                target_type: op.target_type().into(),
                target_id,
                operation_detail: detail,
            });
        }
        Ok(())
    }
}

#[async_trait]
impl PermissionRequestRepo for MemRepos {
    async fn create(&self, req: &NewPermissionRequest) -> DomainResult<PermissionRequestId> {
        let mut s = self.0.lock().expect("lock");
        s.next_req_id += 1;
        let id = PermissionRequestId(s.next_req_id);
        s.requests.insert(
            id,
            StoredReq {
                requester_id: req.requester_id,
                target: req.target.clone(),
                reason: req.request_reason.clone(),
                requested_at: req.requested_at,
                status: PermissionRequestStatus::Pending,
            },
        );
        Ok(id)
    }
    async fn list_pending_suspend_target_ids(&self) -> DomainResult<Vec<AdminId>> {
        let s = self.0.lock().expect("lock");
        Ok(s.requests
            .values()
            .filter(|r| r.status == PermissionRequestStatus::Pending)
            .filter_map(|r| match r.target {
                PermissionRequestTarget::SuspendAdmin { target_admin_id, .. } => {
                    Some(target_admin_id)
                }
                PermissionRequestTarget::AddAdmin(_) => None,
            })
            .collect())
    }
    async fn list_by_others(&self, admin_id: AdminId) -> DomainResult<Vec<PermissionRequestItem>> {
        let s = self.0.lock().expect("lock");
        Ok(s.requests
            .iter()
            .filter(|(_, r)| r.requester_id != admin_id)
            .map(|(id, r)| to_item(&s, *id, r, admin_id))
            .collect())
    }
    async fn list_by_requester(
        &self,
        admin_id: AdminId,
    ) -> DomainResult<Vec<PermissionRequestItem>> {
        let s = self.0.lock().expect("lock");
        Ok(s.requests
            .iter()
            .filter(|(_, r)| r.requester_id == admin_id)
            .map(|(id, r)| to_item(&s, *id, r, admin_id))
            .collect())
    }
    async fn begin_approval(&self) -> DomainResult<Box<dyn ApprovalTx>> {
        Ok(Box::new(MemApprovalTx {
            store: self.0.clone(),
            inserts: vec![],
            executed_req: None,
            new_admin: None,
            suspended_admin: None,
            log: None,
        }))
    }
}

fn to_item(
    s: &MemStore,
    id: PermissionRequestId,
    r: &StoredReq,
    viewer: AdminId,
) -> PermissionRequestItem {
    let requester_name = s
        .admins
        .get(&r.requester_id)
        .map(|a| a.admin_name.clone())
        .unwrap_or_else(|| "不明".into());
    let (target_admin_id, target_admin_name, target_admin_email, target_detail) = match &r.target {
        PermissionRequestTarget::AddAdmin(t) => (
            None,
            Some(t.admin_name.clone()),
            Some(t.admin_email.clone()),
            format!("{} ({})", t.admin_name, t.admin_email),
        ),
        PermissionRequestTarget::SuspendAdmin { target_admin_id, target_summary } => {
            let a = s.admins.get(target_admin_id);
            (
                Some(*target_admin_id),
                a.map(|x| x.admin_name.clone()),
                a.map(|x| x.admin_email.clone()),
                target_summary.clone(),
            )
        }
    };
    PermissionRequestItem {
        request_id: id,
        requester_id: r.requester_id,
        requester_name,
        requested_operation: r.target.operation(),
        target_admin_id,
        target_admin_name,
        target_admin_email,
        target_detail,
        request_reason: r.reason.clone(),
        requested_at: r.requested_at,
        request_status: r.status,
        approval_count: s.approvals.get(&id).map_or(0, HashSet::len) as i64,
        approved_by_me: s.approvals.get(&id).is_some_and(|set| set.contains(&viewer)),
    }
}

#[async_trait]
impl FacilityRepo for MemRepos {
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
impl CongestionStatusRepo for MemRepos {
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
impl FacilityUsePlanRepo for MemRepos {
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
        Err(DomainError::Internal("unused in admin_accounts test".into()))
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
impl EventQueryRepo for MemRepos {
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
    ) -> DomainResult<HashMap<FacilityId, i64>> {
        Ok(HashMap::new())
    }
}

fn build_test_app() -> (Router, Arc<Mutex<MemStore>>, String) {
    let now = Utc.with_ymd_and_hms(2026, 12, 17, 10, 0, 0).single().expect("time");
    let store = Arc::new(Mutex::new(MemStore::default()));
    let user_token = "u".repeat(64);
    {
        let mut s = store.lock().expect("lock");
        s.next_admin_id = 3;
        for (id, name, email) in [
            (1, "管理者1", "dev-admin@g.neec.ac.jp"),
            (2, "管理者2", "dev-admin2@g.neec.ac.jp"),
            (3, "管理者3", "dev-admin3@g.neec.ac.jp"),
        ] {
            s.admins.insert(
                AdminId(id),
                Admin {
                    admin_id: AdminId(id),
                    google_account_id: None,
                    admin_email: email.into(),
                    admin_name: name.into(),
                    image_url: None,
                    admin_status: AdminStatus::Active,
                    created_at: now - TimeDelta::days(1),
                    last_login_at: None,
                },
            );
        }
        s.user_states.insert(UserId(10), UserAccountState::Active);
        s.user_states.insert(UserId(20), UserAccountState::Suspended);
        s.suspended_users.push(SuspendedUserAccount {
            user_id: UserId(20),
            display_name: Some("停止学生".into()),
            email: "a024c9999@g.neec.ac.jp".into(),
            user_type: 1,
            student_number: Some("a024c9999".into()),
            generation: 1,
            suspend_reason: "スパム".into(),
            suspended_at: now,
        });
        s.user_logs.push(UserOperationLogEntry {
            log_id: 1,
            user_id: UserId(10),
            user_display_name: Some("学生1".into()),
            user_email: "a024c0001@g.neec.ac.jp".into(),
            logged_at: now,
            operation: 1,
            operation_label: "ログイン".into(),
            operation_detail: None,
            target_type: None,
            target_id: None,
        });
        let hasher = Sha256TokenHasher;
        s.tokens.insert(
            hasher.hash(&user_token),
            AutoLoginToken::issue(hasher.hash(&user_token), Principal::User(UserId(10)), now),
        );
    }

    let repos = Arc::new(MemRepos(store.clone()));
    let verifier = Arc::new(DevStyleVerifier);
    let clock = Arc::new(FixedClock(Mutex::new(now)));
    let token_generator = Arc::new(SeqTokenGenerator(Mutex::new(0)));
    let token_hasher = Arc::new(Sha256TokenHasher);

    let media_dir = std::env::temp_dir().join(format!(
        "kamatta-test-admin-media-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("time")
            .as_nanos()
    ));
    let local_media = Arc::new(kamatta_backend::infra::local_storage::LocalDiskMediaStorage::new(
        media_dir,
        token_generator.clone(),
        clock.clone(),
    ));

    let state = AppState {
        auth: AuthDeps {
            verifier: verifier.clone(),
            google_accounts: repos.clone(),
            users: repos.clone(),
            admins: repos.clone(),
            auto_login_tokens: repos.clone(),
            user_operation_logs: repos.clone(),
            clock: clock.clone(),
            token_generator: token_generator.clone(),
            token_hasher: token_hasher.clone(),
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
            token_generator: token_generator.clone(),
            token_hasher: token_hasher.clone(),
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
            token_hasher: token_hasher.clone(),
        },
        admin_auth: AdminAuthDeps {
            verifier,
            google_accounts: repos.clone(),
            admins: repos.clone(),
            auto_login_tokens: repos.clone(),
            admin_operation_logs: repos.clone(),
            clock: clock.clone(),
            token_generator: token_generator.clone(),
            token_hasher: token_hasher.clone(),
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
            media_storage: local_media.clone(),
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
            media_storage: local_media.clone(),
            token_generator: token_generator.clone(),
            token_hasher,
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
            token_generator.clone(),
            repos.clone(),
            clock.clone(),
        ),
        events: common::noop_events_deps(
            repos.clone(),
            token_generator.clone(),
            repos.clone(),
            repos.clone(),
            clock.clone(),
        ),
        dev_media_storage: kamatta_backend::entry::DevMediaStorage(Some(local_media)),
        social: common::noop_social_deps(token_generator.clone(), repos, clock.clone()),
        search: common::noop_search_deps(clock.clone()),
        dm: common::noop_dm_deps(token_generator, clock.clone()),
        admin_reports: common::noop_admin_reports_deps(clock.clone()),
        admin_browsing: common::noop_admin_browsing_deps(),
        admin_events: common::noop_admin_events_deps(clock.clone()),
        calendar: common::noop_calendar_deps(clock.clone()).0,
        schedule_editor: common::noop_calendar_deps(clock).1,
    };
    (app_router(state), store, user_token)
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
    let bytes = res.into_body().collect().await.expect("bytes").to_bytes();
    let json: Value = serde_json::from_slice(&bytes).expect("json");
    (status, json)
}

#[tokio::test]
async fn 管理者系エンドポイント全14本を入口から通して確認できる() {
    let (app, _store, user_token) = build_test_app();

    // 未認証は 401、一般ユーザートークンは 403
    let (st, _) = send(app.clone(), Method::GET, "/admin/profile", None, None).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
    let (st, _) = send(app.clone(), Method::GET, "/admin/profile", Some(&user_token), None).await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    // sd24: 管理者 3 名ログイン
    let mut tokens = Vec::new();
    for (sub, email) in [
        ("a1", "dev-admin@g.neec.ac.jp"),
        ("a2", "dev-admin2@g.neec.ac.jp"),
        ("a3", "dev-admin3@g.neec.ac.jp"),
    ] {
        let (st, body) = send(
            app.clone(),
            Method::POST,
            "/admin/auth/login",
            None,
            Some(json!({ "id_token": format!("dev:{sub}:{email}") })),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(body["status"], "success");
        tokens.push(body["token"].as_str().expect("token").to_string());
    }
    let (t1, t2, t3) = (&tokens[0], &tokens[1], &tokens[2]);

    // sd34・sd35: プロフィール取得と画像アップロード・更新
    let (st, prof) = send(app.clone(), Method::GET, "/admin/profile", Some(t1), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(prof["admin_email"], "dev-admin@g.neec.ac.jp");
    assert!(prof.get("role").is_none());

    // 外部 URL・JPG/PNG 以外・5MB 超は 400
    let (st, _) = send(
        app.clone(),
        Method::PATCH,
        "/admin/profile",
        Some(t1),
        Some(json!({ "image_url": "https://example.com/admin.png" })),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    let (st, _) = send(
        app.clone(),
        Method::POST,
        "/admin/profile/media/upload-url",
        Some(t1),
        Some(json!({ "content_type": "image/webp", "size_bytes": 16 })),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    let (st, _) = send(
        app.clone(),
        Method::POST,
        "/admin/profile/media/upload-url",
        Some(t1),
        Some(json!({ "content_type": "image/png", "size_bytes": 5 * 1024 * 1024 + 1 })),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    // sd35-14〜17: 一時アップロード URL 発行 → PUT → PATCH → 署名付き閲覧 URL 取得
    let (st, issued) = send(
        app.clone(),
        Method::POST,
        "/admin/profile/media/upload-url",
        Some(t1),
        Some(json!({ "content_type": "image/png", "size_bytes": 12 })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let upload_url = issued["upload_url"].as_str().expect("upload_url");
    let storage_path = issued["storage_path"].as_str().expect("storage_path");
    assert!(storage_path.starts_with("admin-profiles/1/"));

    // 未アップロード状態での PATCH は 400
    let (st, _) = send(
        app.clone(),
        Method::PATCH,
        "/admin/profile",
        Some(t1),
        Some(json!({ "image_url": storage_path })),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    let put_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PUT)
                .uri(upload_url)
                .header(header::CONTENT_TYPE, "image/png")
                .body(Body::from(b"fake-png-12b".to_vec()))
                .expect("put"),
        )
        .await
        .expect("put res");
    assert_eq!(put_res.status(), StatusCode::OK);

    let (st, prof) = send(
        app.clone(),
        Method::PATCH,
        "/admin/profile",
        Some(t1),
        Some(json!({ "image_url": storage_path })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(prof["image_storage_path"], storage_path);
    let signed_url = prof["image_url"].as_str().expect("signed image_url");
    assert!(signed_url.starts_with("/dev/media/files/"));

    let dl_res = app
        .clone()
        .oneshot(
            Request::builder().method(Method::GET).uri(signed_url).body(Body::empty()).expect("dl"),
        )
        .await
        .expect("dl res");
    assert_eq!(dl_res.status(), StatusCode::OK);

    // sd30: 管理者一覧・詳細
    let (st, list) = send(app.clone(), Method::GET, "/admin/admins", Some(t1), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(list["admins"].as_array().expect("arr").len(), 3);
    assert_eq!(list["admins"][0]["is_self"], true);
    // 一覧の画像も保存先パスのままではなく、署名付き閲覧 URL で返る(sd34 のプロフィールと同じ)
    let listed_url = list["admins"][0]["image_url"].as_str().expect("signed list image_url");
    assert!(listed_url.starts_with("/dev/media/files/"), "{listed_url}");
    assert_ne!(listed_url, storage_path);
    let listed_dl = app
        .clone()
        .oneshot(
            Request::builder().method(Method::GET).uri(listed_url).body(Body::empty()).expect("dl"),
        )
        .await
        .expect("list dl res");
    assert_eq!(listed_dl.status(), StatusCode::OK);

    let (st, detail) = send(app.clone(), Method::GET, "/admin/admins/2", Some(t1), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(detail["admin_email"], "dev-admin2@g.neec.ac.jp");

    let (st, self_detail) = send(app.clone(), Method::GET, "/admin/admins/1", Some(t1), None).await;
    assert_eq!(st, StatusCode::OK);
    let detail_url = self_detail["image_url"].as_str().expect("signed detail image_url");
    assert!(detail_url.starts_with("/dev/media/files/"), "{detail_url}");

    // sd31: 管理者追加申請 → sd33 で 2 名承認し自動登録
    let (st, created) = send(
        app.clone(),
        Method::POST,
        "/admin/admins/add-requests",
        Some(t1),
        Some(json!({
            "name": "管理者4",
            "email": "dev-admin4@g.neec.ac.jp",
            "reason": "増員のため"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let add_req_id = created["request_id"].as_i64().expect("req id");

    // sd33: 申請一覧(mine / others)
    let (st, mine) =
        send(app.clone(), Method::GET, "/admin/permission-requests?scope=mine", Some(t1), None)
            .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(mine["requests"].as_array().expect("arr").len(), 1);

    let (st, others) = send(
        app.clone(),
        Method::GET,
        "/admin/permission-requests?scope=others&status=pending",
        Some(t2),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(others["requests"].as_array().expect("arr").len(), 1);

    // 申請者本人の承認は 403
    let (st, _) = send(
        app.clone(),
        Method::POST,
        &format!("/admin/permission-requests/{add_req_id}/approve"),
        Some(t1),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    // 管理者 2 が 1 人目の承認
    let (st, appr1) = send(
        app.clone(),
        Method::POST,
        &format!("/admin/permission-requests/{add_req_id}/approve"),
        Some(t2),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(appr1["approval_count"], 1);
    assert_eq!(appr1["executed"], false);

    // 管理者 3 が 2 人目の承認 → 自動実行
    let (st, appr2) = send(
        app.clone(),
        Method::POST,
        &format!("/admin/permission-requests/{add_req_id}/approve"),
        Some(t3),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(appr2["approval_count"], 2);
    assert_eq!(appr2["executed"], true);
    assert_eq!(appr2["request_status"], "executed");

    // 追加された管理者 4 が一覧に現れ、ログインできる
    let (st, list) = send(app.clone(), Method::GET, "/admin/admins", Some(t1), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(list["admins"].as_array().expect("arr").len(), 4);

    // sd30: 管理者 4 の停止申請 → 2 名承認で自動停止
    let (st, susp_req) = send(
        app.clone(),
        Method::POST,
        "/admin/admins/4/suspend-requests",
        Some(t1),
        Some(json!({ "reason": "テスト停止" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let susp_req_id = susp_req["request_id"].as_i64().expect("req id");
    let (st, _) = send(
        app.clone(),
        Method::POST,
        &format!("/admin/permission-requests/{susp_req_id}/approve"),
        Some(t2),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let (st, appr_s2) = send(
        app.clone(),
        Method::POST,
        &format!("/admin/permission-requests/{susp_req_id}/approve"),
        Some(t3),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(appr_s2["executed"], true);

    // sd32: 停止済みアカウント一覧と停止解除
    let (st, susp) = send(app.clone(), Method::GET, "/admin/suspended-users", Some(t1), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(susp["accounts"].as_array().expect("arr").len(), 1);

    let (st, unsusp) =
        send(app.clone(), Method::POST, "/admin/suspended-users/20/unsuspend", Some(t1), None)
            .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(unsusp["status"], "active");

    // sd29: ユーザーログと管理者ログ
    let (st, ulogs) = send(app.clone(), Method::GET, "/admin/logs/users", Some(t1), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(ulogs["logs"].as_array().expect("arr").len(), 1);
    // ログインには対象が無い(ログ閲覧の「対象」は「なし」になる)
    assert_eq!(ulogs["logs"][0]["target_type"], serde_json::Value::Null);
    assert_eq!(ulogs["logs"][0]["target_id"], serde_json::Value::Null);

    let (st, alogs) = send(app.clone(), Method::GET, "/admin/logs/admins", Some(t1), None).await;
    assert_eq!(st, StatusCode::OK);
    assert!(alogs["logs"].as_array().expect("arr").len() >= 8);

    // sd34: ログアウト後は同じトークンで 401
    let (st, lo) = send(app.clone(), Method::POST, "/admin/auth/logout", Some(t1), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(lo["status"], "logged_out");

    let (st, _) = send(app.clone(), Method::GET, "/admin/profile", Some(t1), None).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn sd32_停止解除は停止中でなければ_409_見つからなければ_404_を入口から返す() {
    let (app, store, _user_token) = build_test_app();
    let (st, body) = send(
        app.clone(),
        Method::POST,
        "/admin/auth/login",
        None,
        Some(json!({ "id_token": "dev:a1:dev-admin@g.neec.ac.jp" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let t1 = body["token"].as_str().expect("token").to_string();

    let (st, _) =
        send(app.clone(), Method::POST, "/admin/suspended-users/20/unsuspend", Some(&t1), None)
            .await;
    assert_eq!(st, StatusCode::OK);
    // 2 回目(もう利用中)・もともと利用中の人は 409
    for user_id in [20, 10] {
        let (st, _) = send(
            app.clone(),
            Method::POST,
            &format!("/admin/suspended-users/{user_id}/unsuspend"),
            Some(&t1),
            None,
        )
        .await;
        assert_eq!(st, StatusCode::CONFLICT, "user {user_id}");
    }
    let (st, _) =
        send(app.clone(), Method::POST, "/admin/suspended-users/999/unsuspend", Some(&t1), None)
            .await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    // 停止解除の管理者ログ(種別 8)は成功した 1 回だけ
    let s = store.lock().expect("lock");
    assert_eq!(s.user_states.get(&UserId(20)), Some(&UserAccountState::Active));
    let unsuspend_logs: Vec<i64> =
        s.admin_logs.iter().filter(|l| l.operation == 8).map(|l| l.target_id).collect();
    assert_eq!(unsuspend_logs, vec![20]);
}
