//! ユーザーDM の PostgreSQL 実装(`users` 表と `google_accounts` 表)。
//! 利用停止は `google_accounts.user_status`、削除は `users.is_deleted` から読む(ADR-0050)。
use async_trait::async_trait;
use sqlx::PgPool;

use crate::domain::error::DomainResult;
use crate::domain::google_account::UserStatus;
use crate::domain::user::{UserAccount, UserAccountState, UserId, UserRepo};
use crate::infra::db_err;

pub struct PgUserRepo {
    pool: PgPool,
}

impl PgUserRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct UserStateRow {
    user_status: i32,
    is_deleted: bool,
}

#[derive(sqlx::FromRow)]
struct LatestUserRow {
    user_id: i64,
    generation: i32,
    user_status: i32,
    is_deleted: bool,
}

#[async_trait]
impl UserRepo for PgUserRepo {
    async fn find_state(&self, user_id: UserId) -> DomainResult<Option<UserAccountState>> {
        let row = sqlx::query_as::<_, UserStateRow>(
            "SELECT g.user_status, u.is_deleted
               FROM users u
               JOIN google_accounts g ON g.google_account_id = u.google_account_id
              WHERE u.user_id = $1",
        )
        .bind(user_id.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;

        row.map(|r| {
            let status = UserStatus::try_from(r.user_status)?;
            Ok(UserAccountState::from_flags(status, r.is_deleted))
        })
        .transpose()
    }

    async fn find_latest_by_google_account(
        &self,
        google_account_id: &str,
    ) -> DomainResult<Option<UserAccount>> {
        let row = sqlx::query_as::<_, LatestUserRow>(
            "SELECT u.user_id, u.generation, g.user_status, u.is_deleted
               FROM users u
               JOIN google_accounts g ON g.google_account_id = u.google_account_id
              WHERE u.google_account_id = $1
              ORDER BY u.generation DESC
              LIMIT 1",
        )
        .bind(google_account_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;

        row.map(|r| {
            let status = UserStatus::try_from(r.user_status)?;
            Ok(UserAccount {
                user_id: UserId(r.user_id),
                generation: r.generation,
                state: UserAccountState::from_flags(status, r.is_deleted),
            })
        })
        .transpose()
    }
}
