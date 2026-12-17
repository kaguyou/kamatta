//! 通知種別設定DM の PostgreSQL 実装(`notification_type_settings` 表)。
//! 行があればオフ、無ければオンを表す(ADR-0052・マイグレーション 0018)。
use async_trait::async_trait;
use sqlx::PgPool;

use crate::domain::error::DomainResult;
use crate::domain::notification_setting::{NotificationKind, NotificationTypeSettingRepo};
use crate::domain::user::UserId;
use crate::infra::db_err;

pub struct PgNotificationTypeSettingRepo {
    pool: PgPool,
}

impl PgNotificationTypeSettingRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl NotificationTypeSettingRepo for PgNotificationTypeSettingRepo {
    async fn find_disabled_kinds(&self, user_id: UserId) -> DomainResult<Vec<NotificationKind>> {
        let rows: Vec<(i32,)> = sqlx::query_as(
            "SELECT notification_kind
               FROM notification_type_settings
              WHERE user_id = $1
              ORDER BY notification_kind ASC",
        )
        .bind(user_id.0)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;

        rows.into_iter().map(|(k,)| NotificationKind::try_from(k)).collect()
    }

    async fn disable_kind(&self, user_id: UserId, kind: NotificationKind) -> DomainResult<()> {
        sqlx::query(
            "INSERT INTO notification_type_settings (user_id, notification_kind)
             VALUES ($1, $2)
             ON CONFLICT (user_id, notification_kind) DO NOTHING",
        )
        .bind(user_id.0)
        .bind(kind.code())
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(())
    }

    async fn enable_kind(&self, user_id: UserId, kind: NotificationKind) -> DomainResult<()> {
        sqlx::query(
            "DELETE FROM notification_type_settings
              WHERE user_id = $1 AND notification_kind = $2",
        )
        .bind(user_id.0)
        .bind(kind.code())
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(())
    }
}
