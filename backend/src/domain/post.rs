//! 投稿(エンティティ)・公開範囲・アンケート・リアクションと各 DM の trait(sd03・04・05・10・39・41)。
use std::collections::HashSet;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::domain::auto_login_token::Principal;
use crate::domain::department::DepartmentId;
use crate::domain::error::{DomainError, DomainResult};
use crate::domain::media::MediaKind;
use crate::domain::user::{UserId, UserType};

/// 投稿本文の最大文字数(`posts.post_body VARCHAR(300)`)。
pub const MAX_POST_BODY_CHARS: usize = 300;
/// 場所の最大文字数(`posts.post_place VARCHAR(255)`)。
pub const MAX_POST_PLACE_CHARS: usize = 255;
/// アンケート選択肢の最小個数(sd04-52)。
pub const MIN_POLL_OPTIONS: usize = 2;
/// アンケート選択肢の最大個数(sd04-52・`ck_poll_options_sort_order`)。
pub const MAX_POLL_OPTIONS: usize = 4;
/// アンケート選択肢の最大文字数(sd04-52・`poll_options.option_text VARCHAR(30)`)。
pub const MAX_POLL_OPTION_CHARS: usize = 30;
/// タイムライン 1 回の既定取得件数。
pub const DEFAULT_TIMELINE_LIMIT: i64 = 20;
/// タイムライン 1 回の最大取得件数。
pub const MAX_TIMELINE_LIMIT: i64 = 100;

/// 通知種別(product-specs/通知.md・0009_code_values.sql)。
pub const NOTIFICATION_KIND_LIKE: i32 = 1;
pub const NOTIFICATION_KIND_SHARE: i32 = 2;
pub const NOTIFICATION_KIND_REPLY: i32 = 3;
pub const NOTIFICATION_KIND_NEW_POST: i32 = 5;

/// 投稿ID(`posts.post_id`)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PostId(pub i64);

/// 投稿の公開範囲(`posts.visibility`: 1=学内全体、2=選んだ学科だけ、0010_visibility_targets.sql)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[repr(i32)]
pub enum PostVisibility {
    WholeCampus = 1,
    SelectedDepartments = 2,
}

impl PostVisibility {
    pub fn code(self) -> i32 {
        self as i32
    }
}

impl TryFrom<i32> for PostVisibility {
    type Error = DomainError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::WholeCampus),
            2 => Ok(Self::SelectedDepartments),
            other => Err(DomainError::Internal(format!("posts.visibility が想定外: {other}"))),
        }
    }
}

/// タイムラインのタブ区分(sd03・sd10)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimelineTab {
    All,
    Following,
}

/// 閲覧者(公開範囲の判定に必要な最小情報: product-specs/アカウントと設定.md)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PostViewer {
    pub user_id: UserId,
    pub user_type: UserType,
    pub department_id: Option<DepartmentId>,
}

impl PostViewer {
    /// product-specs/アカウントと設定.md の公開範囲ルールを純粋に判定する。
    /// - 学内全体(1): 全員閲覧可
    /// - 投稿者本人: 常に閲覧可
    /// - 教職員(`UserType::Staff`): すべて閲覧可
    /// - コメントの親投稿の投稿者(`parent_author_id == Some(viewer)`): 選択学科に入っていなくても閲覧可
    /// - 選んだ学科だけ(2): 閲覧者の所属学科が公開先に含まれる場合のみ閲覧可
    pub fn can_view(
        &self,
        author_id: UserId,
        visibility: PostVisibility,
        target_department_ids: &[DepartmentId],
        parent_author_id: Option<UserId>,
    ) -> bool {
        if visibility == PostVisibility::WholeCampus {
            return true;
        }
        if author_id == self.user_id {
            return true;
        }
        if parent_author_id == Some(self.user_id) {
            return true;
        }
        if self.user_type == UserType::Staff {
            return true;
        }
        self.department_id.is_some_and(|dept| target_department_ids.contains(&dept))
    }
}

/// sd03・sd10 の絞り込み条件(product-specs/アカウントと設定.md: カレッジ・学科・学年)。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PostFilter {
    pub college: Option<String>,
    pub department_id: Option<DepartmentId>,
    pub grade: Option<i32>,
}

