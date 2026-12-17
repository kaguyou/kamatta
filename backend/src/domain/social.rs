//! 交流機能(sd19 プロフィール・sd20 プロフィール編集・sd21 フォロー一覧・sd22 ユーザープロフィール・
//! sd16 通知・sd06 通報)のドメイン型・検証規則・DM trait。
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::domain::department::DepartmentId;
use crate::domain::error::{DomainError, DomainResult};
use crate::domain::post::{PostId, PostItem, PostViewer, StoredPostItem};
use crate::domain::user::{UserId, UserType};

/// プロフィール表示名の最大文字数(`profiles.display_name VARCHAR(100)`)。
pub const MAX_DISPLAY_NAME_CHARS: usize = 100;
/// 自己紹介の最大文字数(`profiles.bio VARCHAR(200)`・product-specs/アカウントと設定.md)。
pub const MAX_BIO_CHARS: usize = 200;
/// 通報詳細の最大文字数(`reports.report_detail VARCHAR(500)`)。
pub const MAX_REPORT_DETAIL_CHARS: usize = 500;
/// フォロー一覧の名前検索クエリの最大文字数。
pub const MAX_FOLLOW_SEARCH_CHARS: usize = 100;
/// フォロー通知の種別コード(product-specs/通知.md・0009_code_values.sql)。
pub const NOTIFICATION_KIND_FOLLOW: i32 = 4;

/// 通報ID(`reports.report_id`)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ReportId(pub i64);

/// 通知ID(`notifications.notification_id`)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct NotificationId(pub i64);

// === プロフィール・編集(sd19・sd20・sd22) =================================================

/// DB から取得したプロフィール生データ(画像 URL 署名変換前)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredUserProfile {
    pub user_id: UserId,
    pub display_name: String,
    pub user_type: UserType,
    pub college: Option<String>,
    pub department_name: Option<String>,
    pub grade: Option<i32>,
    pub bio: Option<String>,
    /// DB 保存値(`profiles/{user_id}/...` または外部 URL)。
    pub icon_url: Option<String>,
    /// DB 保存値(`profiles/{user_id}/...` または外部 URL)。
    pub header_url: Option<String>,
    pub following_count: i32,
    pub follower_count: i32,
}

/// API 応答用のプロフィール詳細(sd19・sd20・sd22)。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UserProfileDetail {
    pub user_id: UserId,
    pub display_name: String,
    pub user_type: UserType,
    pub college: Option<String>,
    pub department_name: Option<String>,
    pub grade: Option<i32>,
    pub bio: Option<String>,
    pub icon_url: Option<String>,
    pub header_url: Option<String>,
    pub post_count: i64,
    pub following_count: i32,
    pub follower_count: i32,
}

/// sd19-2〜8: 自分のプロフィールと投稿一覧応答。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OwnProfileOutcome {
    pub profile: UserProfileDetail,
    pub posts: Vec<PostItem>,
}

/// sd19-19〜24: 自分が共有した投稿一覧応答。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SharedPostsOutcome {
    pub posts: Vec<PostItem>,
}

/// sd19-36〜41: 投稿の固定切り替え応答。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PinPostOutcome {
    pub post_id: PostId,
    pub is_pinned: bool,
}

/// sd19: 投稿の編集・固定切り替えの可否判定に使う最小情報。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PostAuthorActionTarget {
    pub post_id: PostId,
    pub author_id: UserId,
    pub reply_to_id: Option<PostId>,
    pub is_pinned: bool,
}

