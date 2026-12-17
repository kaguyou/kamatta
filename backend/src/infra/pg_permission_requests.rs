//! 管理操作権限申請DM・申請承認記録DM の PostgreSQL 実装。
//! ADR-0042(対象管理者ID)・ADR-0052(承認数は request_approvals を数える)・ADR-0065(追加申請の target_detail は JSON)。
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::{PgPool, Postgres, Transaction};

use crate::domain::admin_operation_log::AdminOperation;
use crate::domain::auto_login_token::AdminId;
use crate::domain::error::{DomainError, DomainResult};
use crate::domain::permission_request::{
    AddAdminTarget, ApprovalTx, LockedPermissionRequest, NewPermissionRequest, PermissionRequestId,
    PermissionRequestItem, PermissionRequestRepo, PermissionRequestStatus, PermissionRequestTarget,
    RequestedOperation,
};
use crate::infra::db_err;

pub struct PgPermissionRequestRepo {
    pool: PgPool,
}

impl PgPermissionRequestRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct RequestListRow {
    request_id: i64,
    requester_id: i64,
    requester_name: String,
    requested_operation: i32,
    target_admin_id: Option<i64>,
    target_admin_name_col: Option<String>,
    target_admin_email_col: Option<String>,
    target_detail: String,
    request_reason: String,
    requested_at: DateTime<Utc>,
    request_status: i32,
    approval_count: i64,
    approved_by_me: bool,
}

impl TryFrom<RequestListRow> for PermissionRequestItem {
    type Error = DomainError;

    fn try_from(r: RequestListRow) -> Result<Self, Self::Error> {
        let operation = RequestedOperation::try_from(r.requested_operation)?;
        let status = PermissionRequestStatus::try_from(r.request_status)?;
        let (target_admin_name, target_admin_email, display_detail) = match operation {
            RequestedOperation::AddAdmin => {
                let parsed: AddAdminTarget =
                    serde_json::from_str(&r.target_detail).map_err(|e| {
                        DomainError::Internal(format!(
                            "admin_operation_permission_requests.target_detail の JSON が不正: {e}"
                        ))
                    })?;
                let summary = format!("{} ({})", parsed.admin_name, parsed.admin_email);
                (Some(parsed.admin_name), Some(parsed.admin_email), summary)
            }
            RequestedOperation::SuspendAdmin => {
                (r.target_admin_name_col, r.target_admin_email_col, r.target_detail)
            }
        };

        Ok(Self {
            request_id: PermissionRequestId(r.request_id),
            requester_id: AdminId(r.requester_id),
            requester_name: r.requester_name,
            requested_operation: operation,
            target_admin_id: r.target_admin_id.map(AdminId),
            target_admin_name,
            target_admin_email,
            target_detail: display_detail,
            request_reason: r.request_reason,
            requested_at: r.requested_at,
            request_status: status,
            approval_count: r.approval_count,
            approved_by_me: r.approved_by_me,
        })
    }
}

#[derive(sqlx::FromRow)]
struct LockedRequestRow {
    request_id: i64,
    requester_id: i64,
    requested_operation: i32,
    target_admin_id: Option<i64>,
    target_detail: String,
    request_status: i32,
    already_approved_by_me: bool,
}

fn is_unique_violation(err: &sqlx::Error) -> bool {
    matches!(err, sqlx::Error::Database(db) if db.code().as_deref() == Some("23505"))
}

pub struct PgApprovalTx {
    tx: Transaction<'static, Postgres>,
}

#[async_trait]
impl ApprovalTx for PgApprovalTx {
    async fn lock_request(
        &mut self,
        request_id: PermissionRequestId,
        approver_id: AdminId,
    ) -> DomainResult<Option<LockedPermissionRequest>> {
        // FOR UPDATE で対象申請行を排他ロックし、二重承認・同時承認を直列化する(sd33)
        let row = sqlx::query_as::<_, LockedRequestRow>(
            "SELECT r.request_id,
                    r.requester_id,
                    r.requested_operation,
                    r.target_admin_id,
                    r.target_detail,
                    r.request_status,
                    EXISTS (
                        SELECT 1 FROM request_approvals ra
                         WHERE ra.request_id = r.request_id
                           AND ra.approver_id = $2
                    ) AS already_approved_by_me
               FROM admin_operation_permission_requests r
              WHERE r.request_id = $1
                FOR UPDATE",
        )
        .bind(request_id.0)
        .bind(approver_id.0)
        .fetch_optional(&mut *self.tx)
        .await
        .map_err(db_err)?;

        let Some(r) = row else {
            return Ok(None);
        };
        let op = RequestedOperation::try_from(r.requested_operation)?;
        let status = PermissionRequestStatus::try_from(r.request_status)?;
        let target = match op {
            RequestedOperation::AddAdmin => {
                let parsed: AddAdminTarget =
                    serde_json::from_str(&r.target_detail).map_err(|e| {
                        DomainError::Internal(format!(
                            "admin_operation_permission_requests.target_detail の JSON が不正: {e}"
                        ))
                    })?;
                PermissionRequestTarget::AddAdmin(parsed)
            }
            RequestedOperation::SuspendAdmin => {
                let Some(target_admin_id) = r.target_admin_id else {
                    return Err(DomainError::Internal(
                        "停止申請に target_admin_id が入っていない".into(),
                    ));
                };
                PermissionRequestTarget::SuspendAdmin {
                    target_admin_id: AdminId(target_admin_id),
                    target_summary: r.target_detail,
                }
            }
        };

        Ok(Some(LockedPermissionRequest {
            request_id: PermissionRequestId(r.request_id),
            requester_id: AdminId(r.requester_id),
            target,
            request_status: status,
            already_approved_by_me: r.already_approved_by_me,
        }))
    }

