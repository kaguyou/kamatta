//! sd32 停止済みアカウント画面ctl のユースケース(停止済みアカウントを取得する・停止を解除する)。
//! 仕様: product-specs/通報.md(Googleアカウントごとに 1 行、最新世代のユーザーID を表示・停止解除に使う)、
//! product-specs/管理者.md(権限区分なし: どの管理者も停止解除できる)、ADR-0050、ADR-0051。
use std::sync::Arc;

use crate::domain::admin_operation_log::{AdminOperation, AdminOperationLogRepo};
use crate::domain::auto_login_token::AdminId;
use crate::domain::clock::Clock;
use crate::domain::error::{DomainError, DomainResult};
use crate::domain::user::{SuspendedUserAccount, UserAccountState, UserId, UserRepo};

/// sd32(停止済みアカウント)が使う外部依存。
#[derive(Clone)]
pub struct AdminSuspendedUsersDeps {
    pub users: Arc<dyn UserRepo>,
    pub admin_operation_logs: Arc<dyn AdminOperationLogRepo>,
    pub clock: Arc<dyn Clock>,
}

/// sd32-2〜6: 停止中のアカウント一覧を取得する。
pub async fn list_suspended_users(
    deps: &AdminSuspendedUsersDeps,
) -> DomainResult<Vec<SuspendedUserAccount>> {
    // sd32-3〜5: 停止中のアカウントを取得する()
    deps.users.list_suspended().await
}

/// sd32-8〜14: 停止を解除する(ユーザーID)。
/// 停止は Googleアカウントに付いているため、どの世代のユーザーID を渡してもその人の停止を解除し、
/// 停止理由と停止日時を消す(product-specs/通報.md)。
pub async fn unsuspend_user(
    deps: &AdminSuspendedUsersDeps,
    admin_id: AdminId,
    user_id: UserId,
) -> DomainResult<()> {
    // 停止中かどうかの判断は app で行う(infra は状態を返すだけ: infra/AGENTS.md)。
    // 停止は削除より優先されるので、削除済みの過去世代の ID でも停止中なら Suspended になる(ADR-0050)
    match deps.users.find_state(user_id).await? {
        None => return Err(DomainError::NotFound),
        Some(UserAccountState::Suspended) => {}
        Some(UserAccountState::Active | UserAccountState::Deleted) => return Err(not_suspended()),
    }

    // sd32-9〜11: アカウントを利用中にする()
    // 停止中の行だけを書き換える。確かめた後にほかの管理者が先に解除していたら 0 件になる
    if !deps.users.unsuspend_by_user_id(user_id).await? {
        return Err(not_suspended());
    }

    // sd32-12〜14: 停止解除を記録する(種別 8、対象ID = ユーザーID: ADR-0051)
    deps.admin_operation_logs
        .record(admin_id, AdminOperation::UnsuspendUser, user_id.0, None, deps.clock.now())
        .await?;

    Ok(())
}