/// sd20-2〜8: プロフィール編集画面の初期データ。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EditableProfile {
    pub user_id: UserId,
    pub display_name: String,
    pub user_type: UserType,
    pub college: Option<String>,
    pub department_name: Option<String>,
    pub grade: Option<i32>,
    pub bio: Option<String>,
    /// 表示用 URL(署名済みまたは外部 URL)。
    pub icon_url: Option<String>,
    /// 保存用の元値(`profiles/...` または外部 URL)。未変更時にそのまま送り返す。
    pub icon_storage_path: Option<String>,
    /// 表示用 URL(署名済みまたは外部 URL)。
    pub header_url: Option<String>,
    /// 保存用の元値(`profiles/...` または外部 URL)。未変更時にそのまま送り返す。
    pub header_storage_path: Option<String>,
    /// 選べる学年一覧(学生のみ `[1, 2, 3, 4]`、教職員は空)。
    pub available_grades: Vec<i32>,
}

/// sd20-21: プロフィール更新の検証済み入力。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateProfileInput {
    pub display_name: String,
    pub grade: Option<i32>,
    pub bio: Option<String>,
    pub icon_url: Option<String>,
    pub header_url: Option<String>,
}

/// sd22-2〜19: 他ユーザーのプロフィール応答。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OtherUserProfileOutcome {
    pub profile: UserProfileDetail,
    pub is_self: bool,
    pub is_following: bool,
    pub is_followed_by: bool,
    pub notify_enabled: bool,
    pub posts: Vec<PostItem>,
}

// === フォロー一覧・フォロー切り替え・相手別通知(sd21・sd22) ==============================

/// sd21 のタブ種別。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FollowTab {
    Following,
    Followers,
}

/// sd21 の絞り込み・検索条件。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FollowFilter {
    pub query: Option<String>,
    pub college: Option<String>,
    pub department_id: Option<DepartmentId>,
    pub grade: Option<i32>,
}

impl FollowFilter {
    pub fn normalized(
        query: Option<&str>,
        college: Option<&str>,
        department_id: Option<i64>,
        grade: Option<i32>,
    ) -> DomainResult<Self> {
        let query = match query.map(|s| s.trim_matches([' ', '\u{3000}', '\t', '\r', '\n'])) {
            Some(q) if !q.is_empty() => {
                if q.chars().count() > MAX_FOLLOW_SEARCH_CHARS {
                    return Err(DomainError::Invalid(format!(
                        "検索文字は {MAX_FOLLOW_SEARCH_CHARS} 文字以内で入力してください"
                    )));
                }
                Some(q.to_string())
            }
            _ => None,
        };
        let college = college.map(str::trim).filter(|s| !s.is_empty()).map(String::from);
        let department_id = match department_id {
            Some(id) if id <= 0 => {
                return Err(DomainError::Invalid("department_id は 1 以上にする".into()));
            }
            Some(id) => Some(DepartmentId(id)),
            None => None,
        };
        let grade = match grade {
            Some(g) if !(1..=4).contains(&g) => {
                return Err(DomainError::Invalid("学年は 1〜4 で指定する".into()));
            }
            other => other,
        };
        Ok(Self { query, college, department_id, grade })
    }
}

/// DB から取得したフォロー一覧の 1 行(アイコン署名変換前)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredFollowUser {
    pub user_id: UserId,
    pub display_name: String,
    pub user_type: UserType,
    pub college: Option<String>,
    pub department_name: Option<String>,
    pub grade: Option<i32>,
    pub icon_url: Option<String>,
    pub is_following: bool,
    pub is_followed_by: bool,
}

/// API 応答のフォロー一覧 1 ユーザー分。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FollowUserItem {
    pub user_id: UserId,
    pub display_name: String,
    pub user_type: UserType,
    pub college: Option<String>,
    pub department_name: Option<String>,
    pub grade: Option<i32>,
    pub icon_url: Option<String>,
    pub is_self: bool,
    pub is_following: bool,
    pub is_followed_by: bool,
    pub is_mutual: bool,
}

/// sd21-2〜27: フォロー一覧応答。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FollowListOutcome {
    pub user_id: UserId,
    pub display_name: String,
    pub following_count: i32,
    pub follower_count: i32,
    pub tab: FollowTab,
    pub users: Vec<FollowUserItem>,
}

