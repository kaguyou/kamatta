//! 自動ログイントークンDM の PostgreSQL 実装(`auto_login_tokens` 表、ADR-0042)。
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::PgPool;

use crate::domain::auto_login_token::{
    AdminId, AutoLoginToken, AutoLoginTokenRepo, Principal, TokenHash,
};
use crate::domain::error::{DomainError, DomainResult};
use crate::domain::user::UserId;
use crate::infra::db_err;

pub struct PgAutoLoginTokenRepo {
    pool: PgPool,
}

impl PgAutoLoginTokenRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct AutoLoginTokenRow {
    token_hash: String,
    user_id: Option<i64>,
    admin_id: Option<i64>,
    logged_in_at: DateTime<Utc>,
    expires_at: DateTime<Utc>,
}

#[async_trait]
impl AutoLoginTokenRepo for PgAutoLoginTokenRepo {
    async fn find_by_hash(&self, token_hash: &TokenHash) -> DomainResult<Option<AutoLoginToken>> {
        let row = sqlx::query_as::<_, AutoLoginTokenRow>(
            "SELECT token_hash, user_id, admin_id, logged_in_at, expires_at
               FROM auto_login_tokens
              WHERE token_hash = $1",
        )
        .bind(token_hash.as_str())
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;

        row.map(|r| {
            let owner = match (r.user_id, r.admin_id) {
                (Some(uid), None) => Principal::User(UserId(uid)),
                (None, Some(aid)) => Principal::Admin(AdminId(aid)),
                _ => {
                    return Err(DomainError::Internal(
                        "auto_login_tokens の user_id / admin_id が不正".into(),
                    ));
                }
            };
            let hash = TokenHash::new(r.token_hash)?;
            AutoLoginToken::from_record(hash, owner, r.logged_in_at, r.expires_at)
        })
        .transpose()
    }

    async fn insert(&self, token: &AutoLoginToken) -> DomainResult<()> {
        let (user_id, admin_id) = match token.owner {
            Principal::User(id) => (Some(id.0), None),
            Principal::Admin(id) => (None, Some(id.0)),
        };
        sqlx::query(
            "INSERT INTO auto_login_tokens (token_hash, user_id, admin_id, logged_in_at, expires_at)
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(token.token_hash.as_str())
        .bind(user_id)
        .bind(admin_id)
        .bind(token.logged_in_at)
        .bind(token.expires_at)
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(())
    }

    async fn delete_by_hash(&self, token_hash: &TokenHash) -> DomainResult<()> {
        sqlx::query("DELETE FROM auto_login_tokens WHERE token_hash = $1")
            .bind(token_hash.as_str())
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(())
    }

    async fn delete_all_by_user(&self, user_id: UserId) -> DomainResult<()> {
        sqlx::query("DELETE FROM auto_login_tokens WHERE user_id = $1")
            .bind(user_id.0)
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(())
    }
}
