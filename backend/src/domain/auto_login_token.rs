//! 自動ログイントークン(エンティティ)と 自動ログイントークンDM の trait。
//! 仕様: ADR-0010(ユーザーと管理者の区別)、ADR-0042(32 バイト乱数・SHA-256 64 文字・有効期限 30 日・延長なし)。
use async_trait::async_trait;
use chrono::{DateTime, TimeDelta, Utc};
use serde::Serialize;

use crate::domain::error::{DomainError, DomainResult};
use crate::domain::user::UserId;

/// 自動ログイントークンの有効日数(ADR-0042)。
pub const AUTO_LOGIN_TOKEN_DAYS: i64 = 30;

/// 管理者ID(`admins.admin_id`)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(transparent)]
pub struct AdminId(pub i64);

/// 認証済みの本人: ID と「ユーザーか管理者か」の区別(ADR-0010)。
/// DB の `ck_auto_login_tokens_owner`(user_id と admin_id のちょうど片方)を型で表す。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Principal {
    User(UserId),
    Admin(AdminId),
}

fn is_lower_hex_64(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// 端末に渡す生の自動ログイントークン(CSPRNG 32 バイトの 16 進 64 文字、ADR-0042)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawToken(String);

impl RawToken {
    pub fn new(value: String) -> DomainResult<Self> {
        if !is_lower_hex_64(&value) {
            return Err(DomainError::Invalid(
                "トークンは小文字 16 進 64 文字である必要がある".into(),
            ));
        }
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn into_inner(self) -> String {
        self.0
    }
}

/// DB に保存するトークンの SHA-256 ハッシュ(小文字 16 進 64 文字、`ck_auto_login_tokens_hash`)。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TokenHash(String);

impl TokenHash {
    pub fn new(value: String) -> DomainResult<Self> {
        if !is_lower_hex_64(&value) {
            return Err(DomainError::Invalid(
                "トークンのハッシュは小文字 16 進 64 文字である必要がある".into(),
            ));
        }
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// 自動ログイントークン(`auto_login_tokens` 表)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutoLoginToken {
    pub token_hash: TokenHash,
    pub owner: Principal,
    pub logged_in_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
}

impl AutoLoginToken {
    /// ログイン日時から 30 日後を有効期限として自動ログイントークンを作る(ADR-0042)。
    pub fn issue(token_hash: TokenHash, owner: Principal, logged_in_at: DateTime<Utc>) -> Self {
        let expires_at = logged_in_at + TimeDelta::days(AUTO_LOGIN_TOKEN_DAYS);
        Self { token_hash, owner, logged_in_at, expires_at }
    }

    /// 既存レコードの組み立て(`ck_auto_login_tokens_expiry` を満たすことを確かめる)。
    pub fn from_record(
        token_hash: TokenHash,
        owner: Principal,
        logged_in_at: DateTime<Utc>,
        expires_at: DateTime<Utc>,
    ) -> DomainResult<Self> {
        if expires_at <= logged_in_at {
            return Err(DomainError::Internal(
                "自動ログイントークンの有効期限がログイン日時以前".into(),
            ));
        }
        Ok(Self { token_hash, owner, logged_in_at, expires_at })
    }

    /// 現在時刻で期限切れかどうか。有効期限ちょうどは期限切れとして扱う。
    pub fn is_expired(&self, now: DateTime<Utc>) -> bool {
        self.expires_at <= now
    }
}

/// 乱数の注入(ARCHITECTURE.md §5)。本番は CSPRNG、テストは固定値。
pub trait TokenGenerator: Send + Sync {
    fn generate(&self) -> DomainResult<RawToken>;
}

/// 生トークン → DB 保存用ハッシュの計算(本番は SHA-256)。
pub trait TokenHasher: Send + Sync {
    fn hash(&self, raw_token: &str) -> TokenHash;
}

/// 自動ログイントークンDM。
#[async_trait]
pub trait AutoLoginTokenRepo: Send + Sync {
    /// sd01-3: 自動ログイントークンを取得する(トークンのハッシュ)。
    async fn find_by_hash(&self, token_hash: &TokenHash) -> DomainResult<Option<AutoLoginToken>>;

    /// sd01-28: 自動ログイントークンを登録する。
    async fn insert(&self, token: &AutoLoginToken) -> DomainResult<()>;

    /// sd01-12・sd23-39: 自動ログイントークンを削除する(トークンのハッシュ)。
    async fn delete_by_hash(&self, token_hash: &TokenHash) -> DomainResult<()>;

    /// sd23-109: 指定ユーザーの自動ログイントークンをすべて削除する。
    async fn delete_all_by_user(&self, user_id: UserId) -> DomainResult<()>;
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn トークンとハッシュは小文字16進64文字だけ通す() {
        let valid = "a".repeat(64);
        assert!(RawToken::new(valid.clone()).is_ok());
        assert!(TokenHash::new(valid).is_ok());

        assert!(RawToken::new("a".repeat(63)).is_err());
        assert!(RawToken::new("A".repeat(64)).is_err());
        assert!(TokenHash::new("g".repeat(64)).is_err());
    }

    #[test]
    fn 発行したトークンの有効期限は30日後の同時刻() {
        let now = Utc.with_ymd_and_hms(2026, 12, 17, 10, 0, 0).single().expect("valid time");
        let hash = TokenHash::new("0".repeat(64)).expect("hash");
        let token = AutoLoginToken::issue(hash, Principal::User(UserId(1)), now);
        assert_eq!(token.expires_at, now + TimeDelta::days(30));
        assert!(!token.is_expired(now));
        assert!(!token.is_expired(token.expires_at - TimeDelta::seconds(1)));
        assert!(token.is_expired(token.expires_at));
        assert!(token.is_expired(token.expires_at + TimeDelta::seconds(1)));
    }
}
