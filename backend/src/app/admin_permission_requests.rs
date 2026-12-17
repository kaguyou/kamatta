//! sd33 権限申請閲覧画面ctl のユースケース(他の管理者の申請・自分の申請・承認と自動実行)。
//! 仕様: product-specs/管理者.md(申請者以外の 2 名が承認した時点で自動実行、権限は渡さない)、
//! ADR-0042・ADR-0049・ADR-0051・ADR-0052・ADR-0065。
use std::sync::Arc;

use crate::domain::admin_operation_log::AdminOperation;
use crate::domain::auto_login_token::AdminId;
use crate::domain::clock::Clock;
use crate::domain::error::{DomainError, DomainResult};
use crate::domain::permission_request::{
    ApproveOutcome, PermissionRequestId, PermissionRequestItem, PermissionRequestRepo,
    PermissionRequestStatus, PermissionRequestTarget,
};

/// sd33: 一覧のタブ(他の管理者の申請 / 自分の申請)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RequestScope {
    Others,
    Mine,
}

/// sd33-16〜17: ステータスの絞り込み。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RequestStatusFilter {
    All,
    Pending,
    Executed,
}

/// sd33(権限申請閲覧)が使う外部依存。
#[derive(Clone)]
pub struct AdminPermissionRequestsDeps {
    pub permission_requests: Arc<dyn PermissionRequestRepo>,
    pub clock: Arc<dyn Clock>,
}

/// sd33-2〜17: 申請一覧を取得する(他の管理者の申請 or 自分の申請、ステータス絞り込み対応)。
pub async fn list_requests(
    deps: &AdminPermissionRequestsDeps,
    viewer_id: AdminId,
    scope: RequestScope,
    status_filter: RequestStatusFilter,
) -> DomainResult<Vec<PermissionRequestItem>> {
    let items = match scope {
        // sd33-3〜8: 自分以外の管理者の申請 + 自分の承認状況
        RequestScope::Others => deps.permission_requests.list_by_others(viewer_id).await?,
        // sd33-12〜14: 自分の申請
        RequestScope::Mine => deps.permission_requests.list_by_requester(viewer_id).await?,
    };
    let filtered = match status_filter {
        RequestStatusFilter::All => items,
        RequestStatusFilter::Pending => items
            .into_iter()
            .filter(|i| i.request_status == PermissionRequestStatus::Pending)
            .collect(),
        RequestStatusFilter::Executed => items
            .into_iter()
            .filter(|i| i.request_status == PermissionRequestStatus::Executed)
            .collect(),
    };
    Ok(filtered)
}