/// sd21-31〜46・sd22-27〜42: フォロー切り替え応答。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FollowToggleOutcome {
    pub user_id: UserId,
    pub following: bool,
    pub follower_count: i32,
}

/// sd22-44〜53: 相手別通知(ベル)切り替え応答。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UserNotificationToggleOutcome {
    pub user_id: UserId,
    pub notify_enabled: bool,
}

// === 通知一覧(sd16) =======================================================================

/// sd16 のタブ絞り込み(`fragment_notifications.xml`: すべて / 投稿 / イベント)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NotificationFilter {
    #[default]
    All,
    Posts,
    Events,
}

/// 通知を起こした相手の情報(ADR-0039)。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NotificationActor {
    pub user_id: UserId,
    pub display_name: String,
    pub user_type: UserType,
    pub icon_url: Option<String>,
}

/// DB から取得した通知 1 件(アイコン署名変換前)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredNotificationItem {
    pub notification_id: NotificationId,
    pub notification_kind: i32,
    pub detail: String,
    pub was_read: bool,
    pub created_at: DateTime<Utc>,
    pub actor: Option<NotificationActor>,
    /// 通知行に紐づく投稿ID(返信の場合はコメントID)。
    pub post_id: Option<PostId>,
    /// 画面遷移先の親投稿ID(返信の場合は親投稿ID、通常投稿はそのまま `post_id`)。
    pub target_post_id: Option<PostId>,
    /// sd16-9: 返信通知の場合は自分の親投稿本文、いいね/共有等の場合は対象投稿本文。
    pub target_post_preview: Option<String>,
    /// sd16-9: 返信通知の場合の返信本文。
    pub reply_body: Option<String>,
    pub event_id: Option<i64>,
    pub event_title: Option<String>,
}

/// API 応答の通知 1 件(sd16)。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NotificationItem {
    pub notification_id: NotificationId,
    pub notification_kind: i32,
    pub detail: String,
    /// 取得前に既読だったか(未読だった行は今回既読化されるが、UI 強調用に取得前状態を返す)。
    pub was_read: bool,
    pub created_at: DateTime<Utc>,
    pub actor: Option<NotificationActor>,
    pub post_id: Option<PostId>,
    pub target_post_id: Option<PostId>,
    pub target_post_preview: Option<String>,
    pub reply_body: Option<String>,
    pub event_id: Option<i64>,
    pub event_title: Option<String>,
}

/// sd16-2〜10: 通知一覧応答。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NotificationListOutcome {
    pub notifications: Vec<NotificationItem>,
    pub marked_read_count: u64,
}

// === 通報(sd06) ===========================================================================

/// sd06: 通報対象の種類(ADR-0053・product-specs/通報.md)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReportTargetType {
    Post,
    User,
    Event,
    Question,
    DirectMessage,
}

impl ReportTargetType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Post => "post",
            Self::User => "user",
            Self::Event => "event",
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
}

/// sd06: 通報理由(1〜7。product-specs/通報.md・0019_report_reason_codes.sql)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum ReportReason {
    /// 1: 嫌がらせ・誹謗中傷
    Harassment = 1,
    /// 2: 個人情報の晒し
    PersonalInfoLeak = 2,
    /// 3: 不適切な表現
    InappropriateExpression = 3,
    /// 4: 性的なコンテンツ
    SexualContent = 4,
    /// 5: なりすまし
    Impersonation = 5,
    /// 6: スパム
    Spam = 6,
    /// 7: その他(詳細必須)
    Other = 7,
}

impl ReportReason {
    pub fn code(self) -> i32 {
        self as i32
    }

    pub fn requires_detail(self) -> bool {
        matches!(self, Self::Other)
    }
}

impl TryFrom<i32> for ReportReason {
    type Error = DomainError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::Harassment),
            2 => Ok(Self::PersonalInfoLeak),
            3 => Ok(Self::InappropriateExpression),
            4 => Ok(Self::SexualContent),
            5 => Ok(Self::Impersonation),
            6 => Ok(Self::Spam),
            7 => Ok(Self::Other),
            other => Err(DomainError::Invalid(format!(
                "通報理由は 1〜7 で選択してください(指定値: {other})"
            ))),
        }
    }
}

