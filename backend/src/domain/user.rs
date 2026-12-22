//! ユーザー(エンティティ)と ユーザーDM の trait。
//! 利用停止は Googleアカウント、削除は世代ごとの ユーザー に持つ(ADR-0050)。
//! 区分(学生/教職員)と学籍番号はメールアドレスのローカル部から自動判定する(ADR-0017・ADR-0026)。
use async_trait::async_trait;
use chrono::{DateTime, TimeDelta, Utc};
use serde::Serialize;

use crate::domain::error::{DomainError, DomainResult};
use crate::domain::google_account::{GoogleAccountId, UserStatus};

/// 削除したアカウントを復元できる日数(sd02・ARCHITECTURE.md §5)。
pub const ACCOUNT_RESTORE_DAYS: i64 = 30;

/// ユーザーID(`users.user_id`)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(transparent)]
pub struct UserId(pub i64);

/// ユーザー区分(`users.user_type`: 1=学生、2=教職員、ADR-0026)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[repr(i32)]
pub enum UserType {
    Student = 1,
    Staff = 2,
}

impl UserType {
    pub fn code(self) -> i32 {
        self as i32
    }
}

impl TryFrom<i32> for UserType {
    type Error = DomainError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::Student),
            2 => Ok(Self::Staff),
            other => Err(DomainError::Internal(format!("users.user_type が想定外: {other}"))),
        }
    }
}

/// sd02-7(ADR-0017・ADR-0026): メールアドレスのローカル部から区分と学籍番号を判定する。
///
/// 学籍番号の形: 英字 1 文字・数字 3 文字・英字 1 文字・数字 4 文字(例: `a024c0001`)。
/// 大文字は小文字にしてから見る。DB の `ck_users_student_number` と同じ形(product-specs/アカウントと設定.md)。
///
/// 上記に一致すれば学生(小文字に正規化した学籍番号つき)、それ以外は教職員(学籍番号なし)。
pub fn classify_email(email: &str) -> (UserType, Option<String>) {
    let local = email.split('@').next().unwrap_or("").trim().to_ascii_lowercase();
    if is_student_number_shape(&local) {
        (UserType::Student, Some(local))
    } else {
        (UserType::Staff, None)
    }
}

fn is_student_number_shape(local: &str) -> bool {
    let b = local.as_bytes();
    b.len() == 9
        && b[0].is_ascii_lowercase()
        && b[1..4].iter().all(u8::is_ascii_digit)
        && b[4].is_ascii_lowercase()
        && b[5..9].iter().all(u8::is_ascii_digit)
}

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

/// 最新の世代のアカウント(sd01-25・sd02-11 の戻り値)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserAccount {
    pub user_id: UserId,
    pub generation: i32,
    pub state: UserAccountState,
    pub deleted_at: Option<DateTime<Utc>>,
}

impl UserAccount {
    /// 削除済みアカウントの復元期限(削除日時 + 30 日)。
    pub fn restore_deadline(&self) -> Option<DateTime<Utc>> {
        self.deleted_at.map(|d| d + TimeDelta::days(ACCOUNT_RESTORE_DAYS))
    }

    /// 削除から 30 日以内(復元可能)かどうか。境界ちょうどは「30 日以内」に含める。
    pub fn is_within_restore_window(&self, now: DateTime<Utc>) -> bool {
        self.restore_deadline().is_some_and(|deadline| now <= deadline)
    }
}

/// 設定画面などで参照する ユーザー の行(sd23-3)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserRecord {
    pub user_id: UserId,
    pub google_account_id: GoogleAccountId,
    pub generation: i32,
    pub user_type: UserType,
    pub student_number: Option<String>,
    pub notify_on: bool,
}

/// 新規登録する ユーザー の情報(sd02-18・82)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewUser {
    pub google_account_id: GoogleAccountId,
    pub generation: i32,
    pub user_type: UserType,
    pub student_number: Option<String>,
    pub notify_on: bool,
    pub created_at: DateTime<Utc>,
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

/// ユーザーDM。
#[async_trait]
pub trait UserRepo: Send + Sync {
    /// sd01-6: ユーザーの利用状態を取得する(ユーザーID)。
    async fn find_state(&self, user_id: UserId) -> DomainResult<Option<UserAccountState>>;

