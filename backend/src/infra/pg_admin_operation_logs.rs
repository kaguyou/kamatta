//! 管理者操作ログDM の PostgreSQL 実装(`admin_operation_logs` 表、ADR-0051)。
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::PgPool;

use crate::domain::admin_operation_log::{
    AdminOperation, AdminOperationLogEntry, AdminOperationLogRepo,
};
use crate::domain::auto_login_token::AdminId;
use crate::domain::error::DomainResult;
use crate::infra::db_err;

pub struct PgAdminOperationLogRepo {
    pool: PgPool,
}

impl PgAdminOperationLogRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct AdminLogRow {
    log_id: i64,
    admin_id: i64,
    admin_name: String,
    admin_email: String,
    logged_at: DateTime<Utc>,
    operation: i32,
    target_id: i64,
    operation_detail: Option<String>,
}

#[async_trait]
impl AdminOperationLogRepo for PgAdminOperationLogRepo {
    async fn record(
        &self,
        admin_id: AdminId,
        operation: AdminOperation,
        target_id: i64,
        detail: Option<&str>,
        logged_at: DateTime<Utc>,
    ) -> DomainResult<()> {
        sqlx::query(
            "INSERT INTO admin_operation_logs (admin_id, logged_at, operation, target_id, operation_detail)
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(admin_id.0)
        .bind(logged_at)
        .bind(operation.code())
        .bind(target_id)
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
    ) -> DomainResult<Vec<AdminOperationLogEntry>> {
        let rows = sqlx::query_as::<_, AdminLogRow>(
            "SELECT l.log_id,
                    l.admin_id,
                    a.admin_name,
                    a.admin_email,
                    l.logged_at,
                    l.operation,
                    l.target_id,
                    l.operation_detail
               FROM admin_operation_logs l
               JOIN admins a ON a.admin_id = l.admin_id
              ORDER BY l.logged_at DESC, l.log_id DESC
              LIMIT $1 OFFSET $2",
        )
        .bind(limit)
        .bind(offset)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;

        rows.into_iter()
            .map(|r| {
                let op = AdminOperation::try_from(r.operation)?;
                Ok(AdminOperationLogEntry {
                    log_id: r.log_id,
                    admin_id: AdminId(r.admin_id),
                    admin_name: r.admin_name,
                    admin_email: r.admin_email,
                    logged_at: r.logged_at,
                    operation: r.operation,
                    operation_label: op.label().to_string(),
                    target_type: op.target_type().to_string(),
                    target_id: r.target_id,
                    operation_detail: r.operation_detail,
                })
            })
            .collect()
    }
}
