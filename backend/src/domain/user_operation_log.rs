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
    /// 15: 投稿の編集(sd19-32)
    EditPost = 15,
    /// 16: プロフィールの編集(sd20-24)
    EditProfile = 16,
    /// 17: フォロー・解除(sd21-43・sd22-39)
    ToggleFollow = 17,
    /// 18: 相手別通知設定の切り替え(sd22-50)
    ToggleUserNotification = 18,
    /// 19: 通報の作成(sd06-24)
    CreateReport = 19,
    /// 25: イベントの投稿(sd09-45)
    CreateEvent = 25,
    /// 26: イベントの編集(sd09-62)
    UpdateEvent = 26,
    /// 27: イベントの中止(sd08-159)
    CancelEvent = 27,
    /// 28: イベントの削除(sd40-33)
    DeleteEvent = 28,
    /// 29: イベントへの参加・取り消し(sd08-43・62)
    ToggleEventParticipation = 29,
    /// 30: イベントのいいね・取り消し(sd07-53)
    ToggleEventLike = 30,
    /// 31: イベントの共有・取り消し(sd07-70)
    ToggleEventShare = 31,
    /// 32: イベントお知らせの投稿(sd08-80)
    CreateEventAnnouncement = 32,
    /// 33: イベント質問・返信の投稿(sd08-99・120)
    CreateEventQuestion = 33,
    /// 34: イベント質問・返信の削除(sd08-135)
    DeleteEventQuestion = 34,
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
            15 => "投稿の編集",
            16 => "プロフィールの編集",
            17 => "フォロー・解除",
            18 => "相手別通知設定の切り替え",
            19 => "通報の作成",
            25 => "イベントの投稿",
            26 => "イベントの編集",
            27 => "イベントの中止",
            28 => "イベントの削除",
            29 => "イベントへの参加・取り消し",
            30 => "イベントのいいね・取り消し",
            31 => "イベントの共有・取り消し",
            32 => "イベントお知らせの投稿",
            33 => "イベント質問・返信の投稿",
            34 => "イベント質問・返信の削除",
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
    /// ログ閲覧(sd29)の「対象」の種類。`operation_detail` から [`user_log_target`] で読み取る。
    /// 値は管理者操作ログの `target_type` と同じ書き方(`post`・`event`・`user` など)。対象の無い操作は `None`
    pub target_type: Option<String>,
    /// 「対象」の ID(`target_type` と一緒に入る)
    pub target_id: Option<i64>,
}

/// ログの対象(管理 Web のログ閲覧の「投稿 #1042」の形のもとになる、種類と ID)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UserLogTarget {
    pub target_type: &'static str,
    pub target_id: i64,
}

/// 通報(19)の `target_type=` に入りうる値(`ReportTargetType` の JSON 名)
const REPORT_TARGET_TYPES: [&str; 5] = ["post", "event", "user", "question", "direct_message"];

