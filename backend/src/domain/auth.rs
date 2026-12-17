//! 認証: Google の ID トークンの中身・検証器 trait と、sd01 の戻り値の型。
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::Serialize;

use crate::domain::error::DomainResult;
use crate::domain::user::UserId;

/// ID トークンを検証して取り出した本人情報。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdentityClaims {
    /// Google の sub(`google_accounts.google_account_id` として使う)
    pub sub: String,
    pub email: String,
    pub email_verified: bool,
    /// Google Workspace のドメイン(個人アカウントは None)
    pub hd: Option<String>,
}

impl IdentityClaims {
    /// 学校のアカウントか(sd01-21、ADR-0007・0008: hd が許可ドメインかつメール確認済み)。
    pub fn is_school_account(&self, allowed_hd: &str) -> bool {
        self.email_verified && self.hd.as_deref() == Some(allowed_hd)
    }
}

/// Google の ID トークン検証器。実装は infra に置く。
#[async_trait]
pub trait IdTokenVerifier: Send + Sync {
    /// 署名・期限・aud・iss を検証して claims を返す。不正なら `DomainError::Unauthorized`。
    async fn verify(&self, id_token: &str) -> DomainResult<IdentityClaims>;
}

/// sd01-20〜33: `POST /auth/login` の結果(成功・学校のアカウント以外・未登録・利用停止中)。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum LoginOutcome {
    Success { user_id: UserId, token: String, expires_at: DateTime<Utc> },
    NotSchoolAccount,
    NotRegistered,
    Suspended,
}

/// sd01-2〜13: `GET /auth/session` の結果(ログイン中・利用停止中・自動ログイントークンなし)。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum SessionCheckOutcome {
    LoggedIn { user_id: UserId },
    Suspended,
    NoToken,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn claims(hd: Option<&str>, verified: bool) -> IdentityClaims {
        IdentityClaims {
            sub: "sub-1".into(),
            email: "a024c0001@g.neec.ac.jp".into(),
            email_verified: verified,
            hd: hd.map(String::from),
        }
    }

    #[test]
    fn 学校のドメインでメール確認済みなら学校のアカウント() {
        assert!(claims(Some("g.neec.ac.jp"), true).is_school_account("g.neec.ac.jp"));
    }

    #[test]
    fn ドメインが違うか未確認なら学校のアカウントではない() {
        assert!(!claims(Some("gmail.com"), true).is_school_account("g.neec.ac.jp"));
        assert!(!claims(None, true).is_school_account("g.neec.ac.jp"));
        assert!(!claims(Some("g.neec.ac.jp"), false).is_school_account("g.neec.ac.jp"));
    }
}
