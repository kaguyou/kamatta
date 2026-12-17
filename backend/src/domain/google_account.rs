//! Googleアカウント(エンティティ)と GoogleアカウントDM の trait。
//! 利用停止(user_status)は Googleアカウント に持つ(ADR-0050)。
use async_trait::async_trait;

use crate::domain::error::{DomainError, DomainResult};

/// Googleアカウント が持つユーザーとしての利用状態(1 = 利用中、2 = 利用停止中、ADR-0050)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum UserStatus {
    Active = 1,
    Suspended = 2,
}

impl TryFrom<i32> for UserStatus {
    type Error = DomainError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::Active),
            2 => Ok(Self::Suspended),
            other => {
                Err(DomainError::Internal(format!("google_accounts.user_status が想定外: {other}")))
            }
        }
    }
}

/// Googleアカウント(`google_accounts` 表)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoogleAccount {
    pub google_account_id: String,
    pub google_email: String,
    pub user_status: UserStatus,
}

/// GoogleアカウントDM。
#[async_trait]
pub trait GoogleAccountRepo: Send + Sync {
    /// sd01-22・sd02-8・sd23-9・sd24-13: Googleアカウントを取得する(GoogleアカウントID)。
    async fn find_by_id(&self, google_account_id: &str) -> DomainResult<Option<GoogleAccount>>;

    /// sd02-15: Googleアカウントを登録する(GoogleアカウントID・メールアドレス)。
    /// 既定の利用状態は 1(利用中)。
    async fn insert(&self, google_account_id: &str, google_email: &str) -> DomainResult<()>;

    /// sd24-16: Googleアカウントを登録する(すでにあれば何もしない)。
    async fn insert_if_absent(
        &self,
        google_account_id: &str,
        google_email: &str,
    ) -> DomainResult<()>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ユーザー状態の番号を変換できる() {
        assert_eq!(UserStatus::try_from(1).expect("active"), UserStatus::Active);
        assert_eq!(UserStatus::try_from(2).expect("suspended"), UserStatus::Suspended);
        assert!(UserStatus::try_from(0).is_err());
        assert!(UserStatus::try_from(3).is_err());
    }
}