/// sd33-19〜40: 申請を承認する(トランザクションと行ロックで二重承認・同時承認を防ぐ)。
/// 申請者以外の 2 人目が承認した時点で操作を自動実行する(product-specs/管理者.md)。
pub async fn approve_request(
    deps: &AdminPermissionRequestsDeps,
    approver_id: AdminId,
    request_id: PermissionRequestId,
) -> DomainResult<ApproveOutcome> {
    let now = deps.clock.now();
    let mut tx = deps.permission_requests.begin_approval().await?;

    // sd33-20〜22: 行ロック付きで申請者と承認状況を確認する
    let Some(req) = tx.lock_request(request_id, approver_id).await? else {
        return Err(DomainError::NotFound);
    };

    // 自分の申請は承認できない
    if req.requester_id == approver_id {
        return Err(DomainError::Forbidden);
    }
    // すでに実行済みなら承認できない
    if req.request_status == PermissionRequestStatus::Executed {
        return Err(DomainError::Conflict("この申請はすでに実行済み".into()));
    }
    // すでに承認済みなら二重承認させない
    if req.already_approved_by_me {
        return Err(DomainError::Conflict("この申請はすでに承認済み".into()));
    }

    // sd33-23〜25: 申請承認記録を登録する
    tx.insert_approval(request_id, approver_id, now).await?;
    // sd33-26〜28: 承認数を数える
    let approval_count = tx.count_approvals(request_id).await?;

    let mut executed = false;
    let mut final_status = PermissionRequestStatus::Pending;
    let mut detail = format!("承認 ({approval_count}/2)");

    // sd33-29〜37: 承認数が 2 名に達したら承認待ちの行だけ実行済みにし、操作を自動実行する
    if approval_count >= 2 {
        if tx.mark_executed_if_pending(request_id).await? {
            executed = true;
            final_status = PermissionRequestStatus::Executed;
            match &req.target {
                // sd33-32〜34: 管理者アカウント追加
                PermissionRequestTarget::AddAdmin(target) => {
                    let new_admin_id =
                        tx.create_admin(&target.admin_name, &target.admin_email, now).await?;
                    detail = format!(
                        "承認・実行 ({approval_count}/2): 管理者追加 ID={} ({})",
                        new_admin_id.0, target.admin_email
                    );
                }
                // sd33-35〜37: 管理者アカウント停止
                PermissionRequestTarget::SuspendAdmin { target_admin_id, target_summary } => {
                    tx.suspend_admin(*target_admin_id).await?;
                    detail = format!(
                        "承認・実行 ({approval_count}/2): 管理者停止 ID={} ({target_summary})",
                        target_admin_id.0
                    );
                }
            }
        } else {
            final_status = PermissionRequestStatus::Executed;
        }
    }

    // sd33-38〜40: 申請の承認と操作の実行を記録する(種別 6、対象ID = 申請ID: ADR-0051)
    tx.record_admin_log(
        approver_id,
        AdminOperation::ApproveAndExecuteRequest,
        request_id.0,
        Some(&detail),
        now,
    )
    .await?;

    tx.commit().await?;

    Ok(ApproveOutcome { request_id, approval_count, request_status: final_status, executed })
}

#[cfg(test)]
mod tests {
    use std::collections::{HashMap, HashSet};
    use std::sync::Mutex;

    use async_trait::async_trait;
    use chrono::{DateTime, TimeZone, Utc};

    use super::*;
    use crate::domain::permission_request::{
        AddAdminTarget, ApprovalTx, LockedPermissionRequest, NewPermissionRequest,
        RequestedOperation,
    };

    struct FixedClock(DateTime<Utc>);
    impl Clock for FixedClock {
        fn now(&self) -> DateTime<Utc> {
            self.0
        }
    }

    #[derive(Clone)]
    struct StoredRequest {
        requester_id: AdminId,
        target: PermissionRequestTarget,
        status: PermissionRequestStatus,
    }

    #[derive(Default)]
    struct FakeState {
        requests: HashMap<PermissionRequestId, StoredRequest>,
        approvals: HashMap<PermissionRequestId, HashSet<AdminId>>,
        created_admins: Vec<(String, String)>,
        suspended_admins: Vec<AdminId>,
        logs: Vec<(AdminId, AdminOperation, i64, Option<String>)>,
        force_mark_executed_false: bool,
    }

    struct FakeTx {
        shared: Arc<Mutex<FakeState>>,
        pending_inserts: Vec<(PermissionRequestId, AdminId)>,
        pending_executed: Option<PermissionRequestId>,
        pending_created_admin: Option<(String, String)>,
        pending_suspended_admin: Option<AdminId>,
        pending_log: Option<(AdminId, AdminOperation, i64, Option<String>)>,
    }

    #[async_trait]
    impl ApprovalTx for FakeTx {
        async fn lock_request(
            &mut self,
            request_id: PermissionRequestId,
            approver_id: AdminId,
        ) -> DomainResult<Option<LockedPermissionRequest>> {
            let s = self.shared.lock().expect("lock");
            let Some(req) = s.requests.get(&request_id) else {
                return Ok(None);
            };
            let approved =
                s.approvals.get(&request_id).is_some_and(|set| set.contains(&approver_id));
            Ok(Some(LockedPermissionRequest {
                request_id,
                requester_id: req.requester_id,
                target: req.target.clone(),
                request_status: req.status,
                already_approved_by_me: approved,
            }))
        }

