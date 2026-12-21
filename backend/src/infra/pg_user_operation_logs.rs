//! ユーザー操作ログDM の PostgreSQL 実装(`user_operation_logs` 表)。
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::PgPool;

use crate::domain::error::DomainResult;
use crate::domain::user::UserId;
use crate::domain::user_operation_log::{
    UserOperation, UserOperationLogEntry, UserOperationLogRepo, user_log_target,
};
use crate::infra::db_err;

pub struct PgUserOperationLogRepo {
    pool: PgPool,
}

impl PgUserOperationLogRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct UserLogRow {
    log_id: i64,
    user_id: i64,
    display_name: Option<String>,
    google_email: String,
    logged_at: DateTime<Utc>,
    operation: i32,
    operation_detail: Option<String>,
}

#[async_trait]
impl UserOperationLogRepo for PgUserOperationLogRepo {
    async fn record(
        &self,
        user_id: UserId,
        operation: UserOperation,
        detail: Option<&str>,
        logged_at: DateTime<Utc>,
    ) -> DomainResult<()> {
        sqlx::query(
            "INSERT INTO user_operation_logs (user_id, logged_at, operation, operation_detail)
             VALUES ($1, $2, $3, $4)",
        )
        .bind(user_id.0)
        .bind(logged_at)
        .bind(operation.code())
        .bind(detail)
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(())
    }

    async fn list_recent(
        &self,
        limit: i64,
        offset: i64,
    ) -> DomainResult<Vec<UserOperationLogEntry>> {
        let rows = sqlx::query_as::<_, UserLogRow>(
            "SELECT l.log_id,
                    l.user_id,
                    p.display_name,
                    g.google_email,
                    l.logged_at,
                    l.operation,
                    l.operation_detail
               FROM user_operation_logs l
               JOIN users u ON u.user_id = l.user_id
               JOIN google_accounts g ON g.google_account_id = u.google_account_id
               LEFT JOIN profiles p ON p.user_id = u.user_id
              ORDER BY l.logged_at DESC, l.log_id DESC
              LIMIT $1 OFFSET $2",
        )
        .bind(limit)
        .bind(offset)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;

        Ok(rows
            .into_iter()
            .map(|r| {
                let target = user_log_target(r.operation, r.operation_detail.as_deref());
                UserOperationLogEntry {
                    log_id: r.log_id,
                    user_id: UserId(r.user_id),
                    user_display_name: r.display_name,
                    user_email: r.google_email,
                    logged_at: r.logged_at,
                    operation: r.operation,
                    operation_label: UserOperation::label_for(r.operation).to_string(),
                    operation_detail: r.operation_detail,
                    target_type: target.map(|t| t.target_type.to_string()),
                    target_id: target.map(|t| t.target_id),
                }
            })
            .collect())
    }
}