/// sd06-2〜15: 通報画面上部に表示する対象の要約。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReportTargetPreview {
    pub target_type: ReportTargetType,
    pub target_id: i64,
    /// 投稿者・主催者・対象ユーザーの名前。
    pub display_name: String,
    /// 対象ユーザー区分(ユーザー通報時等)。
    pub user_type: Option<UserType>,
    /// 投稿本文・イベント名・所属など。
    pub summary: String,
    /// 投稿日時・イベント開始日時・送信日時(ユーザー通報では None)。
    pub occurred_at: Option<DateTime<Utc>>,
    /// 自分が未対応の通報をすでに送っているか。
    pub already_reported: bool,
}

/// sd06-21: 通報登録の検証済み入力。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreateReportInput {
    pub target_type: ReportTargetType,
    pub target_id: i64,
    pub reason: ReportReason,
    pub detail: Option<String>,
}

/// sd06-27: 通報登録応答。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CreateReportOutcome {
    pub report_id: ReportId,
    pub status: &'static str,
}

// === バリデーション関数 ===================================================================

/// sd20: プロフィール表示名を検証する(必須、1〜100 文字)。
pub fn validate_display_name(raw: &str) -> DomainResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(DomainError::Invalid("名前を入力してください".into()));
    }
    if trimmed.chars().count() > MAX_DISPLAY_NAME_CHARS {
        return Err(DomainError::Invalid(format!(
            "名前は {MAX_DISPLAY_NAME_CHARS} 文字以内で入力してください"
        )));
    }
    Ok(trimmed.to_string())
}

/// sd20: 自己紹介を検証する(任意、200 文字以内。空は None)。
pub fn validate_bio(raw: Option<&str>) -> DomainResult<Option<String>> {
    match raw.map(str::trim).filter(|s| !s.is_empty()) {
        None => Ok(None),
        Some(s) if s.chars().count() > MAX_BIO_CHARS => Err(DomainError::Invalid(format!(
            "自己紹介は {MAX_BIO_CHARS} 文字以内で入力してください"
        ))),
        Some(s) => Ok(Some(s.to_string())),
    }
}

/// sd20: 学年を検証する(学生は任意で 1〜4、教職員は設定不可: product-specs/アカウントと設定.md)。
pub fn validate_profile_grade(
    user_type: UserType,
    grade: Option<i32>,
) -> DomainResult<Option<i32>> {
    match (user_type, grade) {
        (UserType::Staff, Some(_)) => {
            Err(DomainError::Invalid("教職員は学年を設定できません".into()))
        }
        (UserType::Staff, None) => Ok(None),
        (UserType::Student, None) => Ok(None),
        (UserType::Student, Some(g)) if (1..=4).contains(&g) => Ok(Some(g)),
        (UserType::Student, Some(_)) => {
            Err(DomainError::Invalid("学年は 1〜4 で選択してください".into()))
        }
    }
}

/// sd06: 通報詳細を検証する(「その他(7)」なら空白・全角空白・改行・タブのみ不可で必須、最大 500 文字)。
pub fn validate_report_detail(
    reason: ReportReason,
    raw: Option<&str>,
) -> DomainResult<Option<String>> {
    let trimmed =
        raw.map(|s| s.trim_matches([' ', '\u{3000}', '\t', '\r', '\n'])).filter(|s| !s.is_empty());
    match trimmed {
        None => {
            if reason.requires_detail() {
                Err(DomainError::Invalid("「その他」を選んだ場合は詳細を入力してください".into()))
            } else {
                Ok(None)
            }
        }
        Some(s) => {
            if s.chars().count() > MAX_REPORT_DETAIL_CHARS {
                return Err(DomainError::Invalid(format!(
                    "詳細は {MAX_REPORT_DETAIL_CHARS} 文字以内で入力してください"
                )));
            }
            Ok(Some(s.to_string()))
        }
    }
}