impl PostFilter {
    pub fn normalized(
        college: Option<&str>,
        department_id: Option<i64>,
        grade: Option<i32>,
    ) -> DomainResult<Self> {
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
        Ok(Self { college, department_id, grade })
    }
}

/// 投稿作成時に添付する写真・動画の指定。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewPostMedia {
    pub file_kind: MediaKind,
    pub storage_paths: Vec<String>,
}

/// sd04-24: 投稿公開の検証済み入力。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreatePostInput {
    pub draft_id: Option<PostId>,
    pub body: String,
    pub visibility: PostVisibility,
    pub department_ids: Vec<DepartmentId>,
    pub place: Option<String>,
    pub media: Option<NewPostMedia>,
    pub poll_options: Vec<String>,
}

/// sd04-56: 下書き保存の検証済み入力。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveDraftInput {
    pub draft_id: Option<PostId>,
    pub body: String,
    pub visibility: PostVisibility,
    pub department_ids: Vec<DepartmentId>,
    pub place: Option<String>,
    pub poll_options: Vec<String>,
}

/// 投稿者情報(タイムライン・詳細で表示)。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PostAuthor {
    pub user_id: UserId,
    pub display_name: String,
    pub user_type: UserType,
    pub college: Option<String>,
    pub department_name: Option<String>,
    pub grade: Option<i32>,
    pub icon_url: Option<String>,
}

/// DB に保存された添付ファイル情報(署名付き閲覧 URL に変換する前)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredPostMedia {
    pub sort_order: i32,
    pub file_kind: MediaKind,
    pub storage_path: String,
}

/// API 応答の添付ファイル情報(署名付き閲覧 URL 変換後)。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PostMediaItem {
    pub sort_order: i32,
    pub file_kind: MediaKind,
    pub url: String,
}

/// アンケート選択肢の集計結果 1 件。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PollOptionItem {
    pub sort_order: i32,
    pub option_text: String,
    pub vote_count: i64,
}

/// 投稿に付くアンケート情報。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PostPoll {
    pub options: Vec<PollOptionItem>,
    pub total_votes: i64,
    pub my_vote: Option<i32>,
}

/// DM から取得した投稿データ(メディア URL 署名変換前)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredPostItem {
    pub post_id: PostId,
    pub reply_to_id: Option<PostId>,
    pub author: PostAuthor,
    pub body: String,
    pub place: Option<String>,
    pub visibility: PostVisibility,
    pub visibility_department_ids: Vec<DepartmentId>,
    pub posted_at: DateTime<Utc>,
    pub updated_at: Option<DateTime<Utc>>,
    pub is_pinned: bool,
    pub like_count: i32,
    pub share_count: i32,
    pub comment_count: i64,
    pub liked_by_me: bool,
    pub shared_by_me: bool,
    pub shared_by_display_name: Option<String>,
    pub media: Vec<StoredPostMedia>,
    pub poll: Option<PostPoll>,
}

/// API 応答の投稿 1 件。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PostItem {
    pub post_id: PostId,
    pub reply_to_id: Option<PostId>,
    pub author: PostAuthor,
    pub body: String,
    pub place: Option<String>,
    pub visibility: PostVisibility,
    pub visibility_department_ids: Vec<DepartmentId>,
    pub posted_at: DateTime<Utc>,
    pub updated_at: Option<DateTime<Utc>>,
    /// product-specs/投稿とDM.md: 更新日時が入っていれば「編集済み」と表示する。
    pub is_edited: bool,
    pub is_pinned: bool,
    pub like_count: i32,
    pub share_count: i32,
    pub comment_count: i64,
    pub liked_by_me: bool,
    pub shared_by_me: bool,
    pub can_delete: bool,
    pub shared_by_display_name: Option<String>,
    pub media: Vec<PostMediaItem>,
    pub poll: Option<PostPoll>,
}

