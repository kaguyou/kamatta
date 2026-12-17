//! 時刻(SystemClock)・乱数(CsprngTokenGenerator)・SHA-256(Sha256TokenHasher)の本番実装。
use chrono::{DateTime, Utc};
use sha2::{Digest, Sha256};

use crate::domain::auto_login_token::{RawToken, TokenGenerator, TokenHash, TokenHasher};
use crate::domain::clock::Clock;
use crate::domain::error::{DomainError, DomainResult};

fn encode_lower_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[usize::from(b >> 4)] as char);
        out.push(HEX[usize::from(b & 0x0f)] as char);
    }
    out
}

/// 現在時刻(UTC)を返す本番用の Clock。
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> DateTime<Utc> {
        Utc::now()
    }
}

/// OS の CSPRNG で 32 バイトのトークン(16 進 64 文字)を作る(ADR-0042)。
pub struct CsprngTokenGenerator;

impl TokenGenerator for CsprngTokenGenerator {
    fn generate(&self) -> DomainResult<RawToken> {
        let mut buf = [0u8; 32];
        getrandom::fill(&mut buf).map_err(|e| DomainError::Internal(format!("乱数生成: {e}")))?;
        RawToken::new(encode_lower_hex(&buf))
    }
}

/// 生トークンの SHA-256 ハッシュ(小文字 16 進 64 文字)を計算する(ADR-0042)。
pub struct Sha256TokenHasher;

impl TokenHasher for Sha256TokenHasher {
    fn hash(&self, raw_token: &str) -> TokenHash {
        let digest = Sha256::digest(raw_token.as_bytes());
        // SHA-256 は必ず 32 バイト = 小文字 16 進 64 文字
        let hex = encode_lower_hex(&digest);
        TokenHash::new(hex).unwrap_or_else(|_| unreachable!("SHA-256 の 16 進は必ず 64 文字"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csprng_は64文字の小文字16進を毎回変えて作る() {
        let a = CsprngTokenGenerator.generate().expect("token a");
        let b = CsprngTokenGenerator.generate().expect("token b");
        assert_eq!(a.as_str().len(), 64);
        assert_eq!(b.as_str().len(), 64);
        assert_ne!(a, b);
    }

    #[test]
    fn sha256_ハッシュが既知のテストベクタと一致する() {
        // SHA-256("abc") = ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad
        let hash = Sha256TokenHasher.hash("abc");
        assert_eq!(
            hash.as_str(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
