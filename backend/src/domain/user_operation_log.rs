//! ユーザー操作ログ(エンティティ)と ユーザー操作ログDM の trait。
//! 操作種別の一覧は docs/design-docs/user-operation-types.md。
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::Serialize;

use crate::domain::error::DomainResult;
use crate::domain::user::UserId;

/// ユーザー操作種別(`user_operation_logs.operation`)。
/// docs/design-docs/user-operation-types.md と番号を揃える。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum UserOperation {
    /// 1: ログイン(sd01-31)
    Login = 1,
    /// 2: 自動ログイン(sd01-9)
    AutoLogin = 2,
    /// 3: アカウント新規登録(sd02-27・sd02-91 の新規作成)
    Register = 3,
    /// 4: アカウント復活(sd02-91 の復活)
    RestoreAccount = 4,
    /// 5: ログアウト(sd23-41)
    Logout = 5,
    /// 6: アカウント削除(sd23-105)
    DeleteAccount = 6,
    /// 7: 混雑状況の選択(sd13-21)
    SelectCongestion = 7,
    /// 8: 施設利用予定の投稿(sd14-22)
    CreateFacilityUsePlan = 8,
    /// 9: 投稿の作成(sd04-47)
    CreatePost = 9,
    /// 10: コメントの作成(sd05-19)
    CreateComment = 10,
    /// 11: 投稿のいいね・取り消し(sd39-14)
    TogglePostLike = 11,
    /// 12: 投稿の共有・取り消し(sd39-31)
    TogglePostShare = 12,
    /// 13: アンケートへの投票(sd39-40)
    VotePoll = 13,
    /// 14: 投稿の削除(sd41-20)
    DeletePost = 14,
    /// 35: 予定の追加(sd12-23)
    CreateSchedule = 35,
    /// 36: 予定の編集(sd12-23)
    UpdateSchedule = 36,
    /// 37: 予定の削除(sd11-46)
    DeleteSchedule = 37,
    /// 45: ダイレクトメッセージの送信(sd18-27)
    SendDirectMessage = 45,
}

impl UserOperation {
    pub fn code(self) -> i32 {
        self as i32
    }

    /// 番号から画面表示用の操作名を返す(将来の他スライスで追加される番号にも耐える)。
    pub fn label_for(code: i32) -> &'static str {
        match code {
            1 => "ログイン",
            2 => "自動ログイン",
            3 => "アカウント新規登録",
            4 => "アカウント復活",
            5 => "ログアウト",
            6 => "アカウント削除",
            7 => "混雑状況の選択",
            8 => "施設利用予定の投稿",
            9 => "投稿の作成",
            10 => "コメントの作成",
            11 => "投稿のいいね・取り消し",
            12 => "投稿の共有・取り消し",
            13 => "アンケートへの投票",
            14 => "投稿の削除",
            35 => "予定の追加",
            36 => "予定の編集",
            37 => "予定の削除",
            45 => "ダイレクトメッセージの送信",
            _ => "その他",
        }
    }
}

/// sd29: ユーザー操作ログの 1 行。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UserOperationLogEntry {
    pub log_id: i64,
    pub user_id: UserId,
    pub user_display_name: Option<String>,
    pub user_email: String,
    pub logged_at: DateTime<Utc>,
    pub operation: i32,
    pub operation_label: String,
    pub operation_detail: Option<String>,
}

/// ユーザー操作ログDM。
#[async_trait]
pub trait UserOperationLogRepo: Send + Sync {
    /// ユーザーの操作を 1 行記録する(sd01-9・sd01-31・sd02-27・sd02-91・sd23-41・sd23-105)。
    async fn record(
        &self,
        user_id: UserId,
        operation: UserOperation,
        detail: Option<&str>,
        logged_at: DateTime<Utc>,
    ) -> DomainResult<()>;

    /// sd29-3・12: ユーザーの操作履歴を新しい順に取得する。
    async fn list_recent(
        &self,
        limit: i64,
        offset: i64,
    ) -> DomainResult<Vec<UserOperationLogEntry>>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 操作種別の番号が仕様と一致する() {
        assert_eq!(UserOperation::Login.code(), 1);
        assert_eq!(UserOperation::AutoLogin.code(), 2);
        assert_eq!(UserOperation::Register.code(), 3);
        assert_eq!(UserOperation::RestoreAccount.code(), 4);
        assert_eq!(UserOperation::Logout.code(), 5);
        assert_eq!(UserOperation::DeleteAccount.code(), 6);
        assert_eq!(UserOperation::SelectCongestion.code(), 7);
        assert_eq!(UserOperation::CreateFacilityUsePlan.code(), 8);
        assert_eq!(UserOperation::CreatePost.code(), 9);
        assert_eq!(UserOperation::CreateComment.code(), 10);
        assert_eq!(UserOperation::TogglePostLike.code(), 11);
        assert_eq!(UserOperation::TogglePostShare.code(), 12);
        assert_eq!(UserOperation::VotePoll.code(), 13);
        assert_eq!(UserOperation::DeletePost.code(), 14);
        assert_eq!(UserOperation::CreateSchedule.code(), 35);
        assert_eq!(UserOperation::UpdateSchedule.code(), 36);
        assert_eq!(UserOperation::DeleteSchedule.code(), 37);
        assert_eq!(UserOperation::SendDirectMessage.code(), 45);

        assert_eq!(UserOperation::label_for(1), "ログイン");
        assert_eq!(UserOperation::label_for(2), "自動ログイン");
        assert_eq!(UserOperation::label_for(3), "アカウント新規登録");
        assert_eq!(UserOperation::label_for(4), "アカウント復活");
        assert_eq!(UserOperation::label_for(5), "ログアウト");
        assert_eq!(UserOperation::label_for(6), "アカウント削除");
        assert_eq!(UserOperation::label_for(7), "混雑状況の選択");
        assert_eq!(UserOperation::label_for(8), "施設利用予定の投稿");
        assert_eq!(UserOperation::label_for(9), "投稿の作成");
        assert_eq!(UserOperation::label_for(10), "コメントの作成");
        assert_eq!(UserOperation::label_for(11), "投稿のいいね・取り消し");
        assert_eq!(UserOperation::label_for(12), "投稿の共有・取り消し");
        assert_eq!(UserOperation::label_for(13), "アンケートへの投票");
        assert_eq!(UserOperation::label_for(14), "投稿の削除");
        assert_eq!(UserOperation::label_for(35), "予定の追加");
        assert_eq!(UserOperation::label_for(36), "予定の編集");
        assert_eq!(UserOperation::label_for(37), "予定の削除");
        assert_eq!(UserOperation::label_for(45), "ダイレクトメッセージの送信");
        assert_eq!(UserOperation::label_for(99), "その他");
    }
}