impl StoredPostItem {
    pub fn into_post_item(self, viewer_id: UserId, media: Vec<PostMediaItem>) -> PostItem {
        let is_edited = self.updated_at.is_some();
        let can_delete = self.author.user_id == viewer_id;
        PostItem {
            post_id: self.post_id,
            reply_to_id: self.reply_to_id,
            author: self.author,
            body: self.body,
            place: self.place,
            visibility: self.visibility,
            visibility_department_ids: self.visibility_department_ids,
            posted_at: self.posted_at,
            updated_at: self.updated_at,
            is_edited,
            is_pinned: self.is_pinned,
            like_count: self.like_count,
            share_count: self.share_count,
            comment_count: self.comment_count,
            liked_by_me: self.liked_by_me,
            shared_by_me: self.shared_by_me,
            can_delete,
            shared_by_display_name: self.shared_by_display_name,
            media,
            poll: self.poll,
        }
    }
}

/// sd04-8〜17・56: 下書き 1 件(公開範囲と選んだ学科も保持: product-specs/アカウントと設定.md)。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DraftItem {
    pub post_id: PostId,
    pub body: String,
    pub place: Option<String>,
    pub visibility: PostVisibility,
    pub visibility_department_ids: Vec<DepartmentId>,
    pub poll_options: Vec<String>,
    pub saved_at: DateTime<Utc>,
}

/// sd03-2〜9: 全体タイムライン応答。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TimelineOutcome {
    pub posts: Vec<PostItem>,
    pub has_unread_dm: bool,
}

/// sd03-13〜20: フォロー中タイムライン応答。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FollowingTimelineOutcome {
    pub posts: Vec<PostItem>,
}

/// sd05-2〜9: 投稿詳細応答。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PostDetailOutcome {
    pub post: PostItem,
    pub comments: Vec<PostItem>,
}

/// sd10-8〜18: 絞り込み該当件数応答。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PostCountOutcome {
    pub count: i64,
}

/// sd39-2〜17: いいね切り替え応答。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LikeToggleOutcome {
    pub post_id: PostId,
    pub liked: bool,
    pub like_count: i32,
}

/// sd39-19〜34: 共有切り替え応答。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ShareToggleOutcome {
    pub post_id: PostId,
    pub shared: bool,
    pub share_count: i32,
}

/// sd39-36〜46: アンケート投票応答。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PollVoteOutcome {
    pub post_id: PostId,
    pub already_voted: bool,
    pub poll: PostPoll,
}

/// sd41-4〜26: 投稿削除応答。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DeletePostOutcome {
    pub post_id: PostId,
    pub status: &'static str,
}

/// コメント作成・リアクション時に参照する公開済み投稿のメタ情報。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisiblePostMeta {
    pub post_id: PostId,
    /// コメントなら親の投稿 ID(コメントへのコメントを断るのに使う)。
    pub reply_to_id: Option<PostId>,
    pub author_id: UserId,
    pub visibility: PostVisibility,
    pub visibility_department_ids: Vec<DepartmentId>,
}

/// sd41-5: 削除可否判定に使う投稿の最小情報。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PostDeleteTarget {
    pub post_id: PostId,
    pub author_id: UserId,
    pub visibility: PostVisibility,
    pub visibility_department_ids: Vec<DepartmentId>,
    pub parent_author_id: Option<UserId>,
    pub is_draft: bool,
}

// === バリデーション関数 =================================================================

/// 公開する投稿・コメント本文を検証する(空不可、300 文字以内)。
pub fn validate_published_body(raw: &str) -> DomainResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(DomainError::Invalid("本文を入力してください".into()));
    }
    if trimmed.chars().count() > MAX_POST_BODY_CHARS {
        return Err(DomainError::Invalid(format!(
            "本文は {MAX_POST_BODY_CHARS} 文字以内で入力してください"
        )));
    }
    Ok(trimmed.to_string())
}

/// 下書き本文を検証する(空も可、300 文字以内)。
pub fn validate_draft_body(raw: &str) -> DomainResult<String> {
    let trimmed = raw.trim();
    if trimmed.chars().count() > MAX_POST_BODY_CHARS {
        return Err(DomainError::Invalid(format!(
            "本文は {MAX_POST_BODY_CHARS} 文字以内で入力してください"
        )));
    }
    Ok(trimmed.to_string())
}

