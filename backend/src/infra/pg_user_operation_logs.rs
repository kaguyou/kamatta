//! ユーザー操作ログDM の PostgreSQL 実装(`user_operation_logs` 表)。
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::PgPool;

use crate::domain::error::DomainResult;
use crate::domain::user::UserId;
use crate::domain::user_operation_log::{UserOperation, UserOperationLogRepo};
use crate::infra::db_err;

pub struct PgUserOperationLogRepo {
    pool: PgPool,
}

impl PgUserOperationLogRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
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
}
