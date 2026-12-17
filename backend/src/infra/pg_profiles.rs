//! プロフィールDM の PostgreSQL 実装(`profiles` 表と `departments` 表)。
use async_trait::async_trait;
use sqlx::PgPool;

use crate::domain::department::DepartmentId;
use crate::domain::error::DomainResult;
use crate::domain::profile::{ProfileRepo, ProfileSummary};
use crate::domain::user::UserId;
use crate::infra::db_err;

pub struct PgProfileRepo {
    pool: PgPool,
}

impl PgProfileRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct ProfileSummaryRow {
    user_id: i64,
    display_name: String,
    college: Option<String>,
    department_name: Option<String>,
    grade: Option<i32>,
}

#[async_trait]
impl ProfileRepo for PgProfileRepo {
    async fn create(
        &self,
        user_id: UserId,
        display_name: &str,
        department_id: Option<DepartmentId>,
    ) -> DomainResult<()> {
        sqlx::query(
            "INSERT INTO profiles (user_id, display_name, department_id)
             VALUES ($1, $2, $3)",
        )
        .bind(user_id.0)
        .bind(display_name)
        .bind(department_id.map(|d| d.0))
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(())
    }

    async fn find_summary_by_user_id(
        &self,
        user_id: UserId,
    ) -> DomainResult<Option<ProfileSummary>> {
        let row = sqlx::query_as::<_, ProfileSummaryRow>(
            "SELECT p.user_id, p.display_name, d.college, d.department_name, p.grade
               FROM profiles p
               LEFT JOIN departments d ON d.department_id = p.department_id
              WHERE p.user_id = $1",
        )
        .bind(user_id.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;

        Ok(row.map(|r| ProfileSummary {
            user_id: UserId(r.user_id),
            display_name: r.display_name,
            college: r.college,
            department_name: r.department_name,
            grade: r.grade,
        }))
    }
}
