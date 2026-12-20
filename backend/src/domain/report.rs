//! 通報(エンティティ)と 通報DM・通報対応トランザクションの trait(sd25・sd26)。
//! 仕様: product-specs/通報.md、ADR-0050(停止は Googleアカウント)、ADR-0051(管理者操作ログ)、
//! ADR-0053(通報は 6 表)、ADR-0086(複数表の書き込みは 1 トランザクション)。
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::domain::admin_browsing::AdminUserState;
use crate::domain::admin_operation_log::AdminOperation;
use crate::domain::auto_login_token::AdminId;
use crate::domain::error::{DomainError, DomainResult};
use crate::domain::google_account::{GoogleAccountId, UserStatus};
use crate::domain::post::{PostId, PostMediaItem, PostVisibility, StoredPostMedia};
use crate::domain::user::{UserId, UserType};

/// 停止理由の最大文字数(`google_accounts.suspend_reason VARCHAR(500)`)。
pub const MAX_SUSPEND_REASON_CHARS: usize = 500;

/// 通報ID(`reports.report_id`)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ReportId(pub i64);

/// 通報の状態(`reports.report_status`: 1=未対応、2=対応済み。0009_code_values.sql)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[repr(i32)]
pub enum ReportStatus {
    Pending = 1,
    Resolved = 2,
}

impl ReportStatus {
    pub fn code(self) -> i32 {
        self as i32
    }
}

impl TryFrom<i32> for ReportStatus {
    type Error = DomainError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::Pending),
            2 => Ok(Self::Resolved),
            other => Err(DomainError::Internal(format!("reports.report_status が想定外: {other}"))),
        }
    }
}

/// 通報理由(`reports.report_reason`: 1〜7。product-specs/通報.md・0019_report_reason_codes.sql)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum ReportReason {
    Harassment = 1,
    PersonalInfo = 2,
    Inappropriate = 3,
    SexualContent = 4,
    Impersonation = 5,
    Spam = 6,
    Other = 7,
}

impl ReportReason {
    pub fn code(self) -> i32 {
        self as i32
    }

    pub fn requires_detail(self) -> bool {
        matches!(self, Self::Other)
    }

    /// 利用者の入力値(1〜7)を検証して `ReportReason` に変換する(範囲外は 400 Invalid)。
    pub fn from_input(value: i32) -> DomainResult<Self> {
        match value {
            1 => Ok(Self::Harassment),
            2 => Ok(Self::PersonalInfo),
            3 => Ok(Self::Inappropriate),
            4 => Ok(Self::SexualContent),
            5 => Ok(Self::Impersonation),
            6 => Ok(Self::Spam),
            7 => Ok(Self::Other),
            other => Err(DomainError::Invalid(format!(
                "通報理由は 1〜7 で選択してください(指定値: {other})"
            ))),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Harassment => "嫌がらせ・誹謗中傷",
            Self::PersonalInfo => "個人情報の晒し",
            Self::Inappropriate => "不適切な表現",
            Self::SexualContent => "性的なコンテンツ",
            Self::Impersonation => "なりすまし",
            Self::Spam => "スパム",
            Self::Other => "その他",
        }
    }
}

impl TryFrom<i32> for ReportReason {
    type Error = DomainError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::Harassment),
            2 => Ok(Self::PersonalInfo),
            3 => Ok(Self::Inappropriate),
            4 => Ok(Self::SexualContent),
            5 => Ok(Self::Impersonation),
            6 => Ok(Self::Spam),
            7 => Ok(Self::Other),
            other => Err(DomainError::Internal(format!("reports.report_reason が想定外: {other}"))),
        }
    }
}

/// 通報対象の種別(ADR-0053 の 5 つのサブタイプ表に対応)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReportTargetType {
    Post,
    Event,
    User,
    Question,
    DirectMessage,
}

