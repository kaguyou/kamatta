//! 管理者DM の PostgreSQL 実装(`admins` 表)。
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::PgPool;

use crate::domain::admin::{Admin, AdminRepo, AdminStatus};
use crate::domain::auto_login_token::AdminId;
use crate::domain::error::DomainResult;
use crate::domain::google_account::GoogleAccountId;
use crate::infra::db_err;

pub struct PgAdminRepo {
    pool: PgPool,
}

impl PgAdminRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct AdminRow {
    admin_id: i64,
    google_account_id: Option<i64>,
    admin_email: String,
    admin_name: String,
    image_url: Option<String>,
    admin_status: i32,
    created_at: DateTime<Utc>,
    last_login_at: Option<DateTime<Utc>>,
}

impl TryFrom<AdminRow> for Admin {
    type Error = crate::domain::error::DomainError;

    fn try_from(r: AdminRow) -> Result<Self, Self::Error> {
        Ok(Self {
            admin_id: AdminId(r.admin_id),
            google_account_id: r.google_account_id.map(GoogleAccountId),
            admin_email: r.admin_email,
            admin_name: r.admin_name,
            image_url: r.image_url,
            admin_status: AdminStatus::try_from(r.admin_status)?,
            created_at: r.created_at,
            last_login_at: r.last_login_at,
        })
    }
}

#[async_trait]
impl AdminRepo for PgAdminRepo {
    async fn find_by_id(&self, admin_id: AdminId) -> DomainResult<Option<Admin>> {
        let row = sqlx::query_as::<_, AdminRow>(
            "SELECT admin_id, google_account_id, admin_email, admin_name, image_url,
                    admin_status, created_at, last_login_at
               FROM admins
              WHERE admin_id = $1",
        )
        .bind(admin_id.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;

        row.map(Admin::try_from).transpose()
    }

    async fn find_status(&self, admin_id: AdminId) -> DomainResult<Option<AdminStatus>> {
        let row: Option<(i32,)> =
            sqlx::query_as("SELECT admin_status FROM admins WHERE admin_id = $1")
                .bind(admin_id.0)
                .fetch_optional(&self.pool)
                .await
                .map_err(db_err)?;

        row.map(|(s,)| AdminStatus::try_from(s)).transpose()
    }

    async fn find_by_google_account(
        &self,
        google_account_id: GoogleAccountId,
    ) -> DomainResult<Option<Admin>> {
        let row = sqlx::query_as::<_, AdminRow>(
            "SELECT admin_id, google_account_id, admin_email, admin_name, image_url,
                    admin_status, created_at, last_login_at
               FROM admins
              WHERE google_account_id = $1",
        )
        .bind(google_account_id.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;

        row.map(Admin::try_from).transpose()
    }

    async fn find_unlinked_by_email(&self, email: &str) -> DomainResult<Option<Admin>> {
        let row = sqlx::query_as::<_, AdminRow>(
            "SELECT admin_id, google_account_id, admin_email, admin_name, image_url,
                    admin_status, created_at, last_login_at
               FROM admins
              WHERE LOWER(admin_email) = LOWER($1)
                AND google_account_id IS NULL",
        )
        .bind(email)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;

        row.map(Admin::try_from).transpose()
    }

    async fn exists_by_email(&self, email: &str) -> DomainResult<bool> {
        let (exists,): (bool,) = sqlx::query_as(
            "SELECT EXISTS (SELECT 1 FROM admins WHERE LOWER(admin_email) = LOWER($1))",
        )
        .bind(email)
        .fetch_one(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(exists)
    }

    async fn list_all(&self) -> DomainResult<Vec<Admin>> {
        let rows = sqlx::query_as::<_, AdminRow>(
            "SELECT admin_id, google_account_id, admin_email, admin_name, image_url,
                    admin_status, created_at, last_login_at
               FROM admins
              ORDER BY admin_id ASC",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;

        rows.into_iter().map(Admin::try_from).collect()
    }

    async fn link_google_account(
        &self,
        admin_id: AdminId,
        google_account_id: GoogleAccountId,
    ) -> DomainResult<()> {
        sqlx::query(
            "UPDATE admins
                SET google_account_id = $2
              WHERE admin_id = $1
                AND google_account_id IS NULL",
        )
        .bind(admin_id.0)
        .bind(google_account_id.0)
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(())
    }

    async fn update_last_login_at(
        &self,
        admin_id: AdminId,
        logged_in_at: DateTime<Utc>,
    ) -> DomainResult<()> {
        sqlx::query("UPDATE admins SET last_login_at = $2 WHERE admin_id = $1")
            .bind(admin_id.0)
            .bind(logged_in_at)
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(())
    }

    async fn update_image_url(
        &self,
        admin_id: AdminId,
        image_url: Option<&str>,
    ) -> DomainResult<Option<Admin>> {
        let row = sqlx::query_as::<_, AdminRow>(
            "UPDATE admins
                SET image_url = $2
              WHERE admin_id = $1
          RETURNING admin_id, google_account_id, admin_email, admin_name, image_url,
                    admin_status, created_at, last_login_at",
        )
        .bind(admin_id.0)
        .bind(image_url)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;

        row.map(Admin::try_from).transpose()
    }
}
