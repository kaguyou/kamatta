//! アカウントの登録(sd02-18〜23・82〜87)・削除(sd23-51〜104)・30 日以内の復活(sd02-34〜81)の横断データ操作 trait。
//! 複数テーブルへの作成・論理削除・復元と件数更新(ADR-0009・ADR-0011)を 1 トランザクションで行う(ADR-0086 形 1)。
//! 図(classdiag/dm.puml)ではユーザーDM・プロフィールDM・投稿DM・いいねDM・フォローDM などを ctl が順に呼ぶが、
//! 途中で失敗して表どうしが食い違わないよう、ユースケースごとに 1 メソッドにまとめている。
use async_trait::async_trait;
use chrono::{DateTime, Utc};

use crate::domain::department::DepartmentId;
use crate::domain::error::DomainResult;
use crate::domain::user::{NewUser, UserId};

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
    /// sd02-18〜23・82〜87: アカウント(ユーザーDM「アカウントを登録する」)とプロフィール
    /// (プロフィールDM「プロフィールを作成する」)を 1 トランザクションで作る(ADR-0086)。
    /// どちらかが失敗したら両方とも残さない。同じ Googleアカウント・世代が既にあれば `Conflict`。
    async fn create_user_with_profile(
        &self,
        new_user: &NewUser,
        display_name: &str,
        department_id: Option<DepartmentId>,
    ) -> DomainResult<UserId>;

    /// sd23-51〜104: ユーザーに紐づく全データを同じ `deleted_at` で論理削除し、
    /// 関連する投稿/イベント/相手の件数を減算し、開催前・未中止イベントの参加者に中止通知を送る。
    async fn soft_delete_user_data(
        &self,
        user_id: UserId,
        deleted_at: DateTime<Utc>,
    ) -> DomainResult<AccountDeletionSummary>;

    /// sd02-34〜81: 指定した `deleted_at` で論理削除されたユーザーの全データを復元し、
    /// 関連する投稿/イベント/相手の件数を増やす。
    /// 相手(投稿・イベント・ほかのユーザー)が削除中の行は戻さず、件数も増やさない(#152 台帳 23)。
    async fn restore_user_data(
        &self,
        user_id: UserId,
        deleted_at: DateTime<Utc>,
    ) -> DomainResult<AccountRestoreSummary>;
}
