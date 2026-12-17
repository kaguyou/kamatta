//! 開発用の ID トークン検証器(ADR-0060)。`dev:<sub>:<email>` をそのまま信じる。
//! `KAMATTA_DEV_AUTH=1` のときだけ entry が配線し、Cloud Run(`K_SERVICE` がある)では起動を止める。
use async_trait::async_trait;

use crate::domain::auth::{IdTokenVerifier, IdentityClaims};
use crate::domain::error::{DomainError, DomainResult};

pub struct DevIdTokenVerifier;

#[async_trait]
impl IdTokenVerifier for DevIdTokenVerifier {
    async fn verify(&self, id_token: &str) -> DomainResult<IdentityClaims> {
        parse_dev_token(id_token).ok_or(DomainError::Unauthorized)
    }
}

/// `dev:<sub>:<email>`。hd はメールのドメイン、メールは確認済みとして扱う。
fn parse_dev_token(id_token: &str) -> Option<IdentityClaims> {
    let rest = id_token.strip_prefix("dev:")?;
    let (sub, email) = rest.split_once(':')?;
    let (local, domain) = email.split_once('@')?;
    if sub.is_empty() || local.is_empty() || domain.is_empty() {
        return None;
    }
    Some(IdentityClaims {
        sub: sub.to_string(),
        email: email.to_string(),
        email_verified: true,
        hd: Some(domain.to_string()),
        name: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dev_トークンから_sub_と_email_と_hd_を取り出す() {
        let c = parse_dev_token("dev:u1:a024c0001@g.neec.ac.jp").expect("ok");
        assert_eq!(c.sub, "u1");
        assert_eq!(c.email, "a024c0001@g.neec.ac.jp");
        assert_eq!(c.hd.as_deref(), Some("g.neec.ac.jp"));
        assert!(c.email_verified);
    }

    #[test]
    fn 形の違う_dev_トークンは拒否する() {
        for t in
            ["", "u1:a@b", "dev:", "dev::a@b", "dev:u1:noat", "dev:u1:@b", "dev:u1:a@", "eyJhbGc"]
        {
            assert!(parse_dev_token(t).is_none(), "{t}");
        }
    }
}
