//! GoogleアカウントDM の PostgreSQL 実装(`google_accounts` 表)。
use async_trait::async_trait;
use sqlx::PgPool;

use crate::domain::error::DomainResult;
use crate::domain::google_account::{GoogleAccount, GoogleAccountRepo, UserStatus};
use crate::infra::db_err;

pub struct PgGoogleAccountRepo {
    pool: PgPool,
}

impl PgGoogleAccountRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct GoogleAccountRow {
    google_account_id: String,
    google_email: String,
    user_status: i32,
}

#[async_trait]
impl GoogleAccountRepo for PgGoogleAccountRepo {
    async fn find_by_id(&self, google_account_id: &str) -> DomainResult<Option<GoogleAccount>> {
        let row = sqlx::query_as::<_, GoogleAccountRow>(
            "SELECT google_account_id, google_email, user_status
               FROM google_accounts
              WHERE google_account_id = $1",
        )
        .bind(google_account_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;

        row.map(|r| {
            Ok(GoogleAccount {
                google_account_id: r.google_account_id,
                google_email: r.google_email,
                user_status: UserStatus::try_from(r.user_status)?,
            })
        })
        .transpose()
    }

    async fn insert(&self, google_account_id: &str, google_email: &str) -> DomainResult<()> {
        self.insert_if_absent(google_account_id, google_email).await
    }

    async fn insert_if_absent(
        &self,
        google_account_id: &str,
        google_email: &str,
    ) -> DomainResult<()> {
        sqlx::query(
            "INSERT INTO google_accounts (google_account_id, google_email)
             VALUES ($1, $2)
             ON CONFLICT (google_account_id) DO NOTHING",
        )
        .bind(google_account_id)
        .bind(google_email)
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(())
    }
}