impl ReportTargetType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Post => "post",
            Self::Event => "event",
            Self::User => "user",
            Self::Question => "question",
            Self::DirectMessage => "direct_message",
        }
    }

    pub fn parse(raw: &str) -> DomainResult<Self> {
        match raw.trim() {
            "post" => Ok(Self::Post),
            "user" => Ok(Self::User),
            "event" => Ok(Self::Event),
            "question" => Ok(Self::Question),
            "direct_message" => Ok(Self::DirectMessage),
            other => Err(DomainError::Invalid(format!("target_type が不正です: {other}"))),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Post => "投稿",
            Self::Event => "イベント",
            Self::User => "ユーザー",
            Self::Question => "イベントの質問",
            Self::DirectMessage => "ダイレクトメッセージ",
        }
    }
}

/// sd25 の一覧フィルタ。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportStatusFilter {
    All,
    Pending,
    Resolved,
}

/// sd26-16〜25: 対象削除後に通報を対応済みにするときの対応種別。
/// `PostDeleted`・`EventDeleted` は管理者が sd41・sd40 で消した直後、`AlreadyDeleted` は通報詳細を開いた時点で
/// 対象がもう削除されていた(投稿者・主催者が自分で消した)ときに画面から送る(product-specs/通報.md)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResolveReportAction {
    PostDeleted,
    EventDeleted,
    AlreadyDeleted,
}

impl ResolveReportAction {
    /// 通報対象の種別に対する対応内容(`reports.action_detail`)。組み合わせが合わなければ `None`。
    pub fn action_detail_for(self, target_type: ReportTargetType) -> Option<&'static str> {
        match (self, target_type) {
            (Self::PostDeleted, ReportTargetType::Post) => Some("投稿を削除"),
            (Self::EventDeleted, ReportTargetType::Event) => Some("イベントを削除"),
            (Self::AlreadyDeleted, ReportTargetType::Post) => Some("投稿は削除済み"),
            (Self::AlreadyDeleted, ReportTargetType::Event) => Some("イベントは削除済み"),
            _ => None,
        }
    }
}

/// sd26: 停止理由を検証する(product-specs/通報.md: 停止理由は必須・500 文字以内)。
pub fn validate_suspend_reason(raw: &str) -> DomainResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(DomainError::Invalid("停止理由を入力してください".into()));
    }
    if trimmed.chars().count() > MAX_SUSPEND_REASON_CHARS {
        return Err(DomainError::Invalid(format!(
            "停止理由は {MAX_SUSPEND_REASON_CHARS} 文字以内で入力してください"
        )));
    }
    Ok(trimmed.to_string())
}

/// sd25-2〜12: ダッシュボード件数。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReportDashboardCounts {
    pub pending_reports: i64,
    pub suspended_users: i64,
    pub pending_permission_requests: i64,
}

/// sd25: 通報一覧の 1 行。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReportListItem {
    pub report_id: ReportId,
    pub target_type: ReportTargetType,
    pub target_id: i64,
    pub target_summary: String,
    pub target_user_id: UserId,
    pub target_user_display_name: Option<String>,
    pub reporter_id: UserId,
    pub reporter_display_name: Option<String>,
    pub reason: i32,
    pub reason_label: String,
    pub detail: Option<String>,
    pub reported_at: DateTime<Utc>,
    pub status: ReportStatus,
    pub action_detail: Option<String>,
}

/// sd25: 通報一覧と件数の応答。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReportListOutcome {
    pub counts: ReportDashboardCounts,
    pub reports: Vec<ReportListItem>,
}

/// sd26: 通報者の情報。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReportReporterInfo {
    pub user_id: UserId,
    pub display_name: Option<String>,
    pub email: String,
}

/// sd26: 通報された投稿(添付 URL 署名変換前)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredReportPostTarget {
    pub post_id: PostId,
    pub reply_to_id: Option<PostId>,
    pub author_id: UserId,
    pub author_display_name: Option<String>,
    pub body: String,
    pub place: Option<String>,
    pub visibility: PostVisibility,
    pub posted_at: DateTime<Utc>,
    pub updated_at: Option<DateTime<Utc>>,
    pub is_deleted: bool,
    pub deleted_at: Option<DateTime<Utc>>,
    pub media: Vec<StoredPostMedia>,
}

