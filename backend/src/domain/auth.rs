//! 認証: Google の ID トークンの中身・検証器 trait と、sd01・sd02 の戻り値の型。
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::domain::error::DomainResult;
use crate::domain::user::{UserId, UserType};

/// プロフィール氏名の最大文字数(`profiles.display_name VARCHAR(100)`)。
const MAX_DISPLAY_NAME_CHARS: usize = 100;

/// ID トークンを検証して取り出した本人情報。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdentityClaims {
    /// Google の sub(`google_accounts.google_sub` に入れる: ADR-0087)
    pub sub: String,
    pub email: String,
    pub email_verified: bool,
    /// Google Workspace のドメイン(個人アカウントは None)
    pub hd: Option<String>,
    /// Google アカウントの表示名(ID トークンの `name` claim。開発用ログインなどでは None)
    pub name: Option<String>,
}

impl IdentityClaims {
    /// 学校のアカウントか(sd01-21・sd02-6、ADR-0007・0008: hd が許可ドメインかつメール確認済み)。
    pub fn is_school_account(&self, allowed_hd: &str) -> bool {
        self.email_verified && self.hd.as_deref() == Some(allowed_hd)
    }

    /// 初期プロフィールに使う氏名(sd02-21・85)。
    /// ID トークンに `name` があればそれを使い、空または無いときはメールアドレスのローカル部を使う。
    pub fn initial_display_name(&self) -> String {
        let raw = self
            .name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .or_else(|| self.email.split('@').next().map(str::trim).filter(|s| !s.is_empty()))
            .unwrap_or("ユーザー");
        raw.chars().take(MAX_DISPLAY_NAME_CHARS).collect()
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

/// sd02-5〜13: `POST /auth/register/check` の確認結果。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum RegisterCheckOutcome {
    Unregistered {
        user_type: UserType,
        student_number: Option<String>,
    },
    #[serde(rename = "deleted_within_30_days")]
    DeletedWithin30Days {
        deleted_at: DateTime<Utc>,
        restore_deadline: DateTime<Utc>,
    },
    #[serde(rename = "deleted_over_30_days")]
    DeletedOver30Days {
        user_type: UserType,
        student_number: Option<String>,
    },
    AlreadyRegistered,
    Suspended,
    NotSchoolAccount,
}

/// sd02-32〜33: 削除後 30 日以内のアカウントに対する登録方法の選択。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RegisterChoice {
    /// 以前のアカウントとデータを復活する(sd02-34〜81)
    Restore,
    /// 新しい世代のアカウントとして登録する(sd02-82〜87)
    NewAccount,
}

/// sd02-14〜30・33〜94: `POST /auth/register`・`POST /auth/register/choice` の結果。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum RegisterOutcome {
    Success {
        user_id: UserId,
        token: String,
        expires_at: DateTime<Utc>,
    },
    #[serde(rename = "deleted_within_30_days")]
    DeletedWithin30Days {
        deleted_at: DateTime<Utc>,
        restore_deadline: DateTime<Utc>,
    },
    AlreadyRegistered,
    Suspended,
    NotSchoolAccount,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn claims(hd: Option<&str>, verified: bool, name: Option<&str>) -> IdentityClaims {
        IdentityClaims {
            sub: "sub-1".into(),
            email: "a024c0001@g.neec.ac.jp".into(),
            email_verified: verified,
            hd: hd.map(String::from),
            name: name.map(String::from),
        }
    }

    #[test]
    fn 学校のドメインでメール確認済みなら学校のアカウント() {
        assert!(claims(Some("g.neec.ac.jp"), true, None).is_school_account("g.neec.ac.jp"));
    }

    #[test]
    fn ドメインが違うか未確認なら学校のアカウントではない() {
        assert!(!claims(Some("gmail.com"), true, None).is_school_account("g.neec.ac.jp"));
        assert!(!claims(None, true, None).is_school_account("g.neec.ac.jp"));
        assert!(!claims(Some("g.neec.ac.jp"), false, None).is_school_account("g.neec.ac.jp"));
    }

    #[test]
    fn 初期氏名は_name_を優先し無ければメールローカル部を使い100文字で切る() {
        assert_eq!(
            claims(Some("g.neec.ac.jp"), true, Some(" 田中 太郎 ")).initial_display_name(),
            "田中 太郎"
        );
        assert_eq!(
            claims(Some("g.neec.ac.jp"), true, Some("   ")).initial_display_name(),
            "a024c0001"
        );
        assert_eq!(claims(Some("g.neec.ac.jp"), true, None).initial_display_name(), "a024c0001");
        let long = "あ".repeat(120);
        assert_eq!(
            claims(Some("g.neec.ac.jp"), true, Some(&long)).initial_display_name().chars().count(),
            100
        );
    }
}