// === DM の trait ==========================================================================

/// プロフィールDM・投稿DM(sd19・sd20・sd22 向け)。
#[async_trait]
pub trait SocialProfileRepo: Send + Sync {
    /// sd19-3・sd20-3・sd22-3: 利用中(未削除・未停止)ユーザーのプロフィールを取得する。
    async fn find_active_profile(&self, user_id: UserId)
    -> DomainResult<Option<StoredUserProfile>>;

    /// sd19-6〜8・sd22-12〜14: 指定ユーザーの公開範囲内トップレベル投稿一覧を取得する(固定した投稿を先頭)。
    async fn list_author_posts(
        &self,
        author_id: UserId,
        viewer: &PostViewer,
        limit: i64,
        offset: i64,
    ) -> DomainResult<Vec<StoredPostItem>>;

    /// 指定ユーザーの公開範囲内トップレベル投稿件数を取得する。
    async fn count_author_posts(&self, author_id: UserId, viewer: &PostViewer)
    -> DomainResult<i64>;

    /// sd19-21〜23: 指定ユーザーが共有した公開範囲内投稿一覧を取得する。
    async fn list_shared_posts(
        &self,
        user_id: UserId,
        viewer: &PostViewer,
        limit: i64,
        offset: i64,
    ) -> DomainResult<Vec<StoredPostItem>>;

    /// sd19-28・37: 編集・固定対象投稿のメタ情報を取得する(公開範囲外・削除済み・下書きは None)。
    async fn find_post_for_author_action(
        &self,
        post_id: PostId,
        viewer: &PostViewer,
    ) -> DomainResult<Option<PostAuthorActionTarget>>;

    /// sd19-29〜31: 投稿本文を更新し `updated_at` をセットする(product-specs/投稿とDM.md)。
    async fn update_post_body(
        &self,
        post_id: PostId,
        body: &str,
        updated_at: DateTime<Utc>,
    ) -> DomainResult<bool>;

    /// sd19-38〜40: 固定フラグを切り替える(`updated_at` は更新しない)。新しい `is_pinned` を返す。
    async fn toggle_post_pin(&self, post_id: PostId) -> DomainResult<Option<bool>>;

    /// sd20-21〜23: プロフィール(名前・学年・自己紹介・画像アドレス)を更新する。
    async fn update_profile(
        &self,
        user_id: UserId,
        input: &UpdateProfileInput,
    ) -> DomainResult<bool>;
}

/// フォロー通知(種別 4)の本文(sd21-35〜37・sd22-31〜33)。
pub const FOLLOW_NOTIFICATION_DETAIL: &str = "あなたをフォローしました";

/// フォロー・解除のユーザー操作ログ(種別 17)の `operation_detail`(`docs/design-docs/user-operation-types.md`)。
pub fn follow_log_detail(following: bool, target_user_id: UserId) -> String {
    format!("{}:user_id={}", if following { "follow" } else { "unfollow" }, target_user_id.0)
}

/// 通報のユーザー操作ログ(種別 19)の `operation_detail`(`docs/design-docs/user-operation-types.md`)。
pub fn report_log_detail(report_id: ReportId, input: &CreateReportInput) -> String {
    format!(
        "report_id={},target_type={},target_id={},reason={}",
        report_id.0,
        input.target_type.as_str(),
        input.target_id,
        input.reason.code()
    )
}