/// 操作種別と操作内容から、ログの対象を読み取る。
/// 操作内容の書き方は docs/design-docs/user-operation-types.md(例: `post_id=5`・`like:post_id=5`・
/// `room_id=3,message_id=75`・`report_id=1,target_type=user,target_id=5,reason=1`)。
/// 対象の無い操作(ログイン・プロフィールの編集など)と、読めない操作内容は `None`。
pub fn user_log_target(operation: i32, detail: Option<&str>) -> Option<UserLogTarget> {
    let detail = detail?;
    // 「like:」「follow:」などの頭の動きは外す(`=` より前に `:` があるときだけ)
    let body = match detail.split_once(':') {
        Some((head, rest)) if !head.contains('=') => rest,
        _ => detail,
    };
    let value = |key: &str| {
        body.split(',')
            .filter_map(|pair| pair.split_once('='))
            .find(|(k, _)| k.trim() == key)
            .map(|(_, v)| v.trim())
    };
    let id = |key: &str| value(key)?.parse::<i64>().ok().filter(|n| *n > 0);
    let target = |target_type: &'static str, key: &str| {
        id(key).map(|target_id| UserLogTarget { target_type, target_id })
    };
    match operation {
        7 => target("facility", "facility_id"),
        8 => target("facility_use_plan", "use_plan_id"),
        9..=15 => target("post", "post_id"),
        17 | 18 => target("user", "user_id"),
        19 => {
            let raw = value("target_type")?;
            let target_type = REPORT_TARGET_TYPES.into_iter().find(|t| *t == raw)?;
            target(target_type, "target_id")
        }
        25..=32 => target("event", "event_id"),
        33 | 34 => target("question", "question_id"),
        35..=37 => target("schedule", "schedule_id"),
        45 => target("direct_message", "message_id"),
        _ => None,
    }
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
        assert_eq!(UserOperation::EditPost.code(), 15);
        assert_eq!(UserOperation::EditProfile.code(), 16);
        assert_eq!(UserOperation::ToggleFollow.code(), 17);
        assert_eq!(UserOperation::ToggleUserNotification.code(), 18);
        assert_eq!(UserOperation::CreateReport.code(), 19);
        assert_eq!(UserOperation::CreateEvent.code(), 25);
        assert_eq!(UserOperation::UpdateEvent.code(), 26);
        assert_eq!(UserOperation::CancelEvent.code(), 27);
        assert_eq!(UserOperation::DeleteEvent.code(), 28);
        assert_eq!(UserOperation::ToggleEventParticipation.code(), 29);
        assert_eq!(UserOperation::ToggleEventLike.code(), 30);
        assert_eq!(UserOperation::ToggleEventShare.code(), 31);
        assert_eq!(UserOperation::CreateEventAnnouncement.code(), 32);
        assert_eq!(UserOperation::CreateEventQuestion.code(), 33);
        assert_eq!(UserOperation::DeleteEventQuestion.code(), 34);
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
        assert_eq!(UserOperation::label_for(15), "投稿の編集");
        assert_eq!(UserOperation::label_for(16), "プロフィールの編集");
        assert_eq!(UserOperation::label_for(17), "フォロー・解除");
        assert_eq!(UserOperation::label_for(18), "相手別通知設定の切り替え");
        assert_eq!(UserOperation::label_for(19), "通報の作成");
        assert_eq!(UserOperation::label_for(25), "イベントの投稿");
        assert_eq!(UserOperation::label_for(26), "イベントの編集");
        assert_eq!(UserOperation::label_for(27), "イベントの中止");
        assert_eq!(UserOperation::label_for(28), "イベントの削除");
        assert_eq!(UserOperation::label_for(29), "イベントへの参加・取り消し");
        assert_eq!(UserOperation::label_for(30), "イベントのいいね・取り消し");
        assert_eq!(UserOperation::label_for(31), "イベントの共有・取り消し");
        assert_eq!(UserOperation::label_for(32), "イベントお知らせの投稿");
        assert_eq!(UserOperation::label_for(33), "イベント質問・返信の投稿");
        assert_eq!(UserOperation::label_for(34), "イベント質問・返信の削除");
        assert_eq!(UserOperation::label_for(35), "予定の追加");
        assert_eq!(UserOperation::label_for(36), "予定の編集");
        assert_eq!(UserOperation::label_for(37), "予定の削除");
        assert_eq!(UserOperation::label_for(45), "ダイレクトメッセージの送信");
        assert_eq!(UserOperation::label_for(99), "その他");
    }

    #[test]
    fn 操作内容から対象の種類とidを読み取る() {
        let t =
            |op: i32, d: &str| user_log_target(op, Some(d)).map(|t| (t.target_type, t.target_id));
        assert_eq!(t(9, "post_id=1042"), Some(("post", 1042)));
        assert_eq!(t(10, "post_id=7,reply_to_id=3"), Some(("post", 7)));
        assert_eq!(t(11, "unlike:post_id=5"), Some(("post", 5)));
        assert_eq!(t(7, "facility_id=1,level=2"), Some(("facility", 1)));
        assert_eq!(t(8, "use_plan_id=4,facility_id=1"), Some(("facility_use_plan", 4)));
        assert_eq!(t(17, "follow:user_id=5"), Some(("user", 5)));
        assert_eq!(t(18, "off:user_id=6"), Some(("user", 6)));
        assert_eq!(
            t(19, "report_id=1,target_type=post,target_id=1031,reason=1"),
            Some(("post", 1031))
        );
        assert_eq!(
            t(19, "report_id=2,target_type=direct_message,target_id=9,reason=3"),
            Some(("direct_message", 9))
        );
        assert_eq!(t(25, "event_id=212"), Some(("event", 212)));
        assert_eq!(t(29, "join:event_id=8"), Some(("event", 8)));
        assert_eq!(t(32, "announcement_id=3,event_id=8"), Some(("event", 8)));
        assert_eq!(t(33, "question_id=4,reply_to_id=2,event_id=8"), Some(("question", 4)));
        assert_eq!(t(35, "schedule_id=11"), Some(("schedule", 11)));
        assert_eq!(t(45, "room_id=3,message_id=75"), Some(("direct_message", 75)));
    }

    #[test]
    fn 対象の無い操作と読めない操作内容はnone() {
        assert_eq!(user_log_target(1, None), None);
        assert_eq!(user_log_target(16, None), None);
        assert_eq!(user_log_target(3, Some("new_generation")), None);
        assert_eq!(user_log_target(9, Some("post_id=abc")), None);
        assert_eq!(user_log_target(9, Some("post_id=0")), None);
        assert_eq!(user_log_target(19, Some("report_id=1,target_type=unknown,target_id=5")), None);
        assert_eq!(user_log_target(99, Some("post_id=5")), None);
    }
}