    async fn insert_approval(
        &mut self,
        request_id: PermissionRequestId,
        approver_id: AdminId,
        decided_at: DateTime<Utc>,
    ) -> DomainResult<()> {
        sqlx::query(
            "INSERT INTO request_approvals (approver_id, request_id, decided_at)
             VALUES ($1, $2, $3)",
        )
        .bind(approver_id.0)
        .bind(request_id.0)
        .bind(decided_at)
        .execute(&mut *self.tx)
        .await
        .map_err(|e| {
            if is_unique_violation(&e) {
                DomainError::Conflict("この申請はすでに承認済み".into())
            } else {
                db_err(e)
            }
        })?;
        Ok(())
    }

    async fn count_approvals(&mut self, request_id: PermissionRequestId) -> DomainResult<i64> {
        let (count,): (i64,) =
            sqlx::query_as("SELECT count(*) FROM request_approvals WHERE request_id = $1")
                .bind(request_id.0)
                .fetch_one(&mut *self.tx)
                .await
                .map_err(db_err)?;
        Ok(count)
    }

    async fn mark_executed_if_pending(
        &mut self,
        request_id: PermissionRequestId,
    ) -> DomainResult<bool> {
        let res = sqlx::query(
            "UPDATE admin_operation_permission_requests
                SET request_status = 2
              WHERE request_id = $1
                AND request_status = 1",
        )
        .bind(request_id.0)
        .execute(&mut *self.tx)
        .await
        .map_err(db_err)?;
        Ok(res.rows_affected() == 1)
    }

    async fn create_admin(
        &mut self,
        admin_name: &str,
        admin_email: &str,
        created_at: DateTime<Utc>,
    ) -> DomainResult<AdminId> {
        let row: (i64,) = sqlx::query_as(
            "INSERT INTO admins (admin_email, admin_name, admin_status, created_at)
             VALUES ($1, $2, 1, $3)
             RETURNING admin_id",
        )
        .bind(admin_email)
        .bind(admin_name)
        .bind(created_at)
        .fetch_one(&mut *self.tx)
        .await
        .map_err(|e| {
            if is_unique_violation(&e) {
                DomainError::Conflict("このメールアドレスはすでに管理者として登録されている".into())
            } else {
                db_err(e)
            }
        })?;
        Ok(AdminId(row.0))
    }

