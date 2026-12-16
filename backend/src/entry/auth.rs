//! 認証の extractor(ADR-0010)。
//! `Authorization: Bearer <トークン>` から本人(ID と「ユーザーか管理者か」の区別)を取り出す。
use axum::extract::{FromRequestParts, OptionalFromRequestParts};
use axum::http::HeaderMap;
use axum::http::request::Parts;

use crate::app::auth::{self, AuthDeps, ResolvedToken};
use crate::domain::auto_login_token::{Principal, TokenHash};
use crate::domain::error::DomainError;
use crate::entry::error::ApiError;

/// `Authorization: Bearer <トークン>` のトークン部分を取り出す。無い・空なら `None`。
pub fn extract_bearer(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(axum::http::header::AUTHORIZATION)?
        .to_str()
        .ok()?
        .strip_prefix("Bearer ")
        .map(str::trim)
        .filter(|t| !t.is_empty())
}

/// Bearer から取り出した認証済みの本人(ADR-0010: ID とユーザー/管理者の区別)。
///
/// - 通常の認証必須エンドポイント: 引数に `auth: Authenticated` を置く(未認証・期限切れは 401)。
/// - sd01 の `GET /auth/session`: 引数に `auth: Option<Authenticated>` を置き、
///   トークン無し・未登録・期限切れを `None` として受け取る。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Authenticated {
    pub principal: Principal,
    pub(crate) token_hash: TokenHash,
}

impl Authenticated {
    pub fn principal(&self) -> Principal {
        self.principal
    }

    pub(crate) fn into_resolved(self) -> ResolvedToken {
        ResolvedToken { principal: self.principal, token_hash: self.token_hash }
    }
}

impl FromRequestParts<AuthDeps> for Authenticated {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AuthDeps,
    ) -> Result<Self, Self::Rejection> {
        let raw_token = extract_bearer(&parts.headers).ok_or(DomainError::Unauthorized)?;
        let resolved =
            auth::resolve_token(state, raw_token).await?.ok_or(DomainError::Unauthorized)?;
        Ok(Self { principal: resolved.principal, token_hash: resolved.token_hash })
    }
}

impl OptionalFromRequestParts<AuthDeps> for Authenticated {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AuthDeps,
    ) -> Result<Option<Self>, Self::Rejection> {
        let Some(raw_token) = extract_bearer(&parts.headers) else {
            return Ok(None);
        };
        let resolved = auth::resolve_token(state, raw_token).await?;
        Ok(resolved.map(|r| Self { principal: r.principal, token_hash: r.token_hash }))
    }
}

#[cfg(test)]
mod tests {
    use axum::http::header::AUTHORIZATION;

    use super::*;

    #[test]
    fn bearer_ヘッダからトークンを取り出せる() {
        let mut h = HeaderMap::new();
        assert_eq!(extract_bearer(&h), None);

        h.insert(AUTHORIZATION, "Basic abc".parse().expect("header"));
        assert_eq!(extract_bearer(&h), None);

        h.insert(AUTHORIZATION, "Bearer   ".parse().expect("header"));
        assert_eq!(extract_bearer(&h), None);

        h.insert(AUTHORIZATION, "Bearer tok123".parse().expect("header"));
        assert_eq!(extract_bearer(&h), Some("tok123"));
    }
}
