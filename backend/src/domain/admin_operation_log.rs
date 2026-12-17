//! 管理者操作ログ(エンティティ)と 管理者操作ログDM の trait。
//! 操作種別 1〜13 と対象の表は docs/design-docs/admin-operation-log-targets.md(ADR-0051)に一致させる。
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::Serialize;

use crate::domain::auto_login_token::AdminId;
use crate::domain::error::{DomainError, DomainResult};

/// 管理者操作種別(`admin_operation_logs.operation`: 1〜13)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum AdminOperation {
    /// 1: ログイン(sd24, 対象=自分の管理者ID)
    Login = 1,
    /// 2: ログアウト(sd34, 対象=自分の管理者ID)
    Logout = 2,
    /// 3: プロフィールの編集(sd35, 対象=自分の管理者ID)
    EditProfile = 3,
    /// 4: 管理者の追加申請(sd31, 対象=申請ID)
    RequestAddAdmin = 4,
    /// 5: 管理者の停止申請(sd30, 対象=申請ID)
    RequestSuspendAdmin = 5,
    /// 6: 申請の承認と操作の実行(sd33, 対象=申請ID)
    ApproveAndExecuteRequest = 6,
    /// 7: アカウントの停止(sd26, 対象=ユーザーID)
    SuspendUser = 7,
    /// 8: アカウントの停止解除(sd32, 対象=ユーザーID)
    UnsuspendUser = 8,
    /// 9: 通報の対応(sd26, 対象=通報ID)
    CloseReport = 9,
    /// 10: 投稿の削除(sd41, 対象=投稿ID)
    DeletePost = 10,
    /// 11: イベントの削除(sd40, 対象=イベントID)
    DeleteEvent = 11,
    /// 12: 施設利用予定の削除(sd37, 対象=施設利用予定ID)
    DeleteFacilityUsePlan = 12,
    /// 13: 混雑度の削除(sd37, 対象=ユーザーID)
    DeleteCongestionStatus = 13,
}

impl AdminOperation {
    pub fn code(self) -> i32 {
        self as i32
    }

    /// 画面表示用の日本語ラベル(`docs/design-docs/admin-operation-log-targets.md`)。
    pub fn label(self) -> &'static str {
        match self {
            Self::Login => "ログイン",
            Self::Logout => "ログアウト",
            Self::EditProfile => "プロフィールの編集",
            Self::RequestAddAdmin => "管理者の追加申請",
            Self::RequestSuspendAdmin => "管理者の停止申請",
            Self::ApproveAndExecuteRequest => "申請の承認と操作の実行",
            Self::SuspendUser => "アカウントの停止",
            Self::UnsuspendUser => "アカウントの停止解除",
            Self::CloseReport => "通報の対応",
            Self::DeletePost => "投稿の削除",
            Self::DeleteEvent => "イベントの削除",
            Self::DeleteFacilityUsePlan => "施設利用予定の削除",
            Self::DeleteCongestionStatus => "混雑度の削除",
        }
    }

    /// 種別から一意に決まる対象テーブル識別子(`docs/design-docs/admin-operation-log-targets.md`)。
    pub fn target_type(self) -> &'static str {
        match self {
            Self::Login | Self::Logout | Self::EditProfile => "admin",
            Self::RequestAddAdmin | Self::RequestSuspendAdmin | Self::ApproveAndExecuteRequest => {
                "permission_request"
            }
            Self::SuspendUser | Self::UnsuspendUser | Self::DeleteCongestionStatus => "user",
            Self::CloseReport => "report",
            Self::DeletePost => "post",
            Self::DeleteEvent => "event",
            Self::DeleteFacilityUsePlan => "facility_use_plan",
        }
    }
}

impl TryFrom<i32> for AdminOperation {
    type Error = DomainError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::Login),
            2 => Ok(Self::Logout),
            3 => Ok(Self::EditProfile),
            4 => Ok(Self::RequestAddAdmin),
            5 => Ok(Self::RequestSuspendAdmin),
            6 => Ok(Self::ApproveAndExecuteRequest),
            7 => Ok(Self::SuspendUser),
            8 => Ok(Self::UnsuspendUser),
            9 => Ok(Self::CloseReport),
            10 => Ok(Self::DeletePost),
            11 => Ok(Self::DeleteEvent),
            12 => Ok(Self::DeleteFacilityUsePlan),
            13 => Ok(Self::DeleteCongestionStatus),
            other => Err(DomainError::Internal(format!(
                "admin_operation_logs.operation が想定外: {other}"
            ))),
        }
    }
}

/// sd29: 管理者操作ログの 1 行。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AdminOperationLogEntry {
    pub log_id: i64,
    pub admin_id: AdminId,
    pub admin_name: String,
    pub admin_email: String,
    pub logged_at: DateTime<Utc>,
    pub operation: i32,
    pub operation_label: String,
    pub target_type: String,
    pub target_id: i64,
    pub operation_detail: Option<String>,
}

/// 管理者操作ログDM。
#[async_trait]
pub trait AdminOperationLogRepo: Send + Sync {
    /// 管理者の操作を 1 行記録する(target_id は必須: ADR-0051)。
    async fn record(
        &self,
        admin_id: AdminId,
        operation: AdminOperation,
        target_id: i64,
        detail: Option<&str>,
        logged_at: DateTime<Utc>,
    ) -> DomainResult<()>;

    /// sd29-9: 管理者の操作ログを新しい順に取得する。
    async fn list_recent(
        &self,
        limit: i64,
        offset: i64,
    ) -> DomainResult<Vec<AdminOperationLogEntry>>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 管理者操作種別_1_から_13_が仕様と一致する() {
        for code in 1..=13 {
            let op = AdminOperation::try_from(code).expect("valid code");
            assert_eq!(op.code(), code);
            assert!(!op.label().is_empty());
            assert!(!op.target_type().is_empty());
        }
        assert!(AdminOperation::try_from(0).is_err());
        assert!(AdminOperation::try_from(14).is_err());

        assert_eq!(AdminOperation::Login.target_type(), "admin");
        assert_eq!(AdminOperation::RequestAddAdmin.target_type(), "permission_request");
        assert_eq!(AdminOperation::UnsuspendUser.target_type(), "user");
        assert_eq!(AdminOperation::DeleteCongestionStatus.target_type(), "user");
    }
}
