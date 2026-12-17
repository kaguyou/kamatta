//! sd23 設定画面ctl のユースケース(設定を取得する・全体の通知を更新する・通知の種類の設定を更新する・ログアウトする・アカウントを削除する)。
use std::sync::Arc;

use crate::domain::account_lifecycle::AccountLifecycleRepo;
use crate::domain::auto_login_token::{AutoLoginTokenRepo, TokenHasher};
use crate::domain::clock::Clock;
use crate::domain::error::{DomainError, DomainResult};
use crate::domain::google_account::GoogleAccountRepo;
use crate::domain::notification_setting::{NotificationKind, NotificationTypeSettingRepo};
use crate::domain::profile::ProfileRepo;
use crate::domain::settings::{
    DeleteAccountOutcome, LogoutOutcome, NotificationKindUpdated, NotifyOnUpdated, UserSettings,
};
use crate::domain::user::{UserId, UserRepo};
use crate::domain::user_operation_log::{UserOperation, UserOperationLogRepo};

/// sd23(設定)が使う外部依存。`entry` が具体を組み立てて渡す。
#[derive(Clone)]
pub struct SettingsDeps {
    pub users: Arc<dyn UserRepo>,
    pub profiles: Arc<dyn ProfileRepo>,
    pub google_accounts: Arc<dyn GoogleAccountRepo>,
    pub notification_type_settings: Arc<dyn NotificationTypeSettingRepo>,
    pub account_lifecycle: Arc<dyn AccountLifecycleRepo>,
    pub auto_login_tokens: Arc<dyn AutoLoginTokenRepo>,
    pub user_operation_logs: Arc<dyn UserOperationLogRepo>,
    pub clock: Arc<dyn Clock>,
    pub token_hasher: Arc<dyn TokenHasher>,
}

/// sd23-2〜18: 設定を取得する()。
pub async fn get_settings(deps: &SettingsDeps, user_id: UserId) -> DomainResult<UserSettings> {
    // sd23-3〜5: ユーザーを取得する()
    let user = deps.users.find_by_id(user_id).await?.ok_or(DomainError::NotFound)?;
    // sd23-6〜8: プロフィールを取得する()
    let profile =
        deps.profiles.find_summary_by_user_id(user_id).await?.ok_or(DomainError::NotFound)?;
    // sd23-9〜11: Googleアカウントを取得する()
    let google_account = deps
        .google_accounts
        .find_by_id(user.google_account_id)
        .await?
        .ok_or(DomainError::NotFound)?;
    // sd23-12〜14: 通知種別設定を取得する(行があればオフ、無ければオン)
    let disabled_notification_kinds =
        deps.notification_type_settings.find_disabled_kinds(user_id).await?;

    Ok(UserSettings {
        user_id,
        display_name: profile.display_name,
        user_type: user.user_type,
        college: profile.college,
        department_name: profile.department_name,
        grade: profile.grade,
        email: google_account.google_email,
        notify_on: user.notify_on,
        disabled_notification_kinds,
    })
}

/// sd23-20〜24: 全体の通知を更新する(オン・オフ)。
/// 全体をオフにしても種類ごとの設定は消さず、オンに戻すと元に戻る(product-specs/通知.md)。
pub async fn update_global_notifications(
    deps: &SettingsDeps,
    user_id: UserId,
    notify_on: bool,
) -> DomainResult<NotifyOnUpdated> {
    // sd23-21〜23: 通知のオン・オフを更新する()
    deps.users.update_notify_on(user_id, notify_on).await?;
    Ok(NotifyOnUpdated { notify_on })
}