        async fn insert_approval(
            &mut self,
            request_id: PermissionRequestId,
            approver_id: AdminId,
            _decided_at: DateTime<Utc>,
        ) -> DomainResult<()> {
            self.pending_inserts.push((request_id, approver_id));
            Ok(())
        }

        async fn count_approvals(&mut self, request_id: PermissionRequestId) -> DomainResult<i64> {
            let s = self.shared.lock().expect("lock");
            let base = s.approvals.get(&request_id).map_or(0, HashSet::len);
            let added = self.pending_inserts.iter().filter(|(id, _)| *id == request_id).count();
            Ok((base + added) as i64)
        }

        async fn mark_executed_if_pending(
            &mut self,
            request_id: PermissionRequestId,
        ) -> DomainResult<bool> {
            let s = self.shared.lock().expect("lock");
            if s.force_mark_executed_false {
                return Ok(false);
            }
            if s.requests
                .get(&request_id)
                .is_some_and(|r| r.status == PermissionRequestStatus::Pending)
            {
                self.pending_executed = Some(request_id);
                Ok(true)
            } else {
                Ok(false)
            }
        }

        async fn create_admin(
            &mut self,
            admin_name: &str,
            admin_email: &str,
            _created_at: DateTime<Utc>,
        ) -> DomainResult<AdminId> {
            self.pending_created_admin = Some((admin_name.to_string(), admin_email.to_string()));
            Ok(AdminId(100))
        }

        async fn suspend_admin(&mut self, target_admin_id: AdminId) -> DomainResult<()> {
            self.pending_suspended_admin = Some(target_admin_id);
            Ok(())
        }

        async fn record_admin_log(
            &mut self,
            admin_id: AdminId,
            operation: AdminOperation,
            target_id: i64,
            detail: Option<&str>,
            _logged_at: DateTime<Utc>,
        ) -> DomainResult<()> {
            self.pending_log = Some((admin_id, operation, target_id, detail.map(String::from)));
            Ok(())
        }

        async fn commit(self: Box<Self>) -> DomainResult<()> {
            let mut s = self.shared.lock().expect("lock");
            for (req_id, appr_id) in self.pending_inserts {
                s.approvals.entry(req_id).or_default().insert(appr_id);
            }
            if let Some(req_id) = self.pending_executed
                && let Some(r) = s.requests.get_mut(&req_id)
            {
                r.status = PermissionRequestStatus::Executed;
            }
            if let Some(a) = self.pending_created_admin {
                s.created_admins.push(a);
            }
            if let Some(id) = self.pending_suspended_admin {
                s.suspended_admins.push(id);
            }
            if let Some(l) = self.pending_log {
                s.logs.push(l);
            }
            Ok(())
        }
    }

    struct FakePermissionRequestRepo {
        shared: Arc<Mutex<FakeState>>,
    }