/// フォローDM・プロフィール件数更新・フォロー通知DM・ユーザー操作ログDM(sd21・sd22)。
/// フォロー登録/解除・`profiles` 件数 ±1・フォロー通知・操作ログは 1 トランザクションにまとめる(ADR-0086 の形 1)。
#[async_trait]
pub trait FollowRepo: Send + Sync {
    /// sd21-3〜26: 対象ユーザーのフォロー中/フォロワー一覧を取得する(名前検索・所属絞り込み対応)。
    async fn list_follows(
        &self,
        target_user_id: UserId,
        viewer_id: UserId,
        tab: FollowTab,
        filter: &FollowFilter,
        limit: i64,
        offset: i64,
    ) -> DomainResult<Vec<StoredFollowUser>>;

    /// sd22-6〜8: 閲覧者と対象ユーザーのフォロー関係 `(is_following, is_followed_by)` を返す。
    async fn find_relationship(
        &self,
        viewer_id: UserId,
        target_user_id: UserId,
    ) -> DomainResult<(bool, bool)>;

    /// sd21-32〜45・sd22-28〜41: フォローを切り替える。図では「フォローDM」「プロフィールDM」
    /// 「通知DM」「ユーザー操作ログDM」に分かれるが、1 つのトランザクションで行う(ADR-0086 の形 1)。
    /// - 2 人の `profiles` 行を user_id 昇順でロックする。どちらかが削除済み・利用停止中なら何も書かず `NotFound`
    /// - フォロー解除は物理削除(ADR-0009)、フォロー数・フォロワー数は行が動いたときだけ `± 1`(ADR-0011)
    /// - 新しくフォローしたときだけ、通知設定がオンの相手にフォロー通知(種別 4)を登録する
    /// - フォロー・解除(種別 17、[`follow_log_detail`])を記録する。どれかが失敗したら全部を戻す
    async fn toggle_follow(
        &self,
        follower_id: UserId,
        followee_id: UserId,
        now: DateTime<Utc>,
    ) -> DomainResult<FollowToggleOutcome>;
}

/// 相手別通知設定DM(sd22-9〜11・45〜49)。
#[async_trait]
pub trait UserNotificationSettingRepo: Send + Sync {
    /// sd22-9〜11: 指定ユーザーの通知(ベル)をオンにしているか取得する。
    async fn is_enabled(&self, setter_id: UserId, target_user_id: UserId) -> DomainResult<bool>;

    /// sd22-45〜49: 相手別通知設定の登録/解除を切り替え、新しい状態を返す。
    async fn toggle(
        &self,
        setter_id: UserId,
        target_user_id: UserId,
        now: DateTime<Utc>,
    ) -> DomainResult<bool>;
}

/// 通知DM(sd16-3〜8)。
#[async_trait]
pub trait NotificationRepo: Send + Sync {
    /// sd16-3〜8: 自分宛ての通知一覧を取得し、取得した未読行を既読にする(1 Tx)。
    /// 戻り値タプルは `(通知一覧(取得前の既読状態を保持), 今回既読にした件数)`。
    async fn list_and_mark_read(
        &self,
        user_id: UserId,
        filter: NotificationFilter,
        limit: i64,
        offset: i64,
    ) -> DomainResult<(Vec<StoredNotificationItem>, u64)>;
}

/// 通報DM・対象取得DM(sd06-3〜14・21〜23)。
/// 通報登録は `reports` と対象ごと 5 表(ADR-0053)の INSERT と未対応重複チェックを 1 Tx + 行ロックで行う(ADR-0086 の形 1)。
#[async_trait]
pub trait ReportRepo: Send + Sync {
    /// sd06-3〜14: 通報対象のプレビューを取得する(公開範囲外・削除済み・存在しない場合は None)。
    async fn find_target_preview(
        &self,
        viewer: &PostViewer,
        target_type: ReportTargetType,
        target_id: i64,
    ) -> DomainResult<Option<ReportTargetPreview>>;

