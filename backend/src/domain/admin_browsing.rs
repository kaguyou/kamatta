//! 管理者向けの検索(sd27)・タイムライン(sd28)の型と DM trait。
//! 管理者は公開範囲の制限(選んだ学科だけ)を含め削除済み・下書き以外の全投稿を閲覧できる。
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::Serialize;

use crate::domain::error::{DomainError, DomainResult};
use crate::domain::google_account::UserStatus;
use crate::domain::post::{
    PostAuthor, PostId, PostMediaItem, PostPoll, PostVisibility, StoredPostMedia,
};
use crate::domain::user::{UserId, UserType};

/// 検索キーワードの最大文字数(`search_histories.keyword VARCHAR(255)` に合わせる)。
pub const MAX_ADMIN_SEARCH_KEYWORD_CHARS: usize = 255;

/// 管理画面で表示するユーザーの状態(利用停止は Googleアカウントに付く: ADR-0050)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AdminUserState {
    Active,
    Suspended,
    Deleted,
}

impl AdminUserState {
    /// `google_accounts.user_status` と `users.is_deleted` から表示用の状態を決める。
    /// 停止は削除より優先する(ADR-0050)。
    pub fn from_flags(user_status: UserStatus, is_deleted: bool) -> Self {
        match (user_status, is_deleted) {
            (UserStatus::Suspended, _) => Self::Suspended,
            (UserStatus::Active, true) => Self::Deleted,
            (UserStatus::Active, false) => Self::Active,
        }
    }
}

/// sd27: 検索キーワードを検証する(前後の半角・全角スペースを含む空白を除去し、空と 255 文字超を弾く: product-specs/検索.md)。
pub fn validate_search_keyword(raw: &str) -> DomainResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(DomainError::Invalid("検索キーワードを入力してください".into()));
    }
    if trimmed.chars().count() > MAX_ADMIN_SEARCH_KEYWORD_CHARS {
        return Err(DomainError::Invalid(format!(
            "検索キーワードは {MAX_ADMIN_SEARCH_KEYWORD_CHARS} 文字以内で入力してください"
        )));
    }
    Ok(trimmed.to_string())
}

/// sd27: 管理者検索で見つかったユーザー 1 件。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AdminSearchUserItem {
    pub user_id: UserId,
    pub display_name: Option<String>,
    pub email: String,
    pub user_type: UserType,
    pub student_number: Option<String>,
    pub generation: i32,
    pub college: Option<String>,
    pub department_name: Option<String>,
    pub grade: Option<i32>,
    pub bio: Option<String>,
    pub state: AdminUserState,
    pub suspend_reason: Option<String>,
    pub suspended_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

/// DM から取得した管理者向け投稿 1 件(添付 URL の署名変換前)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredAdminPostItem {
    pub post_id: PostId,
    pub reply_to_id: Option<PostId>,
    pub author: PostAuthor,
    pub author_email: String,
    pub author_state: AdminUserState,
    pub body: String,
    pub place: Option<String>,
    pub visibility: PostVisibility,
    pub visibility_department_names: Vec<String>,
    pub posted_at: DateTime<Utc>,
    pub updated_at: Option<DateTime<Utc>>,
    pub is_pinned: bool,
    pub like_count: i32,
    pub share_count: i32,
    pub comment_count: i64,
    pub media: Vec<StoredPostMedia>,
    pub poll: Option<PostPoll>,
}

/// API 応答の管理者向け投稿 1 件(sd27・sd28)。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AdminPostItem {
    pub post_id: PostId,
    pub reply_to_id: Option<PostId>,
    pub author: PostAuthor,
    pub author_email: String,
    pub author_state: AdminUserState,
    pub body: String,
    pub place: Option<String>,
    pub visibility: PostVisibility,
    pub visibility_department_names: Vec<String>,
    pub posted_at: DateTime<Utc>,
    pub updated_at: Option<DateTime<Utc>>,
    /// product-specs/投稿とDM.md: 更新日時が入っていれば「編集済み」と表示する。
    pub is_edited: bool,
    pub is_pinned: bool,
    pub like_count: i32,
    pub share_count: i32,
    pub comment_count: i64,
    pub media: Vec<PostMediaItem>,
    pub poll: Option<PostPoll>,
}