    #[async_trait]
    impl PermissionRequestRepo for FakePermissionRequestRepo {
        async fn create(&self, _req: &NewPermissionRequest) -> DomainResult<PermissionRequestId> {
            unreachable!()
        }
        async fn list_pending_suspend_target_ids(&self) -> DomainResult<Vec<AdminId>> {
            Ok(vec![])
        }
        async fn list_by_others(
            &self,
            viewer_id: AdminId,
        ) -> DomainResult<Vec<PermissionRequestItem>> {
            let s = self.shared.lock().expect("lock");
            Ok(s.requests
                .iter()
                .filter(|(_, r)| r.requester_id != viewer_id)
                .map(|(id, r)| PermissionRequestItem {
                    request_id: *id,
                    requester_id: r.requester_id,
                    requester_name: format!("管理者{}", r.requester_id.0),
                    requested_operation: r.target.operation(),
                    target_admin_id: match &r.target {
                        PermissionRequestTarget::AddAdmin(_) => None,
                        PermissionRequestTarget::SuspendAdmin { target_admin_id, .. } => {
                            Some(*target_admin_id)
                        }
                    },
                    target_admin_name: None,
                    target_admin_email: None,
                    target_detail: "detail".into(),
                    request_reason: "reason".into(),
                    requested_at: now(),
                    request_status: r.status,
                    approval_count: s.approvals.get(id).map_or(0, HashSet::len) as i64,
                    approved_by_me: s.approvals.get(id).is_some_and(|set| set.contains(&viewer_id)),
                })
                .collect())
        }
        async fn list_by_requester(
            &self,
            viewer_id: AdminId,
        ) -> DomainResult<Vec<PermissionRequestItem>> {
            let s = self.shared.lock().expect("lock");
            Ok(s.requests
                .iter()
                .filter(|(_, r)| r.requester_id == viewer_id)
                .map(|(id, r)| PermissionRequestItem {
                    request_id: *id,
                    requester_id: r.requester_id,
                    requester_name: format!("管理者{}", r.requester_id.0),
                    requested_operation: match r.target {
                        PermissionRequestTarget::AddAdmin(_) => RequestedOperation::AddAdmin,
                        PermissionRequestTarget::SuspendAdmin { .. } => {
                            RequestedOperation::SuspendAdmin
                        }
                    },
                    target_admin_id: None,
                    target_admin_name: None,
                    target_admin_email: None,
                    target_detail: "detail".into(),
                    request_reason: "reason".into(),
                    requested_at: now(),
                    request_status: r.status,
                    approval_count: s.approvals.get(id).map_or(0, HashSet::len) as i64,
                    approved_by_me: false,
                })
                .collect())
        }
        async fn begin_approval(&self) -> DomainResult<Box<dyn ApprovalTx>> {
            Ok(Box::new(FakeTx {
                shared: self.shared.clone(),
                pending_inserts: vec![],
                pending_executed: None,
                pending_created_admin: None,
                pending_suspended_admin: None,
                pending_log: None,
            }))
        }
    }

