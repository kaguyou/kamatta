//! ユーザー(エンティティ)と ユーザーDM の trait。
//! 利用停止は Googleアカウント、削除は世代ごとの ユーザー に持つ(ADR-0050)。
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::Serialize;

use crate::domain::error::DomainResult;
use crate::domain::google_account::UserStatus;

/// ユーザーID(`users.user_id`)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(transparent)]
pub struct UserId(pub i64);

/// ユーザーの利用状態(図の「利用中・利用停止中・削除済み」)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UserAccountState {
    /// 利用中(google_accounts.user_status = 1 かつ users.is_deleted = false)
    Active,
    /// 利用停止中(google_accounts.user_status = 2。削除より優先: ADR-0050)
    Suspended,
    /// 削除済み(google_accounts.user_status = 1 かつ users.is_deleted = true)
    Deleted,
}

impl UserAccountState {
    /// `google_accounts.user_status` と `users.is_deleted` から利用状態を決める。
    /// 停止は人(Googleアカウント)に付くため、削除済みでも停止中として扱う(ADR-0050)。
    pub fn from_flags(user_status: UserStatus, is_deleted: bool) -> Self {
        match (user_status, is_deleted) {
            (UserStatus::Suspended, _) => Self::Suspended,
            (UserStatus::Active, true) => Self::Deleted,
            (UserStatus::Active, false) => Self::Active,
        }
    }
}

/// 最新の世代のアカウント(sd01-25 の戻り値)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserAccount {
    pub user_id: UserId,
    pub generation: i32,
    pub state: UserAccountState,
}

/// sd32: 停止済みアカウント一覧の 1 行(Googleアカウントごとに 1 行、表示には最新世代を使う: product-specs/通報.md)。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SuspendedUserAccount {
    pub user_id: UserId,
    pub display_name: Option<String>,
    pub email: String,
    pub user_type: i32,
    pub student_number: Option<String>,
    pub generation: i32,
    pub suspend_reason: String,
    pub suspended_at: DateTime<Utc>,
}

/// sd32-9: 停止解除の結果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnsuspendOutcome {
    Unsuspended,
    NotFound,
    NotSuspended,
}

/// ユーザーDM。
#[async_trait]
pub trait UserRepo: Send + Sync {
    /// sd01-6: ユーザーの利用状態を取得する(ユーザーID)。
    async fn find_state(&self, user_id: UserId) -> DomainResult<Option<UserAccountState>>;

    /// sd01-25: 最新の世代のアカウントを取得する(GoogleアカウントID)。
    async fn find_latest_by_google_account(
        &self,
        google_account_id: &str,
    ) -> DomainResult<Option<UserAccount>>;

    /// sd32-3: 停止中のアカウントを取得する(Googleアカウントごとに 1 行、最新世代のユーザーID を返す)。
    async fn list_suspended(&self) -> DomainResult<Vec<SuspendedUserAccount>>;

    /// sd32-9: 指定したユーザーID の人(Googleアカウント)を利用中に戻し、停止理由と停止日時を消す。
    async fn unsuspend_by_user_id(&self, user_id: UserId) -> DomainResult<UnsuspendOutcome>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 停止は削除より優先される() {
        assert_eq!(
            UserAccountState::from_flags(UserStatus::Active, false),
            UserAccountState::Active
        );
        assert_eq!(
            UserAccountState::from_flags(UserStatus::Active, true),
            UserAccountState::Deleted
        );
        assert_eq!(
            UserAccountState::from_flags(UserStatus::Suspended, false),
            UserAccountState::Suspended
        );
        assert_eq!(
            UserAccountState::from_flags(UserStatus::Suspended, true),
            UserAccountState::Suspended
        );
    }
}
