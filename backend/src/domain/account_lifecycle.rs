//! アカウント削除(sd23-51〜104)と 30 日以内のアカウント復活(sd02-34〜81)の横断データ操作 trait。
//! 複数テーブルへの論理削除・復元と件数更新(ADR-0009・ADR-0011)を 1 トランザクションで行う。
use async_trait::async_trait;
use chrono::{DateTime, Utc};

use crate::domain::error::DomainResult;
use crate::domain::user::UserId;

/// sd23-51〜104 の論理削除で更新した件数の要約。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AccountDeletionSummary {
    pub canceled_event_notifications: u64,
}

/// sd02-34〜81 のアカウント復活で復元した件数の要約。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AccountRestoreSummary {
    pub restored_posts: u64,
}

/// アカウント削除・復活のトランザクション境界。実装は infra に置く。
#[async_trait]
pub trait AccountLifecycleRepo: Send + Sync {
    /// sd23-51〜104: ユーザーに紐づく全データを同じ `deleted_at` で論理削除し、
    /// 関連する投稿/イベント/相手の件数を減算し、開催前・未中止イベントの参加者に中止通知を送る。
    async fn soft_delete_user_data(
        &self,
        user_id: UserId,
        deleted_at: DateTime<Utc>,
    ) -> DomainResult<AccountDeletionSummary>;

    /// sd02-34〜81: 指定した `deleted_at` で論理削除されたユーザーの全データを復元し、
    /// 関連する投稿/イベント/相手の件数を増やす。
    async fn restore_user_data(
        &self,
        user_id: UserId,
        deleted_at: DateTime<Utc>,
    ) -> DomainResult<AccountRestoreSummary>;
}
