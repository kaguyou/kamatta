//! ユーザーDM の PostgreSQL 実装(`users` 表と `google_accounts` 表)。
//! 利用停止は `google_accounts.user_status`、削除は `users.is_deleted` から読む(ADR-0050)。
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::PgPool;

use crate::domain::error::{DomainError, DomainResult};
use crate::domain::google_account::UserStatus;
use crate::domain::user::{
    NewUser, SuspendedUserAccount, UnsuspendOutcome, UserAccount, UserAccountState, UserId,
    UserRecord, UserRepo, UserType,
};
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
    deleted_at: Option<DateTime<Utc>>,
}

#[derive(sqlx::FromRow)]
struct UserRecordRow {
    user_id: i64,
    google_account_id: String,
    generation: i32,
    user_type: i32,
    student_number: Option<String>,
    notify_on: bool,
}

#[derive(sqlx::FromRow)]
struct SuspendedUserRow {
    user_id: i64,
    display_name: Option<String>,
    google_email: String,
    user_type: i32,
    student_number: Option<String>,
    generation: i32,
    suspend_reason: String,
    suspended_at: DateTime<Utc>,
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
            "SELECT u.user_id, u.generation, g.user_status, u.is_deleted, u.deleted_at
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
                deleted_at: r.deleted_at,
            })
        })
        .transpose()
    }

    async fn find_by_id(&self, user_id: UserId) -> DomainResult<Option<UserRecord>> {
        let row = sqlx::query_as::<_, UserRecordRow>(
            "SELECT user_id, google_account_id, generation, user_type, student_number, notify_on
               FROM users
              WHERE user_id = $1 AND is_deleted = false",
        )
        .bind(user_id.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;

        row.map(|r| {
            Ok(UserRecord {
                user_id: UserId(r.user_id),
                google_account_id: r.google_account_id,
                generation: r.generation,
                user_type: UserType::try_from(r.user_type)?,
                student_number: r.student_number,
                notify_on: r.notify_on,
            })
        })
        .transpose()
    }

    async fn insert(&self, new_user: &NewUser) -> DomainResult<UserId> {
        let res: Result<(i64,), sqlx::Error> = sqlx::query_as(
            "INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at)
             VALUES ($1, $2, $3, $4, $5, $6)
             RETURNING user_id",
        )
        .bind(&new_user.google_account_id)
        .bind(new_user.generation)
        .bind(new_user.user_type.code())
        .bind(&new_user.student_number)
        .bind(new_user.notify_on)
        .bind(new_user.created_at)
        .fetch_one(&self.pool)
        .await;

        match res {
            Ok((id,)) => Ok(UserId(id)),
            Err(sqlx::Error::Database(db)) if db.code().as_deref() == Some("23505") => {
                Err(DomainError::Conflict("登録が競合しました。もう一度お試しください".into()))
            }
            Err(e) => Err(db_err(e)),
        }
    }

    async fn update_notify_on(&self, user_id: UserId, notify_on: bool) -> DomainResult<()> {
        sqlx::query("UPDATE users SET notify_on = $2 WHERE user_id = $1 AND is_deleted = false")
            .bind(user_id.0)
            .bind(notify_on)
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(())
    }

    async fn list_suspended(&self) -> DomainResult<Vec<SuspendedUserAccount>> {
        // Googleアカウントごとに 1 行、表示には最新世代(created_at DESC, generation DESC)を使う(product-specs/通報.md)
        let rows = sqlx::query_as::<_, SuspendedUserRow>(
            "SELECT user_id, display_name, google_email, user_type, student_number,
                    generation, suspend_reason, suspended_at
               FROM (
                   SELECT DISTINCT ON (g.google_account_id)
                          u.user_id,
                          p.display_name,
                          g.google_email,
                          u.user_type,
                          u.student_number,
                          u.generation,
                          g.suspend_reason,
                          g.suspended_at
                     FROM google_accounts g
                     JOIN users u ON u.google_account_id = g.google_account_id
                     LEFT JOIN profiles p ON p.user_id = u.user_id
                    WHERE g.user_status = 2
                    ORDER BY g.google_account_id, u.created_at DESC, u.generation DESC, u.user_id DESC
               ) latest
              ORDER BY suspended_at DESC, user_id DESC",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;

        Ok(rows
            .into_iter()
            .map(|r| SuspendedUserAccount {
                user_id: UserId(r.user_id),
                display_name: r.display_name,
                email: r.google_email,
                user_type: r.user_type,
                student_number: r.student_number,
                generation: r.generation,
                suspend_reason: r.suspend_reason,
                suspended_at: r.suspended_at,
            })
            .collect())
    }

    async fn unsuspend_by_user_id(&self, user_id: UserId) -> DomainResult<UnsuspendOutcome> {
        let found: Option<(String, i32)> = sqlx::query_as(
            "SELECT g.google_account_id, g.user_status
               FROM users u
               JOIN google_accounts g ON g.google_account_id = u.google_account_id
              WHERE u.user_id = $1",
        )
        .bind(user_id.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;

        let Some((google_account_id, status)) = found else {
            return Ok(UnsuspendOutcome::NotFound);
        };
        if UserStatus::try_from(status)? != UserStatus::Suspended {
            return Ok(UnsuspendOutcome::NotSuspended);
        }

        let res = sqlx::query(
            "UPDATE google_accounts
                SET user_status = 1,
                    suspend_reason = NULL,
                    suspended_at = NULL
              WHERE google_account_id = $1
                AND user_status = 2",
        )
        .bind(&google_account_id)
        .execute(&self.pool)
        .await
        .map_err(db_err)?;

        if res.rows_affected() == 0 {
            return Ok(UnsuspendOutcome::NotSuspended);
        }
        Ok(UnsuspendOutcome::Unsuspended)
    }
}
