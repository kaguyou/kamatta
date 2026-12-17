//! Google の ID トークン検証器。
//! Google の JWKS(1 時間キャッシュ)を使って RS256 署名・期限・aud・iss を検証する。
use std::sync::{Arc, RwLock};

use async_trait::async_trait;
use chrono::{DateTime, TimeDelta, Utc};
use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode, decode_header};
use serde::Deserialize;

use crate::domain::auth::{IdTokenVerifier, IdentityClaims};
use crate::domain::clock::Clock;
use crate::domain::error::{DomainError, DomainResult};

const JWKS_URL: &str = "https://www.googleapis.com/oauth2/v3/certs";
const JWKS_TTL: TimeDelta = TimeDelta::hours(1);
/// 知らない kid が来ても、前の取得からこれより短ければ取り直さない。
/// 未認証の `/auth/login` を叩くだけで Google へのリクエストを増やせないようにする。
const JWKS_MIN_REFETCH: TimeDelta = TimeDelta::minutes(5);
/// Google への問い合わせが固まったときに、ログインの応答を待たせ続けない。
const JWKS_HTTP_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);

#[derive(Debug, Deserialize, Clone)]
struct Jwk {
    kid: String,
    n: String,
    e: String,
}

#[derive(Debug, Deserialize)]
struct Jwks {
    keys: Vec<Jwk>,
}

#[derive(Debug, Deserialize)]
struct GoogleClaims {
    sub: String,
    email: String,
    #[serde(default)]
    email_verified: bool,
    hd: Option<String>,
    exp: i64,
    #[serde(default)]
    nbf: Option<i64>,
    #[serde(default)]
    name: Option<String>,
}

pub struct GoogleIdTokenVerifier {
    client_ids: Vec<String>,
    http: reqwest::Client,
    clock: Arc<dyn Clock>,
    cache: RwLock<Option<(DateTime<Utc>, Vec<Jwk>)>>,
}

impl GoogleIdTokenVerifier {
    /// `client_ids` は OAuth クライアント ID(Android と Web で別なら両方)。
    pub fn new(client_ids: Vec<String>, clock: Arc<dyn Clock>) -> Result<Self, reqwest::Error> {
        let http = reqwest::Client::builder().timeout(JWKS_HTTP_TIMEOUT).build()?;
        Ok(Self { client_ids, http, clock, cache: RwLock::new(None) })
    }

    /// キャッシュの中身と取得した時刻。
    fn cached(&self) -> DomainResult<Option<(DateTime<Utc>, Vec<Jwk>)>> {
        let guard = self
            .cache
            .read()
            .map_err(|_| DomainError::Internal("JWKS キャッシュのロック".into()))?;
        Ok(guard.clone())
    }

    async fn fetch_and_cache_keys(&self, now: DateTime<Utc>) -> DomainResult<Vec<Jwk>> {
        let jwks: Jwks = self
            .http
            .get(JWKS_URL)
            .send()
            .await
            .and_then(|r| r.error_for_status())
            .map_err(|e| DomainError::Internal(format!("JWKS 取得: {e}")))?
            .json()
            .await
            .map_err(|e| DomainError::Internal(format!("JWKS 解析: {e}")))?;
        *self
            .cache
            .write()
            .map_err(|_| DomainError::Internal("JWKS キャッシュのロック".into()))? =
            Some((now, jwks.keys.clone()));
        Ok(jwks.keys)
    }

    async fn find_key(&self, kid: &str, now: DateTime<Utc>) -> DomainResult<Option<Jwk>> {
        let cached = self.cached()?;
        if let Some((_, keys)) = &cached
            && let Some(found) = keys.iter().find(|k| k.kid == kid)
            && !needs_refetch(cached.as_ref().map(|(at, _)| *at), now, true)
        {
            return Ok(Some(found.clone()));
        }
        // キャッシュ未取得・期限切れ・鍵のローテーション(未知の kid)時は取り直す。
        // ただし未知の kid で取り直すのは、前の取得から JWKS_MIN_REFETCH 経ってから
        if !needs_refetch(cached.as_ref().map(|(at, _)| *at), now, false) {
            return Ok(None);
        }
        let keys = self.fetch_and_cache_keys(now).await?;
        Ok(keys.into_iter().find(|k| k.kid == kid))
    }
}

