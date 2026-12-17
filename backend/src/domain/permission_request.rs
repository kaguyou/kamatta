//! 管理操作権限申請(エンティティ)・申請承認記録 と各 DM の trait。
//! 仕様: product-specs/管理者.md(ADR-0042・ADR-0049・ADR-0052・ADR-0065)。
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::domain::admin_operation_log::AdminOperation;
use crate::domain::auto_login_token::AdminId;
use crate::domain::error::{DomainError, DomainResult};

/// 申請ID(`admin_operation_permission_requests.request_id`)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(transparent)]
pub struct PermissionRequestId(pub i64);

/// 申請操作種別(`requested_operation`: 1 = 管理者アカウント作成、2 = 管理者アカウント停止)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RequestedOperation {
    AddAdmin = 1,
    SuspendAdmin = 2,
}

impl RequestedOperation {
    pub fn code(self) -> i32 {
        self as i32
    }
}

impl TryFrom<i32> for RequestedOperation {
    type Error = DomainError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::AddAdmin),
            2 => Ok(Self::SuspendAdmin),
            other => Err(DomainError::Internal(format!(
                "admin_operation_permission_requests.requested_operation が想定外: {other}"
            ))),
        }
    }
}

/// 権限申請のステータス(`request_status`: 1 = 承認待ち、2 = 実行済み)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PermissionRequestStatus {
    Pending = 1,
    Executed = 2,
}

impl PermissionRequestStatus {
    pub fn code(self) -> i32 {
        self as i32
    }
}

impl TryFrom<i32> for PermissionRequestStatus {
    type Error = DomainError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::Pending),
            2 => Ok(Self::Executed),
            other => Err(DomainError::Internal(format!(
                "admin_operation_permission_requests.request_status が想定外: {other}"
            ))),
        }
    }
}

/// 管理者追加申請の対象情報(`target_detail` に JSON で保存する: ADR-0065)。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AddAdminTarget {
    pub admin_name: String,
    pub admin_email: String,
}

/// 権限申請の対象。DB の `ck_admin_operation_permission_requests_target` と対応する。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PermissionRequestTarget {
    AddAdmin(AddAdminTarget),
    SuspendAdmin { target_admin_id: AdminId, target_summary: String },
}

impl PermissionRequestTarget {
    pub fn operation(&self) -> RequestedOperation {
        match self {
            Self::AddAdmin(_) => RequestedOperation::AddAdmin,
            Self::SuspendAdmin { .. } => RequestedOperation::SuspendAdmin,
        }
    }
}

/// 新規作成する権限申請。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewPermissionRequest {
    pub requester_id: AdminId,
    pub target: PermissionRequestTarget,
    pub request_reason: String,
    pub requested_at: DateTime<Utc>,
}

/// sd33: 権限申請一覧の 1 行。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PermissionRequestItem {
    pub request_id: PermissionRequestId,
    pub requester_id: AdminId,
    pub requester_name: String,
    pub requested_operation: RequestedOperation,
    pub target_admin_id: Option<AdminId>,
    pub target_admin_name: Option<String>,
    pub target_admin_email: Option<String>,
    pub target_detail: String,
    pub request_reason: String,
    pub requested_at: DateTime<Utc>,
    pub request_status: PermissionRequestStatus,
    pub approval_count: i64,
    pub approved_by_me: bool,
}

/// sd33: 行ロック付きで読み出した承認対象申請。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LockedPermissionRequest {
    pub request_id: PermissionRequestId,
    pub requester_id: AdminId,
    pub target: PermissionRequestTarget,
    pub request_status: PermissionRequestStatus,
    pub already_approved_by_me: bool,
}

/// sd33: 承認結果。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ApproveOutcome {
    pub request_id: PermissionRequestId,
    pub approval_count: i64,
    pub request_status: PermissionRequestStatus,
    pub executed: bool,
}

/// sd30・sd31: 申請理由を検証する(`request_reason` は VARCHAR(500))。
pub fn validate_request_reason(raw: &str) -> DomainResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(DomainError::Invalid("申請理由を入力する必要がある".into()));
    }
    if trimmed.chars().count() > 500 {
        return Err(DomainError::Invalid("申請理由は 500 文字以内で入力する必要がある".into()));
    }
    Ok(trimmed.to_string())
}