    /// sd01-25・sd02-11: 最新の世代のアカウントを取得する(GoogleアカウントID)。
    async fn find_latest_by_google_account(
        &self,
        google_account_id: GoogleAccountId,
    ) -> DomainResult<Option<UserAccount>>;

    /// sd23-3: ユーザーを取得する(ユーザーID)。
    async fn find_by_id(&self, user_id: UserId) -> DomainResult<Option<UserRecord>>;

    /// sd02-18・82: アカウントを登録する(世代番号・区分・学籍番号)。
    /// 登録のユースケースはプロフィールも一緒に作るので、これではなく
    /// `AccountLifecycleRepo::create_user_with_profile` を使う(ADR-0086)。
    async fn insert(&self, new_user: &NewUser) -> DomainResult<UserId>;

    /// sd23-21: 通知のオン・オフ(全体)を更新する。
    async fn update_notify_on(&self, user_id: UserId, notify_on: bool) -> DomainResult<()>;

    /// sd32-3: 停止中のアカウントを取得する(Googleアカウントごとに 1 行、最新世代のユーザーID を返す)。
    async fn list_suspended(&self) -> DomainResult<Vec<SuspendedUserAccount>>;

    /// sd32-9: 指定したユーザーID の人(Googleアカウント)を利用中に戻し、停止理由と停止日時を消す。
    /// 停止中の行だけを書き換え(同時に解除されたときの二重更新を防ぐ)、書き換えたら `true` を返す。
    /// 停止中でないときにどう断るかは app が決める(infra/AGENTS.md)。
    async fn unsuspend_by_user_id(&self, user_id: UserId) -> DomainResult<bool>;
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone;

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

    #[test]
    fn メールアドレスから学生と教職員を自動判定できる() {
        assert_eq!(
            classify_email("a024c0001@g.neec.ac.jp"),
            (UserType::Student, Some("a024c0001".into()))
        );
        assert_eq!(
            classify_email("A024C0099@g.neec.ac.jp"),
            (UserType::Student, Some("a024c0099".into()))
        );

        assert_eq!(classify_email("tanakataro@g.neec.ac.jp"), (UserType::Staff, None));
        assert_eq!(classify_email("dev-admin@g.neec.ac.jp"), (UserType::Staff, None));
        assert_eq!(classify_email("taro.tanaka@g.neec.ac.jp"), (UserType::Staff, None));
        assert_eq!(classify_email("u1@g.neec.ac.jp"), (UserType::Staff, None));
        assert_eq!(classify_email("staff1@g.neec.ac.jp"), (UserType::Staff, None));
        // 英小文字と数字で数字が 4 つ以上でも、学籍番号の形でなければ教職員(前の判定では学生になっていた)
        assert_eq!(classify_email("c0123456@g.neec.ac.jp"), (UserType::Staff, None));
        assert_eq!(classify_email("tanaka2024@g.neec.ac.jp"), (UserType::Staff, None));
        assert_eq!(classify_email("kyomu1234@g.neec.ac.jp"), (UserType::Staff, None));
        // 1 文字多い・少ない、英字と数字の位置が違う
        assert_eq!(classify_email("a024c00010@g.neec.ac.jp"), (UserType::Staff, None));
        assert_eq!(classify_email("a024c001@g.neec.ac.jp"), (UserType::Staff, None));
        assert_eq!(classify_email("a0240c001@g.neec.ac.jp"), (UserType::Staff, None));
        assert_eq!(classify_email("1024c0001@g.neec.ac.jp"), (UserType::Staff, None));
        assert_eq!(classify_email("a024c000a@g.neec.ac.jp"), (UserType::Staff, None));
    }

    #[test]
    fn 削除後30日以内と30日超を境界まで正しく判定できる() {
        let deleted = Utc.with_ymd_and_hms(2026, 12, 1, 0, 0, 0).single().expect("valid");
        let acc = UserAccount {
            user_id: UserId(1),
            generation: 1,
            state: UserAccountState::Deleted,
            deleted_at: Some(deleted),
        };
        assert!(acc.is_within_restore_window(deleted + TimeDelta::days(30)));
        assert!(
            !acc.is_within_restore_window(deleted + TimeDelta::days(30) + TimeDelta::seconds(1))
        );
    }
}