/// 場所を検証する(任意、空は None、255 文字以内)。
pub fn validate_place(raw: Option<&str>) -> DomainResult<Option<String>> {
    match raw.map(str::trim).filter(|s| !s.is_empty()) {
        None => Ok(None),
        Some(s) if s.chars().count() > MAX_POST_PLACE_CHARS => Err(DomainError::Invalid(format!(
            "場所は {MAX_POST_PLACE_CHARS} 文字以内で入力してください"
        ))),
        Some(s) => Ok(Some(s.to_string())),
    }
}

/// 公開時のアンケート選択肢を検証する(未指定または 2〜4 個、各 1〜30 文字: sd04-52)。
pub fn validate_published_poll_options(raw: &[String]) -> DomainResult<Vec<String>> {
    if raw.is_empty() {
        return Ok(Vec::new());
    }
    if !(MIN_POLL_OPTIONS..=MAX_POLL_OPTIONS).contains(&raw.len()) {
        return Err(DomainError::Invalid(format!(
            "アンケートの選択肢は {MIN_POLL_OPTIONS}〜{MAX_POLL_OPTIONS} 個にしてください"
        )));
    }
    let mut out = Vec::with_capacity(raw.len());
    for item in raw {
        let t = item.trim();
        if t.is_empty() {
            return Err(DomainError::Invalid("空のアンケート選択肢は登録できません".into()));
        }
        if t.chars().count() > MAX_POLL_OPTION_CHARS {
            return Err(DomainError::Invalid(format!(
                "アンケートの選択肢は {MAX_POLL_OPTION_CHARS} 文字以内にしてください"
            )));
        }
        out.push(t.to_string());
    }
    Ok(out)
}

/// 下書き保存時のアンケート選択肢を検証する(0〜4 個、各 30 文字以内)。
pub fn validate_draft_poll_options(raw: &[String]) -> DomainResult<Vec<String>> {
    let non_empty: Vec<String> =
        raw.iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
    if non_empty.len() > MAX_POLL_OPTIONS {
        return Err(DomainError::Invalid(format!(
            "アンケートの選択肢は {MAX_POLL_OPTIONS} 個以内にしてください"
        )));
    }
    for item in &non_empty {
        if item.chars().count() > MAX_POLL_OPTION_CHARS {
            return Err(DomainError::Invalid(format!(
                "アンケートの選択肢は {MAX_POLL_OPTION_CHARS} 文字以内にしてください"
            )));
        }
    }
    Ok(non_empty)
}

/// 公開範囲と公開先学科ID を検証・重複除去する(product-specs/アカウントと設定.md)。
/// `require_targets_when_selected` が true(公開時)なら、選んだ学科だけのときに 1 件以上必須。
pub fn validate_visibility(
    visibility: PostVisibility,
    department_ids: &[DepartmentId],
    require_targets_when_selected: bool,
) -> DomainResult<Vec<DepartmentId>> {
    let mut seen = HashSet::new();
    let mut deduped = Vec::new();
    for &id in department_ids {
        if id.0 <= 0 {
            return Err(DomainError::Invalid("公開先の学科ID が不正です".into()));
        }
        if seen.insert(id) {
            deduped.push(id);
        }
    }
    match visibility {
        PostVisibility::WholeCampus => {
            if !deduped.is_empty() {
                return Err(DomainError::Invalid(
                    "公開範囲が学内全体のときは公開先学科を指定できません".into(),
                ));
            }
        }
        PostVisibility::SelectedDepartments => {
            if require_targets_when_selected && deduped.is_empty() {
                return Err(DomainError::Invalid(
                    "公開範囲が選んだ学科だけのときは学科を 1 つ以上選んでください".into(),
                ));
            }
        }
    }
    Ok(deduped)
}