impl StoredAdminPostItem {
    pub fn into_admin_post_item(self, media: Vec<PostMediaItem>) -> AdminPostItem {
        let is_edited = self.updated_at.is_some();
        AdminPostItem {
            post_id: self.post_id,
            reply_to_id: self.reply_to_id,
            author: self.author,
            author_email: self.author_email,
            author_state: self.author_state,
            body: self.body,
            place: self.place,
            visibility: self.visibility,
            visibility_department_names: self.visibility_department_names,
            posted_at: self.posted_at,
            updated_at: self.updated_at,
            is_edited,
            is_pinned: self.is_pinned,
            like_count: self.like_count,
            share_count: self.share_count,
            comment_count: self.comment_count,
            media,
            poll: self.poll,
        }
    }
}

/// sd28: 管理者タイムライン応答。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AdminTimelineOutcome {
    pub posts: Vec<AdminPostItem>,
    pub total_count: i64,
    pub limit: i64,
    pub offset: i64,
}

/// sd27・sd28: 管理者向け投稿詳細応答。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AdminPostDetailOutcome {
    pub post: AdminPostItem,
    pub comments: Vec<AdminPostItem>,
}

/// sd27(ユーザーDM・投稿DM の管理者検索)・sd28(投稿DM の全件取得)の読み取り trait。
#[async_trait]
pub trait AdminBrowsingRepo: Send + Sync {
    /// sd27-5〜7: 削除済みを除くユーザーをキーワードで検索する(停止中も含む)。
    async fn search_users(
        &self,
        keyword: &str,
        limit: i64,
        offset: i64,
    ) -> DomainResult<Vec<AdminSearchUserItem>>;

    /// sd27-8〜10: 削除済み・下書きを除く全公開範囲の投稿をキーワードで検索する。
    async fn search_posts(
        &self,
        keyword: &str,
        limit: i64,
        offset: i64,
    ) -> DomainResult<Vec<StoredAdminPostItem>>;

    /// sd28-3〜5: 削除済み・下書きを除くすべての投稿を新しい順に取得する(公開範囲制限なし)。
    async fn list_all_posts(
        &self,
        limit: i64,
        offset: i64,
    ) -> DomainResult<Vec<StoredAdminPostItem>>;

    /// sd28: 削除済み・下書きを除く全投稿の総件数を返す。
    async fn count_all_posts(&self) -> DomainResult<i64>;

    /// sd27-13・sd28: 削除済み・下書きを除く投稿を ID で 1 件取得する(公開範囲制限なし)。
    async fn find_post_by_id(&self, post_id: PostId) -> DomainResult<Option<StoredAdminPostItem>>;

    /// sd27-13・sd28: 投稿に付く削除済みでないコメント一覧を取得する。
    async fn list_comments_by_post_id(
        &self,
        post_id: PostId,
    ) -> DomainResult<Vec<StoredAdminPostItem>>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 検索キーワードの前後半角全角スペース除去と空と文字数上限を検証できる() {
        assert_eq!(validate_search_keyword("  　テスト　 ").expect("valid"), "テスト");
        assert!(validate_search_keyword("   ").is_err());
        assert!(validate_search_keyword("　　").is_err());
        assert!(validate_search_keyword(&"あ".repeat(256)).is_err());
        assert_eq!(
            validate_search_keyword(&"あ".repeat(255)).expect("255 chars").chars().count(),
            255
        );
    }

    #[test]
    fn ユーザー状態は停止が削除より優先される() {
        assert_eq!(AdminUserState::from_flags(UserStatus::Active, false), AdminUserState::Active);
        assert_eq!(AdminUserState::from_flags(UserStatus::Active, true), AdminUserState::Deleted);
        assert_eq!(
            AdminUserState::from_flags(UserStatus::Suspended, false),
            AdminUserState::Suspended
        );
        assert_eq!(
            AdminUserState::from_flags(UserStatus::Suspended, true),
            AdminUserState::Suspended
        );
    }
}
