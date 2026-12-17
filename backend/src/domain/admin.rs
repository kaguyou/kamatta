//! 管理者(エンティティ)と 管理者DM の trait。
//! 仕様: product-specs/管理者.md(権限区分なし: ADR-0049)、ADR-0050(管理者の状態は admins.admin_status に持つ)。
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::Serialize;

use crate::domain::auto_login_token::AdminId;
use crate::domain::error::{DomainError, DomainResult};
use crate::domain::google_account::GoogleAccountId;

/// 管理者の状態(`admins.admin_status`: 1 = 利用中、2 = 停止中)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AdminStatus {
    Active = 1,
    Suspended = 2,
}

impl AdminStatus {
    pub fn code(self) -> i32 {
        self as i32
    }
}

impl TryFrom<i32> for AdminStatus {
    type Error = DomainError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::Active),
            2 => Ok(Self::Suspended),
            other => Err(DomainError::Internal(format!("admins.admin_status が想定外: {other}"))),
        }
    }
}

/// 管理者(`admins` 表)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Admin {
    pub admin_id: AdminId,
    pub google_account_id: Option<GoogleAccountId>,
    pub admin_email: String,
    pub admin_name: String,
    pub image_url: Option<String>,
    pub admin_status: AdminStatus,
    pub created_at: DateTime<Utc>,
    pub last_login_at: Option<DateTime<Utc>>,
}

/// sd24-5〜29: `POST /admin/auth/login` の結果。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum AdminLoginOutcome {
    Success { admin_id: AdminId, token: String, expires_at: DateTime<Utc> },
    NotSchoolAccount,
    NotRegistered,
    Suspended,
}

/// sd34・sd35: 管理者プロフィール応答(権限区分は持たない: ADR-0049)。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AdminProfile {
    pub admin_id: AdminId,
    pub admin_name: String,
    pub admin_email: String,
    pub image_url: Option<String>,
    pub admin_status: AdminStatus,
    pub created_at: DateTime<Utc>,
    pub last_login_at: Option<DateTime<Utc>>,
}

impl From<Admin> for AdminProfile {
    fn from(admin: Admin) -> Self {
        Self {
            admin_id: admin.admin_id,
            admin_name: admin.admin_name,
            admin_email: admin.admin_email,
            image_url: admin.image_url,
            admin_status: admin.admin_status,
            created_at: admin.created_at,
            last_login_at: admin.last_login_at,
        }
    }
}

/// sd30: 管理者一覧の 1 行(自分・停止申請中の印付き、権限なし: ADR-0049)。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AdminListItem {
    pub admin_id: AdminId,
    pub admin_name: String,
    pub admin_email: String,
    pub image_url: Option<String>,
    pub admin_status: AdminStatus,
    pub created_at: DateTime<Utc>,
    pub last_login_at: Option<DateTime<Utc>>,
    pub is_self: bool,
    pub has_pending_suspend_request: bool,
}

impl AdminListItem {
    pub fn from_admin(
        admin: Admin,
        viewer_admin_id: AdminId,
        has_pending_suspend_request: bool,
    ) -> Self {
        let is_self = admin.admin_id == viewer_admin_id;
        Self {
            admin_id: admin.admin_id,
            admin_name: admin.admin_name,
            admin_email: admin.admin_email,
            image_url: admin.image_url,
            admin_status: admin.admin_status,
            created_at: admin.created_at,
            last_login_at: admin.last_login_at,
            is_self,
            has_pending_suspend_request,
        }
    }
}

/// 管理者の名前を検証する(`admins.admin_name` は VARCHAR(100))。
pub fn validate_admin_name(raw: &str) -> DomainResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(DomainError::Invalid("名前を入力する必要がある".into()));
    }
    if trimmed.chars().count() > 100 {
        return Err(DomainError::Invalid("名前は 100 文字以内で入力する必要がある".into()));
    }
    if trimmed.chars().any(char::is_control) {
        return Err(DomainError::Invalid("名前に制御文字は使えない".into()));
    }
    Ok(trimmed.to_string())
}

/// 管理者メールアドレスを検証する(`admins.admin_email` は VARCHAR(255)、許可ドメインのみ)。
pub fn validate_admin_school_email(raw: &str, allowed_hd: &str) -> DomainResult<String> {
    let normalized = raw.trim().to_ascii_lowercase();
    if normalized.is_empty() {
        return Err(DomainError::Invalid("メールアドレスを入力する必要がある".into()));
    }
    if normalized.chars().count() > 255 {
        return Err(DomainError::Invalid(
            "メールアドレスは 255 文字以内で入力する必要がある".into(),
        ));
    }
    if normalized.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(DomainError::Invalid("メールアドレスの形式が不正".into()));
    }
    let mut parts = normalized.split('@');
    let local = parts.next().unwrap_or("");
    let domain = parts.next().unwrap_or("");
    if local.is_empty() || domain.is_empty() || parts.next().is_some() {
        return Err(DomainError::Invalid("メールアドレスの形式が不正".into()));
    }
    if !domain.eq_ignore_ascii_case(allowed_hd) {
        return Err(DomainError::Invalid(format!(
            "メールアドレスは @{allowed_hd} の学内アカウントである必要がある"
        )));
    }
    Ok(normalized)
}