/// limit / offset を検証して既定値を補う。
pub fn normalize_limit_offset(limit: Option<i64>, offset: Option<i64>) -> DomainResult<(i64, i64)> {
    let limit = limit.unwrap_or(DEFAULT_TIMELINE_LIMIT);
    let offset = offset.unwrap_or(0);
    if !(1..=MAX_TIMELINE_LIMIT).contains(&limit) {
        return Err(DomainError::Invalid(format!(
            "limit は 1〜{MAX_TIMELINE_LIMIT} で指定してください"
        )));
    }
    if offset < 0 {
        return Err(DomainError::Invalid("offset は 0 以上にしてください".into()));
    }
    Ok((limit, offset))
}

/// sd04・sd41 のユーザー操作ログ(種別 9・14)の `operation_detail`(`docs/design-docs/user-operation-types.md`)。
pub fn post_log_detail(post_id: PostId) -> String {
    format!("post_id={}", post_id.0)
}

// === DM の trait ========================================================================

/// 投稿DM・写真動画DM・アンケート選択肢DM・アンケート投票DM・いいねDM・共有DM・公開先DM の責務。
/// 図では DM が分かれているが、投稿の保存と削除を 1 つのトランザクションで行うため 1 つにまとめた(ADR-0086 の形 1)。
#[async_trait]
pub trait PostRepo: Send + Sync {
    /// 閲覧者(区分・所属学科)を取得する。
    async fn find_viewer(&self, user_id: UserId) -> DomainResult<Option<PostViewer>>;

    /// sd03-3〜5: 全体タイムラインの公開範囲内投稿を取得する。
    async fn list_timeline(
        &self,
        viewer: &PostViewer,
        filter: &PostFilter,
        limit: i64,
        offset: i64,
    ) -> DomainResult<Vec<StoredPostItem>>;

    /// sd03-17〜19: フォロー中タイムラインの公開範囲内投稿を取得する(フォロー中ユーザーの投稿と共有)。
    async fn list_following_timeline(
        &self,
        viewer: &PostViewer,
        followee_ids: &[UserId],
        filter: &PostFilter,
        limit: i64,
        offset: i64,
    ) -> DomainResult<Vec<StoredPostItem>>;

    /// sd10-9〜11: 公開範囲内で絞り込み条件に一致する投稿件数を数える。
    async fn count_timeline(
        &self,
        viewer: &PostViewer,
        followee_ids: Option<&[UserId]>,
        filter: &PostFilter,
    ) -> DomainResult<i64>;

    /// sd04-9〜14: 自分の下書き一覧(公開先・アンケート選択肢つき)を取得する。
    async fn list_drafts(&self, author_id: UserId) -> DomainResult<Vec<DraftItem>>;

    /// sd04-56〜62: 下書きを新規作成または上書き保存する(updated_at は入れない)。
    async fn save_draft(
        &self,
        author_id: UserId,
        input: &SaveDraftInput,
        now: DateTime<Utc>,
    ) -> DomainResult<Option<DraftItem>>;

    /// sd04-28〜33・38〜40・47〜49: 新規投稿を公開登録し、投稿作成(種別 9)のユーザー操作ログも書く。
    /// 図では投稿DM・写真動画DM・アンケート選択肢DM・公開先DM・ユーザー操作ログDM に分かれるが、
    /// 1 つのトランザクションで行う(ADR-0086 の形 1)。ログが書けなければ投稿も残さない。
    async fn publish_new_post(
        &self,
        author_id: UserId,
        input: &CreatePostInput,
        now: DateTime<Utc>,
    ) -> DomainResult<PostId>;

    /// sd04-25〜27・31〜37・47〜49: 自分の下書きを公開し(updated_at は入れない: product-specs/投稿とDM.md)、
    /// 投稿作成(種別 9)のユーザー操作ログも書く。
    /// 図では投稿DM・写真動画DM・アンケート選択肢DM・公開先DM・ユーザー操作ログDM に分かれるが、
    /// 1 つのトランザクションで行う(ADR-0086 の形 1)。対象が無ければ何も書かず `Ok(None)`。
    async fn publish_draft_post(
        &self,
        author_id: UserId,
        draft_id: PostId,
        input: &CreatePostInput,
        now: DateTime<Utc>,
    ) -> DomainResult<Option<PostId>>;