    fn now() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 17, 12, 0, 0).single().expect("time")
    }

    fn setup() -> (AdminPermissionRequestsDeps, Arc<Mutex<FakeState>>) {
        let shared = Arc::new(Mutex::new(FakeState::default()));
        {
            let mut s = shared.lock().expect("lock");
            s.requests.insert(
                PermissionRequestId(1),
                StoredRequest {
                    requester_id: AdminId(1),
                    target: PermissionRequestTarget::AddAdmin(AddAdminTarget {
                        admin_name: "新人管理者".into(),
                        admin_email: "new@g.neec.ac.jp".into(),
                    }),
                    status: PermissionRequestStatus::Pending,
                },
            );
            s.requests.insert(
                PermissionRequestId(2),
                StoredRequest {
                    requester_id: AdminId(1),
                    target: PermissionRequestTarget::SuspendAdmin {
                        target_admin_id: AdminId(5),
                        target_summary: "管理者5 (a5@g.neec.ac.jp)".into(),
                    },
                    status: PermissionRequestStatus::Pending,
                },
            );
        }
        let repo = Arc::new(FakePermissionRequestRepo { shared: shared.clone() });
        let deps = AdminPermissionRequestsDeps {
            permission_requests: repo,
            clock: Arc::new(FixedClock(now())),
        };
        (deps, shared)
    }

    #[tokio::test]
    async fn 管理者追加申請は1人目で承認待ち2人目で自動登録されログ種別6を記録する() {
        let (deps, shared) = setup();

        // 存在しない申請は 404
        assert!(matches!(
            approve_request(&deps, AdminId(2), PermissionRequestId(99)).await,
            Err(DomainError::NotFound)
        ));
        // 申請者本人の承認は 403
        assert!(matches!(
            approve_request(&deps, AdminId(1), PermissionRequestId(1)).await,
            Err(DomainError::Forbidden)
        ));

        // 1 人目の承認 → まだ承認待ち、登録は起きない
        let out1 = approve_request(&deps, AdminId(2), PermissionRequestId(1)).await.expect("1st");
        assert_eq!(
            out1,
            ApproveOutcome {
                request_id: PermissionRequestId(1),
                approval_count: 1,
                request_status: PermissionRequestStatus::Pending,
                executed: false,
            }
        );
        assert!(shared.lock().expect("lock").created_admins.is_empty());

        // 同じ承認者の二重承認は 409
        assert!(matches!(
            approve_request(&deps, AdminId(2), PermissionRequestId(1)).await,
            Err(DomainError::Conflict(_))
        ));

        // 2 人目の承認 → 実行済みになり管理者が自動登録される
        let out2 = approve_request(&deps, AdminId(3), PermissionRequestId(1)).await.expect("2nd");
        assert_eq!(
            out2,
            ApproveOutcome {
                request_id: PermissionRequestId(1),
                approval_count: 2,
                request_status: PermissionRequestStatus::Executed,
                executed: true,
            }
        );
        {
            let s = shared.lock().expect("lock");
            assert_eq!(
                s.created_admins,
                vec![("新人管理者".to_string(), "new@g.neec.ac.jp".to_string())]
            );
            assert_eq!(s.logs.len(), 2);
            assert_eq!(s.logs[0].1, AdminOperation::ApproveAndExecuteRequest);
            assert_eq!(s.logs[1].1, AdminOperation::ApproveAndExecuteRequest);
        }

        // 実行済みの申請への追加承認は 409
        assert!(matches!(
            approve_request(&deps, AdminId(4), PermissionRequestId(1)).await,
            Err(DomainError::Conflict(_))
        ));
    }

    #[tokio::test]
    async fn 管理者停止申請は2人目の承認で対象管理者を自動停止する() {
        let (deps, shared) = setup();
        approve_request(&deps, AdminId(2), PermissionRequestId(2)).await.expect("1st");
        let out2 = approve_request(&deps, AdminId(3), PermissionRequestId(2)).await.expect("2nd");
        assert!(out2.executed);
        assert_eq!(out2.request_status, PermissionRequestStatus::Executed);
        assert_eq!(shared.lock().expect("lock").suspended_admins, vec![AdminId(5)]);
    }

    #[tokio::test]
    async fn 同時承認で更新件数0のときは操作を二重実行しない() {
        let (deps, shared) = setup();
        approve_request(&deps, AdminId(2), PermissionRequestId(2)).await.expect("1st");
        shared.lock().expect("lock").force_mark_executed_false = true;

        let out = approve_request(&deps, AdminId(3), PermissionRequestId(2)).await.expect("2nd");
        assert!(!out.executed);
        assert_eq!(out.request_status, PermissionRequestStatus::Executed);
        assert!(shared.lock().expect("lock").suspended_admins.is_empty());
    }

    #[tokio::test]
    async fn 申請一覧はタブとステータスで絞り込める() {
        let (deps, _) = setup();
        approve_request(&deps, AdminId(2), PermissionRequestId(1)).await.expect("1st");
        approve_request(&deps, AdminId(3), PermissionRequestId(1)).await.expect("2nd");

        let others_all =
            list_requests(&deps, AdminId(2), RequestScope::Others, RequestStatusFilter::All)
                .await
                .expect("ok");
        assert_eq!(others_all.len(), 2);

        let others_pending =
            list_requests(&deps, AdminId(2), RequestScope::Others, RequestStatusFilter::Pending)
                .await
                .expect("ok");
        assert_eq!(others_pending.len(), 1);
        assert_eq!(others_pending[0].request_id, PermissionRequestId(2));

        let mine_executed =
            list_requests(&deps, AdminId(1), RequestScope::Mine, RequestStatusFilter::Executed)
                .await
                .expect("ok");
        assert_eq!(mine_executed.len(), 1);
        assert_eq!(mine_executed[0].request_id, PermissionRequestId(1));
    }
}