/// sd26: 通報された投稿(API 応答)。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReportPostTarget {
    pub post_id: PostId,
    pub reply_to_id: Option<PostId>,
    pub author_id: UserId,
    pub author_display_name: Option<String>,
    pub body: String,
    pub place: Option<String>,
    pub visibility: PostVisibility,
    pub posted_at: DateTime<Utc>,
    pub updated_at: Option<DateTime<Utc>>,
    pub is_edited: bool,
    pub is_deleted: bool,
    pub deleted_at: Option<DateTime<Utc>>,
    pub media: Vec<PostMediaItem>,
}

/// sd26: 通報されたイベント。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReportEventTarget {
    pub event_id: i64,
    pub organizer_id: UserId,
    pub organizer_display_name: String,
    pub event_title: String,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    pub venue_type: i32,
    pub place_display: String,
    pub description: Option<String>,
    pub event_status: i32,
    pub cancel_reason: Option<String>,
    pub is_deleted: bool,
    pub deleted_at: Option<DateTime<Utc>>,
}

/// sd26: 通報されたアカウント。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReportUserTarget {
    pub user_id: UserId,
    pub display_name: Option<String>,
    pub email: String,
    pub user_type: UserType,
    pub student_number: Option<String>,
    pub generation: i32,
    pub college: Option<String>,
    pub department_name: Option<String>,
    pub grade: Option<i32>,
    pub state: AdminUserState,
    pub suspend_reason: Option<String>,
    pub suspended_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

/// sd26: 通報されたイベントの質問・回答。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReportQuestionTarget {
    pub question_id: i64,
    pub event_id: i64,
    pub event_title: String,
    pub author_id: UserId,
    pub author_display_name: Option<String>,
    pub reply_to_id: Option<i64>,
    pub body: String,
    pub posted_at: DateTime<Utc>,
    pub is_deleted: bool,
    pub deleted_at: Option<DateTime<Utc>>,
}

/// sd26: 通報されたダイレクトメッセージ。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReportDirectMessageTarget {
    pub direct_message_id: i64,
    pub room_id: i64,
    pub sender_id: UserId,
    pub sender_display_name: Option<String>,
    pub body: Option<String>,
    pub sent_at: DateTime<Utc>,
    pub is_deleted: bool,
    pub deleted_at: Option<DateTime<Utc>>,
}

/// sd26: 通報対象の詳細(署名変換前)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoredReportTargetDetail {
    Post(StoredReportPostTarget),
    Event(ReportEventTarget),
    User(ReportUserTarget),
    Question(ReportQuestionTarget),
    DirectMessage(ReportDirectMessageTarget),
}

/// sd26: 通報対象の詳細(API 応答)。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ReportTargetDetail {
    Post(ReportPostTarget),
    Event(ReportEventTarget),
    User(ReportUserTarget),
    Question(ReportQuestionTarget),
    DirectMessage(ReportDirectMessageTarget),
}

/// sd26: 通報詳細(添付 URL 署名変換前)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredReportDetail {
    pub report_id: ReportId,
    pub target_type: ReportTargetType,
    pub target_id: i64,
    pub reason: i32,
    pub reason_label: String,
    pub detail: Option<String>,
    pub reporter: ReportReporterInfo,
    pub reported_at: DateTime<Utc>,
    pub status: ReportStatus,
    pub action_detail: Option<String>,
    pub target_user_id: UserId,
    pub target_user_state: AdminUserState,
    pub target: StoredReportTargetDetail,
}

/// sd26: 通報詳細(API 応答)。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReportDetail {
    pub report_id: ReportId,
    pub target_type: ReportTargetType,
    pub target_id: i64,
    pub reason: i32,
    pub reason_label: String,
    pub detail: Option<String>,
    pub reporter: ReportReporterInfo,
    pub reported_at: DateTime<Utc>,
    pub status: ReportStatus,
    pub action_detail: Option<String>,
    pub target_user_id: UserId,
    pub target_user_state: AdminUserState,
    pub target: ReportTargetDetail,
}