    /// sd05-3〜5: 公開範囲内の公開済み投稿を 1 件取得する。範囲外・削除済み・下書きは None。
    async fn find_visible_post(
        &self,
        post_id: PostId,
        viewer: &PostViewer,
    ) -> DomainResult<Option<StoredPostItem>>;

    /// sd05-6〜8: 公開範囲内のコメント一覧を取得する。
    async fn list_visible_comments(
        &self,
        parent_post_id: PostId,
        viewer: &PostViewer,
    ) -> DomainResult<Vec<StoredPostItem>>;

    /// sd05・sd39: 公開範囲内の公開済み投稿の最小メタ情報を取得する。
    async fn find_visible_post_meta(
        &self,
        post_id: PostId,
        viewer: &PostViewer,
    ) -> DomainResult<Option<VisiblePostMeta>>;

    /// sd05-13〜15: 親投稿の公開範囲・公開先を引き継いでコメントを登録する。
    async fn create_comment(
        &self,
        author_id: UserId,
        parent: &VisiblePostMeta,
        body: &str,
        now: DateTime<Utc>,
    ) -> DomainResult<PostId>;

    /// sd39-3〜13: いいねを切り替え、ADR-0011 に従い `like_count = like_count ± 1` で更新する。
    async fn toggle_like(
        &self,
        user_id: UserId,
        post_id: PostId,
        now: DateTime<Utc>,
    ) -> DomainResult<LikeToggleOutcome>;

    /// sd39-20〜30: 共有を切り替え、ADR-0011 に従い `share_count = share_count ± 1` で更新する。
    async fn toggle_share(
        &self,
        user_id: UserId,
        post_id: PostId,
        now: DateTime<Utc>,
    ) -> DomainResult<ShareToggleOutcome>;

    /// sd39-36: 指定した投稿に該当するアンケート選択肢があるか確認する。
    async fn has_poll_option(&self, post_id: PostId, sort_order: i32) -> DomainResult<bool>;

    /// sd39-37〜45: 投票を登録(1 人 1 票)し、最新集計を返す。戻り値タプルの bool は今回新規登録できたか。
    async fn vote_poll(
        &self,
        user_id: UserId,
        post_id: PostId,
        sort_order: i32,
        now: DateTime<Utc>,
    ) -> DomainResult<(bool, PostPoll)>;

    /// sd41-5〜7: 削除対象投稿の投稿者・公開範囲を取得する(削除済みは None)。
    async fn find_post_for_delete(&self, post_id: PostId)
    -> DomainResult<Option<PostDeleteTarget>>;

    /// sd41-8〜25: コメント・いいね・共有・投稿を論理削除し、呼び出し元(利用者=種別 14 / 管理者=種別 10)の操作ログも書く。
    /// 図では投稿DM・いいねDM・共有DM・ユーザー操作ログDM/管理者操作ログDM に分かれるが、
    /// 1 つのトランザクションで行う(ADR-0086 の形 1)。ログが書けなければ削除も残さない。
    async fn soft_delete_post(
        &self,
        post_id: PostId,
        caller: Principal,
        deleted_at: DateTime<Utc>,
    ) -> DomainResult<bool>;
}

/// フォローDM のタイムライン用読み取り(sd03-14)。
#[async_trait]
pub trait FollowQueryRepo: Send + Sync {
    async fn list_followee_ids(&self, follower_id: UserId) -> DomainResult<Vec<UserId>>;
}

/// ダイレクトメッセージDM の未読確認(sd03-6)。
#[async_trait]
pub trait DirectMessageUnreadRepo: Send + Sync {
    async fn has_unread(&self, user_id: UserId) -> DomainResult<bool>;
}

/// 相手別通知設定DM・通知DM の投稿関連通知(sd04-41〜46・sd05-16〜18・sd39-6〜8・sd39-23〜25)。
#[async_trait]
pub trait PostNotificationRepo: Send + Sync {
    /// sd04-41〜43: 自分の通知ベルをオンにしていて、かつ公開範囲内にいる利用中ユーザーID 一覧を取得する。
    async fn list_bell_subscribers_in_scope(
        &self,
        author_id: UserId,
        visibility: PostVisibility,
        target_department_ids: &[DepartmentId],
    ) -> DomainResult<Vec<UserId>>;

