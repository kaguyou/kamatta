//! ユーザー操作ログ(エンティティ)と ユーザー操作ログDM の trait。
//! 操作種別の一覧は docs/design-docs/user-operation-types.md。
use async_trait::async_trait;
use chrono::{DateTime, Utc};

use crate::domain::error::DomainResult;
use crate::domain::user::UserId;

/// ユーザー操作種別(`user_operation_logs.operation`)。
/// docs/design-docs/user-operation-types.md と番号を揃える。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum UserOperation {
    /// 1: ログイン(sd01-31)
    Login = 1,
    /// 2: 自動ログイン(sd01-9)
    AutoLogin = 2,
    /// 3: アカウント新規登録(sd02-27・sd02-91 の新規作成)
    Register = 3,
    /// 4: アカウント復活(sd02-91 の復活)
    RestoreAccount = 4,
    /// 5: ログアウト(sd23-41)
    Logout = 5,
    /// 6: アカウント削除(sd23-105)
    DeleteAccount = 6,
}

impl UserOperation {
    pub fn code(self) -> i32 {
        self as i32
    }
}

/// ユーザー操作ログDM。
#[async_trait]
pub trait UserOperationLogRepo: Send + Sync {
    /// ユーザーの操作を 1 行記録する(sd01-9・sd01-31・sd02-27・sd02-91・sd23-41・sd23-105)。
    async fn record(
        &self,
        user_id: UserId,
        operation: UserOperation,
        detail: Option<&str>,
        logged_at: DateTime<Utc>,
    ) -> DomainResult<()>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 操作種別の番号が仕様と一致する() {
        assert_eq!(UserOperation::Login.code(), 1);
        assert_eq!(UserOperation::AutoLogin.code(), 2);
        assert_eq!(UserOperation::Register.code(), 3);
        assert_eq!(UserOperation::RestoreAccount.code(), 4);
        assert_eq!(UserOperation::Logout.code(), 5);
        assert_eq!(UserOperation::DeleteAccount.code(), 6);
    }
}
