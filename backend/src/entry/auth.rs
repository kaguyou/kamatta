//! 認証の extractor(ADR-0010)。
//! `Authorization: Bearer <トークン>` から本人(ID と「ユーザーか管理者か」の区別)を取り出す。
use axum::extract::{FromRef, FromRequestParts};
use axum::http::HeaderMap;
use axum::http::request::Parts;

use crate::app::auth::{self, AuthDeps};
use crate::domain::auto_login_token::{AdminId, Principal};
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
/// 認証が要るエンドポイントは、引数に `auth: Authenticated` を置く。
/// トークンが無い・期限切れ・持ち主が利用停止中か削除済み(そのトークンは消す)なら 401(`app::auth::authenticate`)。
/// 管理者は利用中(`admins.admin_status = 1`)なら通し、停止中ならトークンを消して 401 にする(sd24)。
/// sd01 の `GET /auth/session` はこれを使わない(停止中と「トークンなし」を分けて返すため)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Authenticated {
    pub principal: Principal,
}

impl Authenticated {
    pub fn principal(&self) -> Principal {
        self.principal
    }
}

impl<S> FromRequestParts<S> for Authenticated
where
    AuthDeps: FromRef<S>,
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let deps = AuthDeps::from_ref(state);
        let raw_token = extract_bearer(&parts.headers).ok_or(DomainError::Unauthorized)?;
        let principal =
            auth::authenticate(&deps, raw_token).await?.ok_or(DomainError::Unauthorized)?;
        Ok(Self { principal })
    }
}

/// 管理者専用エンドポイントの認証 extractor(ADR-0010・sd24)。
/// 未認証・期限切れ・停止中は 401、利用者のトークンなら 403 を返す。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AuthenticatedAdmin {
    pub admin_id: AdminId,
}

impl AuthenticatedAdmin {
    pub fn admin_id(&self) -> AdminId {
        self.admin_id
    }
}

impl<S> FromRequestParts<S> for AuthenticatedAdmin
where
    AuthDeps: FromRef<S>,
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let auth = Authenticated::from_request_parts(parts, state).await?;
        match auth.principal() {
            Principal::Admin(admin_id) => Ok(Self { admin_id }),
            Principal::User(_) => Err(ApiError(DomainError::Forbidden)),
        }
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