    /// 通知設定(全体オン・種別オフなし)と利用中状態を満たす宛先だけに通知行を INSERT する。
    async fn notify_users_if_enabled(
        &self,
        recipient_ids: &[UserId],
        actor_user_id: UserId,
        post_id: PostId,
        kind: i32,
        detail: &str,
        created_at: DateTime<Utc>,
    ) -> DomainResult<u64>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 公開範囲の判定は本人と教職員と親投稿者と対象学科を正しく許す() {
        let dept_a = DepartmentId(1);
        let dept_b = DepartmentId(2);
        let student_a = PostViewer {
            user_id: UserId(10),
            user_type: UserType::Student,
            department_id: Some(dept_a),
        };
        let student_b = PostViewer {
            user_id: UserId(11),
            user_type: UserType::Student,
            department_id: Some(dept_b),
        };
        let student_none =
            PostViewer { user_id: UserId(12), user_type: UserType::Student, department_id: None };
        let staff =
            PostViewer { user_id: UserId(20), user_type: UserType::Staff, department_id: None };

        // 学内全体: 全員見られる
        assert!(student_b.can_view(UserId(10), PostVisibility::WholeCampus, &[], None));
        assert!(student_none.can_view(UserId(10), PostVisibility::WholeCampus, &[], None));

        // 選んだ学科だけ(dept_a): dept_a 学生・投稿者本人・教職員は閲覧可、dept_b と未設定学生は不可
        assert!(student_a.can_view(
            UserId(99),
            PostVisibility::SelectedDepartments,
            &[dept_a],
            None
        ));
        assert!(!student_b.can_view(
            UserId(99),
            PostVisibility::SelectedDepartments,
            &[dept_a],
            None
        ));
        assert!(!student_none.can_view(
            UserId(99),
            PostVisibility::SelectedDepartments,
            &[dept_a],
            None
        ));
        assert!(staff.can_view(UserId(99), PostVisibility::SelectedDepartments, &[dept_a], None));

        // 投稿者本人は対象学科に含まれていなくても閲覧可
        assert!(student_b.can_view(
            UserId(11),
            PostVisibility::SelectedDepartments,
            &[dept_a],
            None
        ));

        // コメントの親投稿者は対象学科に入っていなくてもコメントを閲覧可(product-specs/アカウントと設定.md)
        assert!(student_b.can_view(
            UserId(10),
            PostVisibility::SelectedDepartments,
            &[dept_a],
            Some(UserId(11))
        ));
    }

    #[test]
    fn 本文とアンケートと公開範囲のバリデーションが仕様どおり動く() {
        assert!(validate_published_body("   ").is_err());
        assert_eq!(validate_published_body("  こんにちは  ").expect("valid"), "こんにちは");
        assert!(validate_published_body(&"あ".repeat(301)).is_err());
        assert_eq!(
            validate_published_body(&"あ".repeat(300)).expect("300 chars").chars().count(),
            300
        );

        assert!(validate_published_poll_options(&[]).expect("empty poll").is_empty());
        assert!(validate_published_poll_options(&["1つだけ".into()]).is_err());
        assert!(validate_published_poll_options(&["a".into(), "b".into()]).is_ok());
        assert!(
            validate_published_poll_options(&[
                "1".into(),
                "2".into(),
                "3".into(),
                "4".into(),
                "5".into()
            ])
            .is_err()
        );
        assert!(validate_published_poll_options(&["a".into(), "あ".repeat(31)]).is_err());

        assert!(
            validate_visibility(PostVisibility::WholeCampus, &[DepartmentId(1)], true).is_err()
        );
        assert!(validate_visibility(PostVisibility::SelectedDepartments, &[], true).is_err());
        assert_eq!(
            validate_visibility(
                PostVisibility::SelectedDepartments,
                &[DepartmentId(2), DepartmentId(2), DepartmentId(1)],
                true
            )
            .expect("deduped"),
            vec![DepartmentId(2), DepartmentId(1)]
        );
    }
}
