//! GoogleアカウントDM の PostgreSQL 実装(`google_accounts` 表)。
use async_trait::async_trait;
use sqlx::PgPool;

use crate::domain::error::{DomainError, DomainResult};
use crate::domain::google_account::{
    GoogleAccount, GoogleAccountId, GoogleAccountRepo, UserStatus,
};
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
    google_account_id: i64,
    google_sub: String,
    google_email: String,
    user_status: i32,
}

impl TryFrom<GoogleAccountRow> for GoogleAccount {
    type Error = DomainError;

    fn try_from(r: GoogleAccountRow) -> Result<Self, Self::Error> {
        Ok(Self {
            google_account_id: GoogleAccountId(r.google_account_id),
            google_sub: r.google_sub,
            google_email: r.google_email,
            user_status: UserStatus::try_from(r.user_status)?,
        })
    }
}

#[async_trait]
impl GoogleAccountRepo for PgGoogleAccountRepo {
    async fn find_by_id(
        &self,
        google_account_id: GoogleAccountId,
    ) -> DomainResult<Option<GoogleAccount>> {
        let row = sqlx::query_as::<_, GoogleAccountRow>(
            "SELECT google_account_id, google_sub, google_email, user_status
               FROM google_accounts
              WHERE google_account_id = $1",
        )
        .bind(google_account_id.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;

        row.map(GoogleAccount::try_from).transpose()
    }

    async fn find_by_sub(&self, google_sub: &str) -> DomainResult<Option<GoogleAccount>> {
        let row = sqlx::query_as::<_, GoogleAccountRow>(
            "SELECT google_account_id, google_sub, google_email, user_status
               FROM google_accounts
              WHERE google_sub = $1",
        )
        .bind(google_sub)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;

        row.map(GoogleAccount::try_from).transpose()
    }

    async fn insert(&self, google_sub: &str, google_email: &str) -> DomainResult<GoogleAccountId> {
        self.insert_if_absent(google_sub, google_email).await
    }

    async fn insert_if_absent(
        &self,
        google_sub: &str,
        google_email: &str,
    ) -> DomainResult<GoogleAccountId> {
        let inserted: Option<(i64,)> = sqlx::query_as(
            "INSERT INTO google_accounts (google_sub, google_email)
             VALUES ($1, $2)
             ON CONFLICT (google_sub) DO NOTHING
             RETURNING google_account_id",
        )
        .bind(google_sub)
        .bind(google_email)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;
        if let Some((id,)) = inserted {
            return Ok(GoogleAccountId(id));
        }

        // すでにあった(同時に登録されたときも含む)。DO NOTHING は行を返さないので、あらためて番号を読む
        let (id,): (i64,) =
            sqlx::query_as("SELECT google_account_id FROM google_accounts WHERE google_sub = $1")
                .bind(google_sub)
                .fetch_one(&self.pool)
                .await
                .map_err(db_err)?;
        Ok(GoogleAccountId(id))
    }
}