/// sd33: 権限申請の承認と自動実行を 1 トランザクション・行ロックで実行するための操作境界(ADR-0086 の形 2)。
/// 図(`classdiag/dm.puml`)では、申請の行ロック・実行済みは管理操作権限申請DM、承認の登録・承認数は申請承認記録DM、
/// 管理者の登録・停止は管理者DM、ログは管理者操作ログDM の仕事。承認数で実行するかを app が決めるので 1 つの trait にした。
/// 業務判断は `app` に置き、SQL のみ `infra` が実装する(ARCHITECTURE.md §2)。
#[async_trait]
pub trait ApprovalTx: Send {
    /// sd33-20〜22: 行ロック(`FOR UPDATE`)付きで申請と承認者の承認済み有無を取得する。
    async fn lock_request(
        &mut self,
        request_id: PermissionRequestId,
        approver_id: AdminId,
    ) -> DomainResult<Option<LockedPermissionRequest>>;

    /// sd33-23〜25: 申請承認記録を登録する。
    async fn insert_approval(
        &mut self,
        request_id: PermissionRequestId,
        approver_id: AdminId,
        decided_at: DateTime<Utc>,
    ) -> DomainResult<()>;

    /// sd33-26〜28: 承認数を数える。
    async fn count_approvals(&mut self, request_id: PermissionRequestId) -> DomainResult<i64>;

    /// sd33-29〜31: 承認待ちの行だけ実行済みにする(更新できた件数が 1 なら true)。
    async fn mark_executed_if_pending(
        &mut self,
        request_id: PermissionRequestId,
    ) -> DomainResult<bool>;

    /// sd33-32〜34: 管理者アカウントを登録する(名前・メールアドレス、権限なし: ADR-0049)。
    async fn create_admin(
        &mut self,
        admin_name: &str,
        admin_email: &str,
        created_at: DateTime<Utc>,
    ) -> DomainResult<AdminId>;

    /// sd33-35〜37: 管理者アカウントを停止中にする(既存トークンも失効させる)。
    async fn suspend_admin(&mut self, target_admin_id: AdminId) -> DomainResult<()>;

    /// sd33-38〜40: 申請の承認と操作の実行を管理者操作ログに記録する。
    async fn record_admin_log(
        &mut self,
        admin_id: AdminId,
        operation: AdminOperation,
        target_id: i64,
        detail: Option<&str>,
        logged_at: DateTime<Utc>,
    ) -> DomainResult<()>;

    /// トランザクションを確定する。呼ばずにドロップした場合はロールバックされる。
    async fn commit(self: Box<Self>) -> DomainResult<()>;
}

/// 管理操作権限申請DM・申請承認記録DM。
#[async_trait]
pub trait PermissionRequestRepo: Send + Sync {
    /// sd30-15・sd31-9: 管理操作権限申請を登録する。
    async fn create(&self, req: &NewPermissionRequest) -> DomainResult<PermissionRequestId>;

    /// sd30-6: 停止申請中(承認待ち)の管理者ID一覧を取得する。
    async fn list_pending_suspend_target_ids(&self) -> DomainResult<Vec<AdminId>>;

    /// sd33-3〜8: 自分以外の管理者の申請一覧と自分の承認状況を取得する。
    async fn list_by_others(&self, admin_id: AdminId) -> DomainResult<Vec<PermissionRequestItem>>;

    /// sd33-12〜14: 自分の申請一覧を取得する。
    async fn list_by_requester(
        &self,
        admin_id: AdminId,
    ) -> DomainResult<Vec<PermissionRequestItem>>;

    /// sd33-19: 承認用トランザクションを開始する。
    async fn begin_approval(&self) -> DomainResult<Box<dyn ApprovalTx>>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 申請操作種別とステータスの番号を変換できる() {
        assert_eq!(RequestedOperation::try_from(1).expect("add"), RequestedOperation::AddAdmin);
        assert_eq!(
            RequestedOperation::try_from(2).expect("suspend"),
            RequestedOperation::SuspendAdmin
        );
        assert!(RequestedOperation::try_from(3).is_err());

        assert_eq!(
            PermissionRequestStatus::try_from(1).expect("pending"),
            PermissionRequestStatus::Pending
        );
        assert_eq!(
            PermissionRequestStatus::try_from(2).expect("executed"),
            PermissionRequestStatus::Executed
        );
        assert!(PermissionRequestStatus::try_from(0).is_err());
    }

    #[test]
    fn 申請理由は空と500文字超を弾く() {
        assert_eq!(validate_request_reason("  新任のため  ").expect("ok"), "新任のため");
        assert!(validate_request_reason("   ").is_err());
        assert!(validate_request_reason(&"あ".repeat(501)).is_err());
    }
}
