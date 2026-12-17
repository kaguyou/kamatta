//! 回復可能なエラー。HTTP 状態コードへの変換は entry だけが行う(ARCHITECTURE.md §5)。
use thiserror::Error;

#[derive(Debug, Error)]
pub enum DomainError {
    #[error("見つからない")]
    NotFound,
    #[error("認証されていない")]
    Unauthorized,
    #[error("権限がない")]
    Forbidden,
    #[error("入力が不正: {0}")]
    Invalid(String),
    #[error("衝突: {0}")]
    Conflict(String),
    #[error("内部エラー: {0}")]
    Internal(String),
}

pub type DomainResult<T> = Result<T, DomainError>;
