//! 所属学科DM の PostgreSQL 実装(`departments` 表)。
//! 学籍番号と学科の対応表は未決定(#79)のため、`find_by_student_number` は現時点で None を返す。
use async_trait::async_trait;
use sqlx::PgPool;

use crate::domain::department::{Department, DepartmentId, DepartmentRepo};
use crate::domain::error::DomainResult;
use crate::infra::db_err;

pub struct PgDepartmentRepo {
    pool: PgPool,
}

impl PgDepartmentRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct DepartmentRow {
    department_id: i64,
    college: String,
    department_name: String,
}

#[async_trait]
impl DepartmentRepo for PgDepartmentRepo {
    async fn find_by_student_number(
        &self,
        _student_number: &str,
    ) -> DomainResult<Option<DepartmentId>> {
        // 学籍番号と学科の対応表が未決定(#79、product-specs/アカウントと設定.md)のため空にする。
        Ok(None)
    }

    async fn list_all(&self) -> DomainResult<Vec<Department>> {
        let rows = sqlx::query_as::<_, DepartmentRow>(
            "SELECT department_id, college, department_name
               FROM departments
              ORDER BY college ASC, department_id ASC",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;

        Ok(rows
            .into_iter()
            .map(|r| Department {
                department_id: DepartmentId(r.department_id),
                college: r.college,
                department_name: r.department_name,
            })
            .collect())
    }

    async fn existing_ids(&self, ids: &[DepartmentId]) -> DomainResult<Vec<DepartmentId>> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let raw_ids: Vec<i64> = ids.iter().map(|id| id.0).collect();
        let found: Vec<(i64,)> = sqlx::query_as(
            "SELECT department_id
               FROM departments
              WHERE department_id = ANY($1::bigint[])",
        )
        .bind(&raw_ids)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;

        Ok(found.into_iter().map(|(id,)| DepartmentId(id)).collect())
    }
}