/// sd23-26〜32: 通知の種類の設定を更新する(種別・オン・オフ)。
/// オフにした種類だけ行を登録し、オンにしたら行を削除する(ADR-0052・product-specs/通知.md)。
pub async fn update_notification_kind(
    deps: &SettingsDeps,
    user_id: UserId,
    kind_code: i32,
    enabled: bool,
) -> DomainResult<NotificationKindUpdated> {
    let kind = NotificationKind::try_from(kind_code)?;
    if enabled {
        // sd23-30〜31: オンにした場合 → 通知種別設定を削除する(種別)
        deps.notification_type_settings.enable_kind(user_id, kind).await?;
    } else {
        // sd23-27〜29: オフにした場合 → 通知種別設定を登録する(種別)
        deps.notification_type_settings.disable_kind(user_id, kind).await?;
    }
    Ok(NotificationKindUpdated { kind, enabled })
}

/// sd23-38〜44: ログアウトする()。
/// 今回のリクエストで使った自動ログイントークンを削除し、ログアウトを記録する。
pub async fn logout(
    deps: &SettingsDeps,
    user_id: UserId,
    raw_token: &str,
) -> DomainResult<LogoutOutcome> {
    // sd23-39〜40: 自動ログイントークンを削除する()
    let token_hash = deps.token_hasher.hash(raw_token);
    deps.auto_login_tokens.delete_by_hash(&token_hash).await?;
    // sd23-41〜43: ログアウトを記録する()
    deps.user_operation_logs.record(user_id, UserOperation::Logout, None, deps.clock.now()).await?;
    Ok(LogoutOutcome { status: "logged_out" })
}

