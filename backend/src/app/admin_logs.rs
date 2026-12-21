//! sd29 ログ閲覧画面ctl のユースケース(ユーザーログを取得する・ログを取得する)。
use std::sync::Arc;

use crate::domain::admin_operation_log::{AdminOperationLogEntry, AdminOperationLogRepo};
use crate::domain::error::{DomainError, DomainResult};
use crate::domain::user_operation_log::{UserOperationLogEntry, UserOperationLogRepo};

pub const DEFAULT_LOG_LIMIT: i64 = 100;
pub const MAX_LOG_LIMIT: i64 = 500;

/// sd29(ログ閲覧)が使う外部依存。
#[derive(Clone)]
pub struct AdminLogsDeps {
    pub user_operation_logs: Arc<dyn UserOperationLogRepo>,
    pub admin_operation_logs: Arc<dyn AdminOperationLogRepo>,
}

fn normalize_page(limit: Option<i64>, offset: Option<i64>) -> DomainResult<(i64, i64)> {
    let limit = limit.unwrap_or(DEFAULT_LOG_LIMIT);
    let offset = offset.unwrap_or(0);
    if !(1..=MAX_LOG_LIMIT).contains(&limit) {
        return Err(DomainError::Invalid(format!(
            "limit は 1〜{MAX_LOG_LIMIT} の範囲で指定する必要がある"
        )));
    }
    if offset < 0 {
        return Err(DomainError::Invalid("offset は 0 以上である必要がある".into()));
    }
    Ok((limit, offset))
}

/// sd29-2〜6・sd29-12〜14: ユーザーの操作履歴を新しい順に取得する。
pub async fn list_user_logs(
    deps: &AdminLogsDeps,
    limit: Option<i64>,
    offset: Option<i64>,
) -> DomainResult<Vec<UserOperationLogEntry>> {
    let (limit, offset) = normalize_page(limit, offset)?;
    deps.user_operation_logs.list_recent(limit, offset).await
}

/// sd29-8〜11: 管理者の操作ログを新しい順に取得する。
pub async fn list_admin_logs(
    deps: &AdminLogsDeps,
    limit: Option<i64>,
    offset: Option<i64>,
) -> DomainResult<Vec<AdminOperationLogEntry>> {
    let (limit, offset) = normalize_page(limit, offset)?;
    deps.admin_operation_logs.list_recent(limit, offset).await
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use async_trait::async_trait;
    use chrono::{DateTime, TimeZone, Utc};

    use super::*;
    use crate::domain::admin_operation_log::AdminOperation;
    use crate::domain::auto_login_token::AdminId;
    use crate::domain::user::UserId;
    use crate::domain::user_operation_log::UserOperation;

    #[derive(Default)]
    struct FakeUserLogs(Mutex<Vec<UserOperationLogEntry>>);
    #[async_trait]
    impl UserOperationLogRepo for FakeUserLogs {
        async fn record(
            &self,
            _user_id: UserId,
            _op: UserOperation,
            _detail: Option<&str>,
            _at: DateTime<Utc>,
        ) -> DomainResult<()> {
            Ok(())
        }
        async fn list_recent(
            &self,
            limit: i64,
            offset: i64,
        ) -> DomainResult<Vec<UserOperationLogEntry>> {
            let g = self.0.lock().expect("lock");
            Ok(g.iter().skip(offset as usize).take(limit as usize).cloned().collect())
        }
    }

    #[derive(Default)]
    struct FakeAdminLogs(Mutex<Vec<AdminOperationLogEntry>>);
    #[async_trait]
    impl AdminOperationLogRepo for FakeAdminLogs {
        async fn record(
            &self,
            _admin_id: AdminId,
            _op: AdminOperation,
            _target_id: i64,
            _detail: Option<&str>,
            _at: DateTime<Utc>,
        ) -> DomainResult<()> {
            Ok(())
        }
        async fn list_recent(
            &self,
            limit: i64,
            offset: i64,
        ) -> DomainResult<Vec<AdminOperationLogEntry>> {
            let g = self.0.lock().expect("lock");
            Ok(g.iter().skip(offset as usize).take(limit as usize).cloned().collect())
        }
    }

    #[tokio::test]
    async fn ユーザーログと管理者ログを取得でき範囲外のlimitやoffsetは拒否する() {
        let now = Utc.with_ymd_and_hms(2026, 12, 17, 12, 0, 0).single().expect("time");
        let user_logs = Arc::new(FakeUserLogs(Mutex::new(vec![UserOperationLogEntry {
            log_id: 1,
            user_id: UserId(10),
            user_display_name: Some("学生太郎".into()),
            user_email: "a024c0001@g.neec.ac.jp".into(),
            logged_at: now,
            operation: 1,
            operation_label: "ログイン".into(),
            operation_detail: None,
            target_type: None,
            target_id: None,
        }])));
        let admin_logs = Arc::new(FakeAdminLogs(Mutex::new(vec![AdminOperationLogEntry {
            log_id: 2,
            admin_id: AdminId(1),
            admin_name: "管理者太郎".into(),
            admin_email: "dev-admin@g.neec.ac.jp".into(),
            logged_at: now,
            operation: 1,
            operation_label: "ログイン".into(),
            target_type: "admin".into(),
            target_id: 1,
            operation_detail: None,
        }])));
        let deps =
            AdminLogsDeps { user_operation_logs: user_logs, admin_operation_logs: admin_logs };

        assert_eq!(list_user_logs(&deps, None, None).await.expect("ok").len(), 1);
        assert_eq!(list_admin_logs(&deps, Some(10), Some(0)).await.expect("ok").len(), 1);
        assert!(matches!(list_user_logs(&deps, Some(0), None).await, Err(DomainError::Invalid(_))));
        assert!(matches!(
            list_admin_logs(&deps, Some(501), None).await,
            Err(DomainError::Invalid(_))
        ));
        assert!(matches!(
            list_user_logs(&deps, Some(10), Some(-1)).await,
            Err(DomainError::Invalid(_))
        ));
    }
}