/// 管理者プロフィール画像 URL を検証する(`admins.image_url` は VARCHAR(500)、空・None は画像削除)。
pub fn validate_admin_image_url(raw: Option<&str>) -> DomainResult<Option<String>> {
    let Some(s) = raw else {
        return Ok(None);
    };
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if trimmed.chars().count() > 500 {
        return Err(DomainError::Invalid("画像 URL は 500 文字以内で入力する必要がある".into()));
    }
    if trimmed.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(DomainError::Invalid("画像 URL の形式が不正".into()));
    }
    if !(trimmed.starts_with("https://") || trimmed.starts_with("http://")) {
        return Err(DomainError::Invalid(
            "画像 URL は http:// または https:// で始まる必要がある".into(),
        ));
    }
    Ok(Some(trimmed.to_string()))
}

/// 管理者DM。
#[async_trait]
pub trait AdminRepo: Send + Sync {
    /// 管理者IDから管理者を取得する(sd30・sd34・sd35)。
    async fn find_by_id(&self, admin_id: AdminId) -> DomainResult<Option<Admin>>;

    /// 管理者IDから管理者状態を取得する(`app::auth::authenticate`)。
    async fn find_status(&self, admin_id: AdminId) -> DomainResult<Option<AdminStatus>>;

    /// sd24-7: 管理者を取得する(GoogleアカウントID)。
    async fn find_by_google_account(
        &self,
        google_account_id: GoogleAccountId,
    ) -> DomainResult<Option<Admin>>;

    /// sd24-10: 追加済みでまだ紐づいていない管理者を取得する(メールアドレス)。
    async fn find_unlinked_by_email(&self, email: &str) -> DomainResult<Option<Admin>>;

    /// sd31-6: 登録済みのメールアドレスか確認する(メールアドレス)。
    async fn exists_by_email(&self, email: &str) -> DomainResult<bool>;

    /// sd30-3: 管理者一覧を取得する。
    async fn list_all(&self) -> DomainResult<Vec<Admin>>;

    /// sd24-19: Googleアカウントを紐づける(管理者ID・GoogleアカウントID)。
    async fn link_google_account(
        &self,
        admin_id: AdminId,
        google_account_id: GoogleAccountId,
    ) -> DomainResult<()>;

    /// sd24: 最終ログイン日時を更新する。
    async fn update_last_login_at(
        &self,
        admin_id: AdminId,
        logged_in_at: DateTime<Utc>,
    ) -> DomainResult<()>;

    /// sd35-20: プロフィール画像を更新する(画像アドレス)。
    async fn update_image_url(
        &self,
        admin_id: AdminId,
        image_url: Option<&str>,
    ) -> DomainResult<Option<Admin>>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 管理者状態の番号を変換できる() {
        assert_eq!(AdminStatus::try_from(1).expect("active"), AdminStatus::Active);
        assert_eq!(AdminStatus::try_from(2).expect("suspended"), AdminStatus::Suspended);
        assert!(AdminStatus::try_from(0).is_err());
        assert!(AdminStatus::try_from(3).is_err());
    }

    #[test]
    fn 管理者名の検証で空や長すぎや制御文字を弾く() {
        assert_eq!(validate_admin_name("  管理者 太郎  ").expect("ok"), "管理者 太郎");
        assert!(validate_admin_name("   ").is_err());
        assert!(validate_admin_name(&"あ".repeat(101)).is_err());
        assert!(validate_admin_name("管理者\n太郎").is_err());
    }

    #[test]
    fn 管理者メールアドレスの検証で許可ドメイン以外を弾く() {
        assert_eq!(
            validate_admin_school_email("  Admin@G.NEEC.AC.JP ", "g.neec.ac.jp").expect("ok"),
            "admin@g.neec.ac.jp"
        );
        assert!(validate_admin_school_email("", "g.neec.ac.jp").is_err());
        assert!(validate_admin_school_email("admin@gmail.com", "g.neec.ac.jp").is_err());
        assert!(validate_admin_school_email("@g.neec.ac.jp", "g.neec.ac.jp").is_err());
        assert!(validate_admin_school_email("a@b@g.neec.ac.jp", "g.neec.ac.jp").is_err());
        assert!(validate_admin_school_email("a b@g.neec.ac.jp", "g.neec.ac.jp").is_err());
    }

    #[test]
    fn 画像urlの検証で空はnoneとなりhttp_httpsのみ通す() {
        assert_eq!(validate_admin_image_url(None).expect("none"), None);
        assert_eq!(validate_admin_image_url(Some("   ")).expect("empty"), None);
        assert_eq!(
            validate_admin_image_url(Some(" https://example.com/a.png ")).expect("https"),
            Some("https://example.com/a.png".into())
        );
        assert!(validate_admin_image_url(Some("javascript:alert(1)")).is_err());
        assert!(
            validate_admin_image_url(Some(&format!("https://example.com/{}", "a".repeat(500))))
                .is_err()
        );
    }
}