#[async_trait]
impl IdTokenVerifier for GoogleIdTokenVerifier {
    async fn verify(&self, id_token: &str) -> DomainResult<IdentityClaims> {
        if self.client_ids.is_empty() {
            return Err(DomainError::Unauthorized);
        }
        let header = decode_header(id_token).map_err(|_| DomainError::Unauthorized)?;
        let kid = header.kid.ok_or(DomainError::Unauthorized)?;
        let now = self.clock.now();
        let jwk = self.find_key(&kid, now).await?.ok_or(DomainError::Unauthorized)?;
        decode_with_jwk(id_token, &jwk, &self.client_ids, now)
    }
}

/// JWKS を Google から取り直すか。`kid_found` はキャッシュの中に目当ての kid があったか。
/// - キャッシュが無い・1 時間を過ぎた: 取り直す
/// - kid がある: 取り直さない
/// - kid が無い(鍵のローテーション): 前の取得から 5 分経っていれば取り直す
fn needs_refetch(fetched_at: Option<DateTime<Utc>>, now: DateTime<Utc>, kid_found: bool) -> bool {
    let Some(at) = fetched_at else {
        return true;
    };
    let age = now - at;
    if age >= JWKS_TTL {
        return true;
    }
    !kid_found && age >= JWKS_MIN_REFETCH
}