    /// sd06-21〜26: 通報者の行ロック下で未対応重複を確認し、`reports` と対象表への登録と
    /// 通報(種別 19、[`report_log_detail`])のユーザー操作ログを 1 Tx で行う(ADR-0086 の形 1)。
    /// 未対応の通報がすでにあれば何も書かず `DomainError::Conflict("すでに通報済みです")` を返す。
    async fn create_report(
        &self,
        reporter_id: UserId,
        input: &CreateReportInput,
        reported_at: DateTime<Utc>,
    ) -> DomainResult<ReportId>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn プロフィール名と自己紹介と学年のバリデーションが仕様どおり動く() {
        assert!(validate_display_name("   ").is_err());
        assert_eq!(validate_display_name("  田中 太郎  ").expect("valid"), "田中 太郎");
        assert!(validate_display_name(&"あ".repeat(101)).is_err());

        assert_eq!(validate_bio(None).expect("none"), None);
        assert_eq!(validate_bio(Some("  ")).expect("blank"), None);
        assert_eq!(
            validate_bio(Some(&"あ".repeat(200))).expect("200").expect("some bio").chars().count(),
            200
        );
        assert!(validate_bio(Some(&"あ".repeat(201))).is_err());

        assert_eq!(validate_profile_grade(UserType::Student, Some(2)).expect("student 2"), Some(2));
        assert_eq!(validate_profile_grade(UserType::Student, None).expect("student none"), None);
        assert!(validate_profile_grade(UserType::Student, Some(0)).is_err());
        assert!(validate_profile_grade(UserType::Student, Some(5)).is_err());
        assert_eq!(validate_profile_grade(UserType::Staff, None).expect("staff none"), None);
        assert!(validate_profile_grade(UserType::Staff, Some(1)).is_err());
    }

    #[test]
    fn 通報理由と詳細のバリデーションが仕様どおり動く() {
        for code in 1..=7 {
            let r = ReportReason::try_from(code).expect("valid reason");
            assert_eq!(r.code(), code);
        }
        assert!(ReportReason::try_from(0).is_err());
        assert!(ReportReason::try_from(8).is_err());

        // その他(7)は空白・全角空白・改行・タブのみを拒否
        assert!(validate_report_detail(ReportReason::Other, None).is_err());
        assert!(validate_report_detail(ReportReason::Other, Some(" \u{3000}\t\r\n ")).is_err());
        assert_eq!(
            validate_report_detail(ReportReason::Other, Some(" 具体的な理由 ")).expect("other ok"),
            Some("具体的な理由".into())
        );

        // その他以外は詳細任意
        assert_eq!(validate_report_detail(ReportReason::Spam, None).expect("spam none"), None);
        assert_eq!(
            validate_report_detail(ReportReason::Spam, Some("  \u{3000} ")).expect("spam blank"),
            None
        );
        assert!(validate_report_detail(ReportReason::Spam, Some(&"あ".repeat(501))).is_err());
    }

    #[test]
    fn フォロー絞り込みと通報対象種別のパースが正しく動く() {
        assert_eq!(ReportTargetType::parse("post").expect("post"), ReportTargetType::Post);
        assert_eq!(ReportTargetType::parse("user").expect("user"), ReportTargetType::User);
        assert_eq!(ReportTargetType::parse("event").expect("event"), ReportTargetType::Event);
        assert_eq!(
            ReportTargetType::parse("question").expect("question"),
            ReportTargetType::Question
        );
        assert_eq!(
            ReportTargetType::parse("direct_message").expect("dm"),
            ReportTargetType::DirectMessage
        );
        assert!(ReportTargetType::parse("unknown").is_err());

        let f = FollowFilter::normalized(Some(" 田中　"), Some("ITカレッジ"), Some(3), Some(2))
            .expect("valid filter");
        assert_eq!(f.query.as_deref(), Some("田中"));
        assert_eq!(f.college.as_deref(), Some("ITカレッジ"));
        assert_eq!(f.department_id, Some(DepartmentId(3)));
        assert_eq!(f.grade, Some(2));
        assert!(FollowFilter::normalized(None, None, Some(0), None).is_err());
        assert!(FollowFilter::normalized(None, None, None, Some(5)).is_err());
    }
}