/// sd26: 対応トランザクション内で行ロック(`FOR UPDATE`)して取得した通報情報。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LockedReportForAction {
    pub report_id: ReportId,
    pub status: ReportStatus,
    pub target_type: ReportTargetType,
    pub target_id: i64,
    pub target_is_deleted: bool,
    pub target_user_id: UserId,
    /// 対象ユーザーの人(`google_accounts` の主キー。Google の sub ではない: ADR-0087)
    pub target_google_account_id: GoogleAccountId,
    pub target_user_status: UserStatus,
}

/// sd26: 閉じる・対応済みにするの結果。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReportActionOutcome {
    pub report_id: ReportId,
    pub status: ReportStatus,
    pub action_detail: String,
}

/// sd26: アカウント停止の結果。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SuspendUserFromReportOutcome {
    pub report_id: ReportId,
    pub status: ReportStatus,
    pub action_detail: String,
    pub suspended_user_id: UserId,
}

/// sd26: 通報の対応(閉じる・アカウント停止・対応済み更新)を 1 トランザクションで行う操作境界(ADR-0086 の形 2)。
/// 図(`classdiag/dm.puml`)では、通報の取得・状態更新は通報DM、アカウントの停止はユーザーDM、
/// ログの記録は管理者操作ログDM の仕事。状態を見て 404/409 を `app` で判断しつつ複数表を 1 Tx で更新する。
#[async_trait]
pub trait ReportActionTx: Send {
    /// sd26-17・28・40: 通報行を排他ロック(`FOR UPDATE`)し、対象と対象ユーザーの状態を取得する。
    async fn lock_report(
        &mut self,
        report_id: ReportId,
    ) -> DomainResult<Option<LockedReportForAction>>;

    /// sd26-28〜30: 対象ユーザーの人(`google_accounts`)を利用停止中にする(ADR-0050)。
    /// 利用中(`user_status = 1`)の行だけを書き換え、更新できたら `true` を返す。
    async fn suspend_google_account(
        &mut self,
        google_account_id: GoogleAccountId,
        reason: &str,
        suspended_at: DateTime<Utc>,
    ) -> DomainResult<bool>;

    /// sd26(ADR-0010・ADR-0050): 対象人(`google_accounts`)の全世代ユーザーの自動ログイントークンを失効させる。
    /// 管理者としてのトークン(`admin_id IS NOT NULL`)は消さない。
    async fn revoke_user_tokens(&mut self, google_account_id: GoogleAccountId)
    -> DomainResult<u64>;

    /// sd26-17〜19・31〜33・40〜42: 未対応(`report_status = 1`)の通報を対応済みに更新する。
    async fn mark_report_resolved(
        &mut self,
        report_id: ReportId,
        action_detail: &str,
    ) -> DomainResult<bool>;

    /// sd26-34〜36(種別 7 `SuspendUser`)・43〜45(種別 9 `CloseReport`): 管理者操作ログを記録する。
    async fn record_admin_log(
        &mut self,
        admin_id: AdminId,
        operation: AdminOperation,
        target_id: i64,
        detail: Option<&str>,
        logged_at: DateTime<Utc>,
    ) -> DomainResult<()>;

    /// トランザクションを確定する。呼ばずにドロップした場合はロールバックされる。
    async fn commit(self: Box<Self>) -> DomainResult<()>;
}

/// 通報DM(sd25・sd26)および sd25 ダッシュボード件数取得の trait。
#[async_trait]
pub trait ReportRepo: Send + Sync {
    /// sd25-3〜5: 通報一覧を取得する(未対応優先、新しい順)。
    async fn list_reports(&self, status: ReportStatusFilter) -> DomainResult<Vec<ReportListItem>>;

    /// sd25-3〜5: 未対応の通報件数を取得する。
    async fn count_pending_reports(&self) -> DomainResult<i64>;

    /// sd25-6〜8(ユーザーDM): 停止済みアカウントの件数を取得する(人=Googleアカウント単位: product-specs/通報.md)。
    async fn count_suspended_users(&self) -> DomainResult<i64>;