fn not_suspended() -> DomainError {
    DomainError::Conflict("このアカウントは停止中ではない".into())
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use async_trait::async_trait;
    use chrono::{DateTime, TimeZone, Utc};

    use super::*;
    use crate::domain::admin_operation_log::AdminOperationLogEntry;
    use crate::domain::google_account::GoogleAccountId;
    use crate::domain::user::{NewUser, UserAccount, UserAccountState, UserRecord};

    struct FixedClock(DateTime<Utc>);
    impl Clock for FixedClock {
        fn now(&self) -> DateTime<Utc> {
            self.0
        }
    }

    #[derive(Default)]
    struct FakeUsers {
        suspended: Mutex<Vec<SuspendedUserAccount>>,
        /// find_state が返す状態(None = 見つからない)
        state: Mutex<Option<UserAccountState>>,
        /// unsuspend_by_user_id が書き換えた行があったか(false = 確かめた後に先に解除された)
        updated: Mutex<Option<bool>>,
        unsuspend_calls: Mutex<Vec<UserId>>,
    }

    #[async_trait]
    impl UserRepo for FakeUsers {
        async fn find_state(&self, _id: UserId) -> DomainResult<Option<UserAccountState>> {
            Ok(*self.state.lock().expect("lock"))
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
            Ok(self.suspended.lock().expect("lock").clone())
        }
        async fn unsuspend_by_user_id(&self, id: UserId) -> DomainResult<bool> {
            self.unsuspend_calls.lock().expect("lock").push(id);
            Ok(self.updated.lock().expect("lock").unwrap_or(true))
        }
    }

    #[derive(Default)]
    struct FakeLogs(Mutex<Vec<(AdminId, AdminOperation, i64)>>);
    #[async_trait]
    impl AdminOperationLogRepo for FakeLogs {
        async fn record(
            &self,
            admin_id: AdminId,
            operation: AdminOperation,
            target_id: i64,
            _detail: Option<&str>,
            _at: DateTime<Utc>,
        ) -> DomainResult<()> {
            self.0.lock().expect("lock").push((admin_id, operation, target_id));
            Ok(())
        }
        async fn list_recent(
            &self,
            _limit: i64,
            _offset: i64,
        ) -> DomainResult<Vec<AdminOperationLogEntry>> {
            Ok(vec![])
        }
    }

    #[tokio::test]
    async fn 停止済み一覧の取得と停止解除とエラー分岐が仕様通り動く() {
        let now = Utc.with_ymd_and_hms(2026, 12, 17, 12, 0, 0).single().expect("time");
        let users = Arc::new(FakeUsers::default());
        users.suspended.lock().expect("lock").push(SuspendedUserAccount {
            user_id: UserId(10),
            display_name: Some("停止ユーザー".into()),
            email: "a024c0099@g.neec.ac.jp".into(),
            user_type: 1,
            student_number: Some("a024c0099".into()),
            generation: 2,
            suspend_reason: "規約違反".into(),
            suspended_at: now,
        });
        let logs = Arc::new(FakeLogs::default());
        let deps = AdminSuspendedUsersDeps {
            users: users.clone(),
            admin_operation_logs: logs.clone(),
            clock: Arc::new(FixedClock(now)),
        };

        assert_eq!(list_suspended_users(&deps).await.expect("list").len(), 1);

        *users.state.lock().expect("lock") = None;
        assert!(matches!(
            unsuspend_user(&deps, AdminId(1), UserId(99)).await,
            Err(DomainError::NotFound)
        ));

        *users.state.lock().expect("lock") = Some(UserAccountState::Active);
        assert!(matches!(
            unsuspend_user(&deps, AdminId(1), UserId(10)).await,
            Err(DomainError::Conflict(_))
        ));
        assert!(logs.0.lock().expect("lock").is_empty());

        *users.state.lock().expect("lock") = Some(UserAccountState::Suspended);
        unsuspend_user(&deps, AdminId(1), UserId(10)).await.expect("ok");
        assert_eq!(
            *logs.0.lock().expect("lock"),
            vec![(AdminId(1), AdminOperation::UnsuspendUser, 10)]
        );
    }

    fn deps_with(users: Arc<FakeUsers>, logs: Arc<FakeLogs>) -> AdminSuspendedUsersDeps {
        let now = Utc.with_ymd_and_hms(2026, 12, 17, 12, 0, 0).single().expect("time");
        AdminSuspendedUsersDeps {
            users,
            admin_operation_logs: logs,
            clock: Arc::new(FixedClock(now)),
        }
    }

    #[tokio::test]
    async fn 停止中でない人の停止解除は_app_が_409_で断り_更新も記録もしない() {
        // 利用中・削除済み(停止されていない)のどちらも「停止中ではない」
        for state in [UserAccountState::Active, UserAccountState::Deleted] {
            let users = Arc::new(FakeUsers::default());
            *users.state.lock().expect("lock") = Some(state);
            let logs = Arc::new(FakeLogs::default());
            let deps = deps_with(users.clone(), logs.clone());

            assert!(matches!(
                unsuspend_user(&deps, AdminId(1), UserId(10)).await,
                Err(DomainError::Conflict(_))
            ));
            assert!(users.unsuspend_calls.lock().expect("lock").is_empty(), "{state:?}");
            assert!(logs.0.lock().expect("lock").is_empty(), "{state:?}");
        }
    }

    #[tokio::test]
    async fn 見つからない人の停止解除は_404_で更新も記録もしない() {
        let users = Arc::new(FakeUsers::default());
        let logs = Arc::new(FakeLogs::default());
        let deps = deps_with(users.clone(), logs.clone());

        assert!(matches!(
            unsuspend_user(&deps, AdminId(1), UserId(99)).await,
            Err(DomainError::NotFound)
        ));
        assert!(users.unsuspend_calls.lock().expect("lock").is_empty());
        assert!(logs.0.lock().expect("lock").is_empty());
    }

    #[tokio::test]
    async fn 確かめた後にほかの管理者が先に解除していたら_409_で記録しない() {
        let users = Arc::new(FakeUsers::default());
        *users.state.lock().expect("lock") = Some(UserAccountState::Suspended);
        *users.updated.lock().expect("lock") = Some(false);
        let logs = Arc::new(FakeLogs::default());
        let deps = deps_with(users.clone(), logs.clone());

        assert!(matches!(
            unsuspend_user(&deps, AdminId(1), UserId(10)).await,
            Err(DomainError::Conflict(_))
        ));
        assert_eq!(*users.unsuspend_calls.lock().expect("lock"), vec![UserId(10)]);
        assert!(logs.0.lock().expect("lock").is_empty());
    }
}