    async fn suspend_admin(&mut self, target_admin_id: AdminId) -> DomainResult<()> {
        sqlx::query("UPDATE admins SET admin_status = 2 WHERE admin_id = $1")
            .bind(target_admin_id.0)
            .execute(&mut *self.tx)
            .await
            .map_err(db_err)?;
        sqlx::query("DELETE FROM auto_login_tokens WHERE admin_id = $1")
            .bind(target_admin_id.0)
            .execute(&mut *self.tx)
            .await
            .map_err(db_err)?;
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
        sqlx::query(
            "INSERT INTO admin_operation_logs (admin_id, logged_at, operation, target_id, operation_detail)
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(admin_id.0)
        .bind(logged_at)
        .bind(operation.code())
        .bind(target_id)
        .bind(detail)
        .execute(&mut *self.tx)
        .await
        .map_err(db_err)?;
        Ok(())
    }

    async fn commit(self: Box<Self>) -> DomainResult<()> {
        self.tx.commit().await.map_err(db_err)?;
        Ok(())
    }
}

#[async_trait]
impl PermissionRequestRepo for PgPermissionRequestRepo {
    async fn create(&self, req: &NewPermissionRequest) -> DomainResult<PermissionRequestId> {
        let (operation_code, target_admin_id, target_detail) = match &req.target {
            PermissionRequestTarget::AddAdmin(target) => {
                let json = serde_json::to_string(target).map_err(|e| {
                    DomainError::Internal(format!("AddAdminTarget の JSON 変換に失敗: {e}"))
                })?;
                if json.chars().count() > 500 {
                    return Err(DomainError::Invalid("対象の内容が 500 文字を超えている".into()));
                }
                (RequestedOperation::AddAdmin.code(), None, json)
            }
            PermissionRequestTarget::SuspendAdmin { target_admin_id, target_summary } => {
                if target_summary.chars().count() > 500 {
                    return Err(DomainError::Invalid("対象の内容が 500 文字を超えている".into()));
                }
                (
                    RequestedOperation::SuspendAdmin.code(),
                    Some(target_admin_id.0),
                    target_summary.clone(),
                )
            }
        };

        let (request_id,): (i64,) = sqlx::query_as(
            "INSERT INTO admin_operation_permission_requests
                (requester_id, target_admin_id, requested_operation, target_detail, request_reason, requested_at, request_status)
             VALUES ($1, $2, $3, $4, $5, $6, 1)
             RETURNING request_id",
        )
        .bind(req.requester_id.0)
        .bind(target_admin_id)
        .bind(operation_code)
        .bind(&target_detail)
        .bind(&req.request_reason)
        .bind(req.requested_at)
        .fetch_one(&self.pool)
        .await
        .map_err(db_err)?;

        Ok(PermissionRequestId(request_id))
    }

    async fn list_pending_suspend_target_ids(&self) -> DomainResult<Vec<AdminId>> {
        let rows: Vec<(i64,)> = sqlx::query_as(
            "SELECT DISTINCT target_admin_id
               FROM admin_operation_permission_requests
              WHERE requested_operation = 2
                AND request_status = 1
                AND target_admin_id IS NOT NULL
              ORDER BY target_admin_id ASC",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;

        Ok(rows.into_iter().map(|(id,)| AdminId(id)).collect())
    }

    async fn list_by_others(&self, admin_id: AdminId) -> DomainResult<Vec<PermissionRequestItem>> {
        let rows = sqlx::query_as::<_, RequestListRow>(
            "SELECT r.request_id,
                    r.requester_id,
                    req_admin.admin_name AS requester_name,
                    r.requested_operation,
                    r.target_admin_id,
                    target_admin.admin_name AS target_admin_name_col,
                    target_admin.admin_email AS target_admin_email_col,
                    r.target_detail,
                    r.request_reason,
                    r.requested_at,
                    r.request_status,
                    (SELECT count(*) FROM request_approvals ra WHERE ra.request_id = r.request_id) AS approval_count,
                    EXISTS (
                        SELECT 1 FROM request_approvals ra
                         WHERE ra.request_id = r.request_id
                           AND ra.approver_id = $1
                    ) AS approved_by_me
               FROM admin_operation_permission_requests r
               JOIN admins req_admin ON req_admin.admin_id = r.requester_id
               LEFT JOIN admins target_admin ON target_admin.admin_id = r.target_admin_id
              WHERE r.requester_id <> $1
              ORDER BY r.requested_at DESC, r.request_id DESC",
        )
        .bind(admin_id.0)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;

        rows.into_iter().map(PermissionRequestItem::try_from).collect()
    }

    async fn list_by_requester(
        &self,
        admin_id: AdminId,
    ) -> DomainResult<Vec<PermissionRequestItem>> {
        let rows = sqlx::query_as::<_, RequestListRow>(
            "SELECT r.request_id,
                    r.requester_id,
                    req_admin.admin_name AS requester_name,
                    r.requested_operation,
                    r.target_admin_id,
                    target_admin.admin_name AS target_admin_name_col,
                    target_admin.admin_email AS target_admin_email_col,
                    r.target_detail,
                    r.request_reason,
                    r.requested_at,
                    r.request_status,
                    (SELECT count(*) FROM request_approvals ra WHERE ra.request_id = r.request_id) AS approval_count,
                    false AS approved_by_me
               FROM admin_operation_permission_requests r
               JOIN admins req_admin ON req_admin.admin_id = r.requester_id
               LEFT JOIN admins target_admin ON target_admin.admin_id = r.target_admin_id
              WHERE r.requester_id = $1
              ORDER BY r.requested_at DESC, r.request_id DESC",
        )
        .bind(admin_id.0)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;

        rows.into_iter().map(PermissionRequestItem::try_from).collect()
    }

    async fn begin_approval(&self) -> DomainResult<Box<dyn ApprovalTx>> {
        let tx = self.pool.begin().await.map_err(db_err)?;
        Ok(Box::new(PgApprovalTx { tx }))
    }
}