    /// sd25-9〜11(管理操作権限申請DM): 承認待ちの管理操作権限申請の件数を取得する。
    async fn count_pending_permission_requests(&self) -> DomainResult<i64>;

    /// sd26-3〜14: 通報と通報対象(投稿・イベント・ユーザー・質問・DM)の詳細を取得する。
    async fn find_report_detail(
        &self,
        report_id: ReportId,
    ) -> DomainResult<Option<StoredReportDetail>>;

    /// sd26: 対応用トランザクションを開始する。
    async fn begin_action(&self) -> DomainResult<Box<dyn ReportActionTx>>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 通報理由1から7とステータスが仕様と一致する() {
        for code in 1..=7 {
            let reason = ReportReason::try_from(code).expect("valid reason");
            assert_eq!(reason.code(), code);
            assert!(!reason.label().is_empty());
            assert_eq!(ReportReason::from_input(code).expect("from_input"), reason);
            assert_eq!(reason.requires_detail(), code == 7);
        }
        assert!(matches!(ReportReason::try_from(0), Err(DomainError::Internal(_))));
        assert!(matches!(ReportReason::try_from(8), Err(DomainError::Internal(_))));
        assert!(matches!(ReportReason::from_input(0), Err(DomainError::Invalid(_))));
        assert!(matches!(ReportReason::from_input(8), Err(DomainError::Invalid(_))));

        assert_eq!(ReportStatus::try_from(1).expect("pending"), ReportStatus::Pending);
        assert_eq!(ReportStatus::try_from(2).expect("resolved"), ReportStatus::Resolved);
        assert!(ReportStatus::try_from(3).is_err());

        for (raw, expected) in [
            ("post", ReportTargetType::Post),
            ("user", ReportTargetType::User),
            ("event", ReportTargetType::Event),
            ("question", ReportTargetType::Question),
            ("direct_message", ReportTargetType::DirectMessage),
        ] {
            let parsed = ReportTargetType::parse(raw).expect("parse");
            assert_eq!(parsed, expected);
            assert_eq!(parsed.as_str(), raw);
        }
        assert!(matches!(ReportTargetType::parse("unknown"), Err(DomainError::Invalid(_))));
    }

    #[test]
    fn 対象削除後の対応内容は対象の種別と対応で決まり合わなければ_none() {
        use ReportTargetType::*;
        use ResolveReportAction::*;
        assert_eq!(PostDeleted.action_detail_for(Post), Some("投稿を削除"));
        assert_eq!(EventDeleted.action_detail_for(Event), Some("イベントを削除"));
        assert_eq!(AlreadyDeleted.action_detail_for(Post), Some("投稿は削除済み"));
        assert_eq!(AlreadyDeleted.action_detail_for(Event), Some("イベントは削除済み"));
        assert_eq!(PostDeleted.action_detail_for(Event), None);
        assert_eq!(EventDeleted.action_detail_for(Post), None);
        assert_eq!(AlreadyDeleted.action_detail_for(User), None);
        assert_eq!(AlreadyDeleted.action_detail_for(Question), None);
        assert_eq!(AlreadyDeleted.action_detail_for(DirectMessage), None);
    }

    #[test]
    fn 停止理由は空と全角空白と500文字超を弾く() {
        assert_eq!(validate_suspend_reason("　規約違反のため　").expect("ok"), "規約違反のため");
        assert!(validate_suspend_reason("   ").is_err());
        assert!(validate_suspend_reason("　\t\n").is_err());
        assert!(validate_suspend_reason(&"あ".repeat(501)).is_err());
        assert_eq!(
            validate_suspend_reason(&"あ".repeat(500)).expect("500 chars").chars().count(),
            500
        );
        // コードポイントで数える(UTF-16 で 2 単位の絵文字も 1 文字)
        assert_eq!(
            validate_suspend_reason(&"😀".repeat(500)).expect("500 emoji").chars().count(),
            500
        );
        assert!(validate_suspend_reason(&"😀".repeat(501)).is_err());
    }
}