/// sd23-50〜111: アカウントを削除する()。
/// ユーザーに紐づく全データを同じ削除日時で論理削除し、操作ログを記録し、全トークンを削除する。
pub async fn delete_account(
    deps: &SettingsDeps,
    user_id: UserId,
) -> DomainResult<DeleteAccountOutcome> {
    let now = deps.clock.now();
    // sd23-51〜104: 投稿・いいね・共有・投票・DM・イベント・参加・お知らせ・質問・予定・フォロー・ユーザーを論理削除
    deps.account_lifecycle.soft_delete_user_data(user_id, now).await?;
    // sd23-105〜107: アカウントの削除を記録する()
    deps.user_operation_logs.record(user_id, UserOperation::DeleteAccount, None, now).await?;
    // sd23-108〜110: ログアウトする() → 自動ログイントークンを削除する(全端末分)
    deps.auto_login_tokens.delete_all_by_user(user_id).await?;
    Ok(DeleteAccountOutcome { status: "deleted" })
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeSet, HashMap};
    use std::sync::Mutex;

    use async_trait::async_trait;
    use chrono::{DateTime, TimeZone, Utc};

    use super::*;
    use crate::domain::account_lifecycle::{AccountDeletionSummary, AccountRestoreSummary};
    use crate::domain::auto_login_token::{AutoLoginToken, Principal, TokenHash};
    use crate::domain::department::DepartmentId;
    use crate::domain::google_account::{GoogleAccount, GoogleAccountId, UserStatus};
    use crate::domain::profile::ProfileSummary;
    use crate::domain::user::{
        NewUser, SuspendedUserAccount, UserAccount, UserAccountState, UserRecord, UserType,
    };
    use crate::domain::user_operation_log::UserOperationLogEntry;

    struct FixedClock(DateTime<Utc>);
    impl Clock for FixedClock {
        fn now(&self) -> DateTime<Utc> {
            self.0
        }
    }

    struct FakeTokenHasher;
    impl TokenHasher for FakeTokenHasher {
        fn hash(&self, raw_token: &str) -> TokenHash {
            let mut acc: u128 = 0xcbf29ce484222325;
            for b in raw_token.bytes() {
                acc = acc.wrapping_mul(0x100000001b3) ^ u128::from(b);
            }
            TokenHash::new(format!("{acc:032x}{acc:032x}")).expect("hash")
        }
    }

    #[derive(Default)]
    struct FakeUserRepo(Mutex<HashMap<UserId, UserRecord>>);
    #[async_trait]
    impl UserRepo for FakeUserRepo {
        async fn find_state(&self, _user_id: UserId) -> DomainResult<Option<UserAccountState>> {
            Ok(None)
        }
        async fn find_latest_by_google_account(
            &self,
            _google_account_id: GoogleAccountId,
        ) -> DomainResult<Option<UserAccount>> {
            Ok(None)
        }
        async fn find_by_id(&self, user_id: UserId) -> DomainResult<Option<UserRecord>> {
            Ok(self.0.lock().expect("u").get(&user_id).cloned())
        }
        async fn insert(&self, _new_user: &NewUser) -> DomainResult<UserId> {
            Ok(UserId(1))
        }
        async fn update_notify_on(&self, user_id: UserId, notify_on: bool) -> DomainResult<()> {
            if let Some(u) = self.0.lock().expect("u").get_mut(&user_id) {
                u.notify_on = notify_on;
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

    #[derive(Default)]
    struct FakeProfileRepo(Mutex<HashMap<UserId, ProfileSummary>>);
    #[async_trait]
    impl ProfileRepo for FakeProfileRepo {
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
            user_id: UserId,
        ) -> DomainResult<Option<ProfileSummary>> {
            Ok(self.0.lock().expect("p").get(&user_id).cloned())
        }
    }

    #[derive(Default)]
    struct FakeGoogleAccountRepo(Mutex<HashMap<String, GoogleAccount>>);
    #[async_trait]
    impl GoogleAccountRepo for FakeGoogleAccountRepo {
        async fn find_by_id(&self, id: GoogleAccountId) -> DomainResult<Option<GoogleAccount>> {
            Ok(self.0.lock().expect("ga").values().find(|g| g.google_account_id == id).cloned())
        }
        async fn find_by_sub(&self, google_sub: &str) -> DomainResult<Option<GoogleAccount>> {
            Ok(self.0.lock().expect("ga").get(google_sub).cloned())
        }
        async fn insert(
            &self,
            google_sub: &str,
            google_email: &str,
        ) -> DomainResult<GoogleAccountId> {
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

    #[derive(Default)]
    struct FakeNotificationTypeSettingRepo(Mutex<HashMap<UserId, BTreeSet<NotificationKind>>>);
    #[async_trait]
    impl NotificationTypeSettingRepo for FakeNotificationTypeSettingRepo {
        async fn find_disabled_kinds(
            &self,
            user_id: UserId,
        ) -> DomainResult<Vec<NotificationKind>> {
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

    #[derive(Default)]
    struct FakeAccountLifecycleRepo(Mutex<Vec<(UserId, DateTime<Utc>)>>);
    #[async_trait]
    impl AccountLifecycleRepo for FakeAccountLifecycleRepo {
        async fn create_user_with_profile(
            &self,
            _new_user: &NewUser,
            _display_name: &str,
            _department_id: Option<DepartmentId>,
        ) -> DomainResult<UserId> {
            Err(DomainError::Internal("sd23 では登録しない".into()))
        }
        async fn soft_delete_user_data(
            &self,
            user_id: UserId,
            deleted_at: DateTime<Utc>,
        ) -> DomainResult<AccountDeletionSummary> {
            self.0.lock().expect("del").push((user_id, deleted_at));
            Ok(AccountDeletionSummary { canceled_event_notifications: 1 })
        }
        async fn restore_user_data(
            &self,
            _user_id: UserId,
            _deleted_at: DateTime<Utc>,
        ) -> DomainResult<AccountRestoreSummary> {
            Ok(AccountRestoreSummary::default())
        }
    }

    #[derive(Default)]
    struct FakeTokenRepo(Mutex<HashMap<TokenHash, AutoLoginToken>>);
    #[async_trait]
    impl AutoLoginTokenRepo for FakeTokenRepo {
        async fn find_by_hash(
            &self,
            token_hash: &TokenHash,
        ) -> DomainResult<Option<AutoLoginToken>> {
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
    struct FakeLogRepo(Mutex<Vec<(UserId, UserOperation, DateTime<Utc>)>>);
    #[async_trait]
    impl UserOperationLogRepo for FakeLogRepo {
        async fn record(
            &self,
            user_id: UserId,
            operation: UserOperation,
            _detail: Option<&str>,
            logged_at: DateTime<Utc>,
        ) -> DomainResult<()> {
            self.0.lock().expect("l").push((user_id, operation, logged_at));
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

    struct Harness {
        users: Arc<FakeUserRepo>,
        profiles: Arc<FakeProfileRepo>,
        google_accounts: Arc<FakeGoogleAccountRepo>,
        notification_types: Arc<FakeNotificationTypeSettingRepo>,
        lifecycle: Arc<FakeAccountLifecycleRepo>,
        tokens: Arc<FakeTokenRepo>,
        logs: Arc<FakeLogRepo>,
        now: DateTime<Utc>,
    }

    impl Harness {
        fn new() -> Self {
            let now = Utc.with_ymd_and_hms(2026, 12, 17, 15, 0, 0).single().expect("valid");
            let users = Arc::new(FakeUserRepo::default());
            users.0.lock().expect("u").insert(
                UserId(1),
                UserRecord {
                    user_id: UserId(1),
                    google_account_id: GoogleAccountId(101),
                    generation: 1,
                    user_type: UserType::Student,
                    student_number: Some("a024c0001".into()),
                    notify_on: true,
                },
            );
            let profiles = Arc::new(FakeProfileRepo::default());
            profiles.0.lock().expect("p").insert(
                UserId(1),
                ProfileSummary {
                    user_id: UserId(1),
                    display_name: "田中 太郎".into(),
                    college: Some("ITカレッジ".into()),
                    department_name: Some("AIシステム科".into()),
                    grade: Some(2),
                },
            );
            let google_accounts = Arc::new(FakeGoogleAccountRepo::default());
            google_accounts.0.lock().expect("ga").insert(
                "sub-1".into(),
                GoogleAccount {
                    google_account_id: GoogleAccountId(101),
                    google_sub: "sub-1".into(),
                    google_email: "a024c0001@g.neec.ac.jp".into(),
                    user_status: UserStatus::Active,
                },
            );
            Self {
                users,
                profiles,
                google_accounts,
                notification_types: Arc::new(FakeNotificationTypeSettingRepo::default()),
                lifecycle: Arc::new(FakeAccountLifecycleRepo::default()),
                tokens: Arc::new(FakeTokenRepo::default()),
                logs: Arc::new(FakeLogRepo::default()),
                now,
            }
        }

        fn deps(&self) -> SettingsDeps {
            SettingsDeps {
                users: self.users.clone(),
                profiles: self.profiles.clone(),
                google_accounts: self.google_accounts.clone(),
                notification_type_settings: self.notification_types.clone(),
                account_lifecycle: self.lifecycle.clone(),
                auto_login_tokens: self.tokens.clone(),
                user_operation_logs: self.logs.clone(),
                clock: Arc::new(FixedClock(self.now)),
                token_hasher: Arc::new(FakeTokenHasher),
            }
        }
    }

    #[tokio::test]
    async fn 設定を取得し全体通知と種類別通知を更新できる() {
        let h = Harness::new();
        let deps = h.deps();

        let initial = get_settings(&deps, UserId(1)).await.expect("get");
        assert_eq!(initial.display_name, "田中 太郎");
        assert_eq!(initial.email, "a024c0001@g.neec.ac.jp");
        assert!(initial.notify_on);
        assert!(initial.disabled_notification_kinds.is_empty());

        // いいね(1) と DM(9) をオフにする
        let r1 = update_notification_kind(&deps, UserId(1), 1, false).await.expect("off");
        assert_eq!(r1, NotificationKindUpdated { kind: NotificationKind::Like, enabled: false });
        update_notification_kind(&deps, UserId(1), 9, false).await.expect("off");

        // 全体通知をオフにしても種類別設定は残る(product-specs/通知.md)
        let g = update_global_notifications(&deps, UserId(1), false).await.expect("global off");
        assert_eq!(g, NotifyOnUpdated { notify_on: false });
        let after = get_settings(&deps, UserId(1)).await.expect("get");
        assert!(!after.notify_on);
        assert_eq!(
            after.disabled_notification_kinds,
            vec![NotificationKind::Like, NotificationKind::DirectMessage]
        );

        // いいね(1) をオンに戻すと行が消える
        update_notification_kind(&deps, UserId(1), 1, true).await.expect("on");
        let after_on = get_settings(&deps, UserId(1)).await.expect("get");
        assert_eq!(after_on.disabled_notification_kinds, vec![NotificationKind::DirectMessage]);

        // 範囲外の種別(0・10)は Invalid
        assert!(matches!(
            update_notification_kind(&deps, UserId(1), 10, false).await,
            Err(DomainError::Invalid(_))
        ));
    }

    #[tokio::test]
    async fn ログアウトは自分のトークンだけ削除し操作ログを残す() {
        let h = Harness::new();
        let deps = h.deps();
        let raw_a = "a".repeat(64);
        let raw_b = "b".repeat(64);
        let hash_a = FakeTokenHasher.hash(&raw_a);
        let hash_b = FakeTokenHasher.hash(&raw_b);
        h.tokens
            .insert(&AutoLoginToken::issue(hash_a.clone(), Principal::User(UserId(1)), h.now))
            .await
            .expect("ins a");
        h.tokens
            .insert(&AutoLoginToken::issue(hash_b.clone(), Principal::User(UserId(1)), h.now))
            .await
            .expect("ins b");

        let out = logout(&deps, UserId(1), &raw_a).await.expect("logout");
        assert_eq!(out, LogoutOutcome { status: "logged_out" });
        assert!(h.tokens.find_by_hash(&hash_a).await.expect("find").is_none());
        assert!(h.tokens.find_by_hash(&hash_b).await.expect("find").is_some());
        assert_eq!(
            *h.logs.0.lock().expect("logs"),
            vec![(UserId(1), UserOperation::Logout, h.now)]
        );
    }

    #[tokio::test]
    async fn アカウント削除は論理削除とログ記録と全トークン削除を行う() {
        let h = Harness::new();
        let deps = h.deps();
        let hash_a = FakeTokenHasher.hash(&"a".repeat(64));
        let hash_b = FakeTokenHasher.hash(&"b".repeat(64));
        let hash_other = FakeTokenHasher.hash(&"c".repeat(64));
        h.tokens
            .insert(&AutoLoginToken::issue(hash_a.clone(), Principal::User(UserId(1)), h.now))
            .await
            .expect("ins");
        h.tokens
            .insert(&AutoLoginToken::issue(hash_b.clone(), Principal::User(UserId(1)), h.now))
            .await
            .expect("ins");
        h.tokens
            .insert(&AutoLoginToken::issue(hash_other.clone(), Principal::User(UserId(2)), h.now))
            .await
            .expect("ins");

        let out = delete_account(&deps, UserId(1)).await.expect("delete");
        assert_eq!(out, DeleteAccountOutcome { status: "deleted" });
        assert_eq!(*h.lifecycle.0.lock().expect("del"), vec![(UserId(1), h.now)]);
        assert_eq!(
            *h.logs.0.lock().expect("logs"),
            vec![(UserId(1), UserOperation::DeleteAccount, h.now)]
        );
        assert!(h.tokens.find_by_hash(&hash_a).await.expect("find").is_none());
        assert!(h.tokens.find_by_hash(&hash_b).await.expect("find").is_none());
        assert!(h.tokens.find_by_hash(&hash_other).await.expect("find").is_some());
    }
}