/// 署名(RS256)・期限・aud・iss を検証して中身を取り出す。
/// 鍵の取得とは分け、テストで Google に繋がないで確かめられるようにしている。
fn decode_with_jwk(
    id_token: &str,
    jwk: &Jwk,
    client_ids: &[String],
    now: DateTime<Utc>,
) -> DomainResult<IdentityClaims> {
    if client_ids.is_empty() {
        return Err(DomainError::Unauthorized);
    }
    let key =
        DecodingKey::from_rsa_components(&jwk.n, &jwk.e).map_err(|_| DomainError::Unauthorized)?;
    let mut validation = Validation::new(Algorithm::RS256);
    validation.set_audience(client_ids);
    validation.set_issuer(&["https://accounts.google.com", "accounts.google.com"]);
    // 期限は注入された Clock の時刻で判定する(ARCHITECTURE.md §5)
    validation.validate_exp = false;
    let data = decode::<GoogleClaims>(id_token, &key, &validation)
        .map_err(|_| DomainError::Unauthorized)?;
    let now_ts = now.timestamp();
    if data.claims.exp <= now_ts {
        return Err(DomainError::Unauthorized);
    }
    if let Some(nbf) = data.claims.nbf
        && now_ts < nbf
    {
        return Err(DomainError::Unauthorized);
    }
    Ok(IdentityClaims {
        sub: data.claims.sub,
        email: data.claims.email,
        email_verified: data.claims.email_verified,
        hd: data.claims.hd,
        name: data.claims.name,
    })
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone;

    use super::*;

    #[test]
    fn jwks_はキャッシュが無いか_1_時間を過ぎたら取り直す() {
        let now = Utc::now();
        assert!(needs_refetch(None, now, false));
        assert!(needs_refetch(Some(now - TimeDelta::hours(1)), now, true));
        assert!(!needs_refetch(Some(now - TimeDelta::minutes(59)), now, true));
    }

    #[test]
    fn 知らない_kid_で取り直すのは前の取得から_5_分経ってから() {
        let now = Utc::now();
        assert!(!needs_refetch(Some(now - TimeDelta::minutes(4)), now, false));
        assert!(needs_refetch(Some(now - TimeDelta::minutes(5)), now, false));
    }

    // 手元で作った使い捨ての RSA-2048 鍵で署名したテスト用 ID トークン(秘密鍵は破棄済み)。
    // jsonwebtoken 12 で暗号バックエンドの feature を選び忘れると、ここで panic する。
    const TEST_N: &str = "j0VtnO6dgQkPcpE2WzVHvPsUI-0ZWmM9yskIbFrWgJeV7zdIzcB2J9CUmki3YaHTkA2UtrnobiAhvjQLhb5nm5oru9dSpG-ZThD2AnyUVJcxvLdhjbvHwGdvIfn7aJxWcal7MgPoz4WIUsBX4ZbhK1Mu9Q6Xz_EJXuLMlFiKxMFDKZD9O5LWAOjwipsMpOTNbhGySq5Qbt1HIFJqrJpE5VRr_pIK6idqucdnYRH7HSsRDH9Sd5ERjIV_cFJGwTXvGy-RMAs6-IAFmQkQKftGqK3xgZ7HORBB4A1mw4jJrVMRXe3UvTsdj2Qy4oeXuwSgAmVtDhKbW8qjkWF2q8t4Iw";
    const TEST_TOKEN_VALID: &str = "eyJhbGciOiJSUzI1NiIsImtpZCI6InRlc3Qta2lkIiwidHlwIjoiSldUIn0.eyJpc3MiOiJodHRwczovL2FjY291bnRzLmdvb2dsZS5jb20iLCJhdWQiOiJ0ZXN0LWNsaWVudCIsInN1YiI6IjEyMzQ1Njc4OTAiLCJlbWFpbCI6ImEwMjRjMDAwMUBnLm5lZWMuYWMuanAiLCJlbWFpbF92ZXJpZmllZCI6dHJ1ZSwiaGQiOiJnLm5lZWMuYWMuanAiLCJpYXQiOjE3MDAwMDAwMDAsImV4cCI6NDEwMjQ0NDgwMH0.OBwWM0y6nC_DnTRkF1UbgT-b0A-f0R4XXZBTD3sOVF757vFmCKU843RWnfe9gCRaj6YL170FYvFUEi5upxCSXHY2PjmvhTVRf84UKJFDgTVJH2nllQlhr9nviNhQB8AnRExn34BfNxyD1exEEu_C1WB8IYMn8JWU-H5SOoHIarAQJB0TtHaej351gySNUQzv__FNyYYvR3hb2yPB83d8kBjrqVfJ4fHCDNIw278som1sgiuqfOXIocBx_Gk1AJt0HTgjHDRDU37Vw0h1cKp0wFWzFw_uw-K3bzunzc45tR9-Pn4s9WL9aHgbtfmD0uLfC5KLa3lVkoccJOCo3A3_kw";
    const TEST_TOKEN_EXPIRED: &str = "eyJhbGciOiJSUzI1NiIsImtpZCI6InRlc3Qta2lkIiwidHlwIjoiSldUIn0.eyJpc3MiOiJodHRwczovL2FjY291bnRzLmdvb2dsZS5jb20iLCJhdWQiOiJ0ZXN0LWNsaWVudCIsInN1YiI6IjEyMzQ1Njc4OTAiLCJlbWFpbCI6ImEwMjRjMDAwMUBnLm5lZWMuYWMuanAiLCJlbWFpbF92ZXJpZmllZCI6dHJ1ZSwiaGQiOiJnLm5lZWMuYWMuanAiLCJpYXQiOjE3MDAwMDAwMDAsImV4cCI6MTcwMDAwMDAwMH0.UmUHVnNTOcOsa1CnS8Wk9niFcLmDp_uDSw83AQZVQiWp3kPP-MjjRk6Lc-HLoQhvZFv5mGw-qqRojrlsEkiB5EvjMyCmxeXJs4rCksuDPm7Oab5IrVOiixhBQWrv-orZs_xwg2p0SDarRV_hD1oQlvizvfaINsZbzB7UpP7CiORD9pLv1iujWq1VQy9yJucJSk3cXSnpeYDDim3tObXYL8fToTrdZaQa7Zvaoi_A8SSRZGTiqVs95Xz4K2ElGKBGBLjuUjPrzlhtyJfE4eR_z6Uz3t8gx7SAHfPTPva9h9taHjsX_yZ7-R4q64a9hnBj2AuVf1xR8Dwcn4SmcaMRgQ";
    const TEST_TOKEN_WRONG_HD: &str = "eyJhbGciOiJSUzI1NiIsImtpZCI6InRlc3Qta2lkIiwidHlwIjoiSldUIn0.eyJpc3MiOiJodHRwczovL2FjY291bnRzLmdvb2dsZS5jb20iLCJhdWQiOiJ0ZXN0LWNsaWVudCIsInN1YiI6IjEyMzQ1Njc4OTAiLCJlbWFpbCI6InVzZXJAZ21haWwuY29tIiwiZW1haWxfdmVyaWZpZWQiOnRydWUsImhkIjoiZ21haWwuY29tIiwiaWF0IjoxNzAwMDAwMDAwLCJleHAiOjQxMDI0NDQ4MDB9.Gzpf1RMYzMqI-ByA5sCUcSV16sOvTXL5KnnXHZdnBAaRCkcVxH_fgruDfkshVqTLYuUAY1WHMFE7aG6DqVSDxJhhTXM6JkBA23e8EtrQsNKzKjAopJZSxVpoPyEstb5InmMPR0qVsB1b35P0o1Yi5cLGN1u7PzY-ajkFmq8UOFOLb7wl_3JoCv7DukcGjtKEUZLk7xowNaf21I3UcwnWJINrE6MnrVXGGBQtTWwRiieNNsQwjnW6GsgkbWAQRU9Wgd6UMNRIP9g5SL7fzBvGj7q6njyMPBBUh-yC3_3e0UDRP0NK60ZGOVlreAp4MNhg3mMadTCgG1lC4HNf0Fq9aQ";
    const TEST_TOKEN_UNVERIFIED: &str = "eyJhbGciOiJSUzI1NiIsImtpZCI6InRlc3Qta2lkIiwidHlwIjoiSldUIn0.eyJpc3MiOiJodHRwczovL2FjY291bnRzLmdvb2dsZS5jb20iLCJhdWQiOiJ0ZXN0LWNsaWVudCIsInN1YiI6IjEyMzQ1Njc4OTAiLCJlbWFpbCI6ImEwMjRjMDAwMUBnLm5lZWMuYWMuanAiLCJlbWFpbF92ZXJpZmllZCI6ZmFsc2UsImhkIjoiZy5uZWVjLmFjLmpwIiwiaWF0IjoxNzAwMDAwMDAwLCJleHAiOjQxMDI0NDQ4MDB9.fnGHs1KXtB5k3NAVmw3YbL88VukRxQrEGyquIHvVDSP4OEvxHMAdrzeGA1QmF2zQft0kqf_lE_DpaoRoRHZJoOrUEFt16jyJ3pfsO4tjpuiDAxB7bQ7y6_20o5zFXky0UFto7IrndyPRgjv2p03JwvPywqRKUXrW9gaT4yMflDiTR2LXY9xp8IkdURqT01yhc22tnVYE_SYM-5IEFMAy3amCbMgfBhpjzKmeqLHD9uwdFLKzRmT6bKbU2cEQUrXQMd3vSm6MZveMjEe9VXt2WxX0VqGRoN7WOAc_sSPl5P_X8bv9i_HmIkMe9HFDSLf9nEnC-XIJDLbxj9hXOhgjZg";
    const TEST_TOKEN_WRONG_ISS: &str = "eyJhbGciOiJSUzI1NiIsImtpZCI6InRlc3Qta2lkIiwidHlwIjoiSldUIn0.eyJpc3MiOiJodHRwczovL2V2aWwuZXhhbXBsZS5jb20iLCJhdWQiOiJ0ZXN0LWNsaWVudCIsInN1YiI6IjEyMzQ1Njc4OTAiLCJlbWFpbCI6ImEwMjRjMDAwMUBnLm5lZWMuYWMuanAiLCJlbWFpbF92ZXJpZmllZCI6dHJ1ZSwiaGQiOiJnLm5lZWMuYWMuanAiLCJpYXQiOjE3MDAwMDAwMDAsImV4cCI6NDEwMjQ0NDgwMH0.hmvlNJiAYIyVYm3lS-6dlBkCV7OVCaxUJ3XjAO0F-cLR-uCYk7UDGrG6T-3eItqoKzny5PV-YH9cGcFHTtGb0l4DcR2Kps2UWG9pj6NkUlsSoPdCG0f8spr5jy3e4nOZMczsbtWErAn7A6U4UGyr8Z0tAzgqF8BMZnxDWm-azKr0A6KL3FDgGOPBY-1LcwjqIvXlzJ_DO4K_Z6kncrif8Ev2HbVQNjxMM4bwRF0-BkTV4ypD1k0YHkSGZxfyRF9dTkBdeg-0vEzWwP_GkbNG_wf1CFSoMWykhlk7CXPT5rbgAgcJ80qlcF1iOEHgwBD4h7eBacRyDqSbhcikP0ltCQ";

    fn test_jwk() -> Jwk {
        Jwk { kid: "test-kid".into(), n: TEST_N.into(), e: "AQAB".into() }
    }

    fn test_now() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 17, 12, 0, 0).single().expect("valid time")
    }

    #[test]
    fn 正しく署名されたトークンから中身を取り出し学校アカウントと判定できる() {
        let c = decode_with_jwk(TEST_TOKEN_VALID, &test_jwk(), &["test-client".into()], test_now())
            .expect("valid");
        assert_eq!(c.sub, "1234567890");
        assert_eq!(c.email, "a024c0001@g.neec.ac.jp");
        assert_eq!(c.hd.as_deref(), Some("g.neec.ac.jp"));
        assert!(c.email_verified);
        assert!(c.is_school_account("g.neec.ac.jp"));
    }

    #[test]
    fn aud_違いは拒否() {
        let err =
            decode_with_jwk(TEST_TOKEN_VALID, &test_jwk(), &["other-client".into()], test_now())
                .expect_err("wrong aud");
        assert!(matches!(err, DomainError::Unauthorized));
    }

    #[test]
    fn 書き換えたトークンは署名が合わず拒否() {
        let mut parts: Vec<String> = TEST_TOKEN_VALID.split('.').map(String::from).collect();
        parts[1].replace_range(10..14, "AAAA");
        let tampered = parts.join(".");
        let err = decode_with_jwk(&tampered, &test_jwk(), &["test-client".into()], test_now())
            .expect_err("tampered");
        assert!(matches!(err, DomainError::Unauthorized));
    }

    #[test]
    fn 期限切れトークンは拒否() {
        let err =
            decode_with_jwk(TEST_TOKEN_EXPIRED, &test_jwk(), &["test-client".into()], test_now())
                .expect_err("expired");
        assert!(matches!(err, DomainError::Unauthorized));
    }

    #[test]
    fn iss_違いは拒否() {
        let err =
            decode_with_jwk(TEST_TOKEN_WRONG_ISS, &test_jwk(), &["test-client".into()], test_now())
                .expect_err("wrong iss");
        assert!(matches!(err, DomainError::Unauthorized));
    }

    #[test]
    fn hd_違いは署名検証は通るが学校のアカウントではない() {
        let c =
            decode_with_jwk(TEST_TOKEN_WRONG_HD, &test_jwk(), &["test-client".into()], test_now())
                .expect("valid signature");
        assert_eq!(c.hd.as_deref(), Some("gmail.com"));
        assert!(!c.is_school_account("g.neec.ac.jp"));
    }

    #[test]
    fn メール未確認は署名検証は通るが学校のアカウントではない() {
        let c = decode_with_jwk(
            TEST_TOKEN_UNVERIFIED,
            &test_jwk(),
            &["test-client".into()],
            test_now(),
        )
        .expect("valid signature");
        assert!(!c.email_verified);
        assert!(!c.is_school_account("g.neec.ac.jp"));
    }
}
