//! sd32 停止済みアカウント画面ctl のユースケース(停止済みアカウントを取得する・停止を解除する)。
//! 仕様: product-specs/通報.md(Googleアカウントごとに 1 行、最新世代のユーザーID を表示・停止解除に使う)、
//! product-specs/管理者.md(権限区分なし: どの管理者も停止解除できる)、ADR-0050、ADR-0051。
use std::sync::Arc;

use crate::domain::admin_operation_log::{AdminOperation, AdminOperationLogRepo};
use crate::domain::auto_login_token::AdminId;
use crate::domain::clock::Clock;
use crate::domain::error::{DomainError, DomainResult};
use crate::domain::user::{SuspendedUserAccount, UnsuspendOutcome, UserId, UserRepo};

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
    // sd32-9〜11: アカウントを利用中にする()
    match deps.users.unsuspend_by_user_id(user_id).await? {
        UnsuspendOutcome::NotFound => return Err(DomainError::NotFound),
        UnsuspendOutcome::NotSuspended => {
            return Err(DomainError::Conflict("このアカウントは停止中ではない".into()));
        }
        UnsuspendOutcome::Unsuspended => {}
    }

    // sd32-12〜14: 停止解除を記録する(種別 8、対象ID = ユーザーID: ADR-0051)
    deps.admin_operation_logs
        .record(admin_id, AdminOperation::UnsuspendUser, user_id.0, None, deps.clock.now())
        .await?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use async_trait::async_trait;
    use chrono::{DateTime, TimeZone, Utc};

    use super::*;
    use crate::domain::admin_operation_log::AdminOperationLogEntry;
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
        outcome: Mutex<Option<UnsuspendOutcome>>,
    }

    #[async_trait]
    impl UserRepo for FakeUsers {
        async fn find_state(&self, _id: UserId) -> DomainResult<Option<UserAccountState>> {
            Ok(None)
        }
        async fn find_latest_by_google_account(
            &self,
            _sub: &str,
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
        async fn unsuspend_by_user_id(&self, _id: UserId) -> DomainResult<UnsuspendOutcome> {
            Ok(self.outcome.lock().expect("lock").unwrap_or(UnsuspendOutcome::Unsuspended))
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

        *users.outcome.lock().expect("lock") = Some(UnsuspendOutcome::NotFound);
        assert!(matches!(
            unsuspend_user(&deps, AdminId(1), UserId(99)).await,
            Err(DomainError::NotFound)
        ));

        *users.outcome.lock().expect("lock") = Some(UnsuspendOutcome::NotSuspended);
        assert!(matches!(
            unsuspend_user(&deps, AdminId(1), UserId(10)).await,
            Err(DomainError::Conflict(_))
        ));
        assert!(logs.0.lock().expect("lock").is_empty());

        *users.outcome.lock().expect("lock") = Some(UnsuspendOutcome::Unsuspended);
        unsuspend_user(&deps, AdminId(1), UserId(10)).await.expect("ok");
        assert_eq!(
            *logs.0.lock().expect("lock"),
            vec![(AdminId(1), AdminOperation::UnsuspendUser, 10)]
        );
    }
}
