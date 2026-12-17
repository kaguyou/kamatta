//! sd01 ログイン画面ctl のユースケース(ログイン状態を確認する・ログインする)と、
//! 自動ログイントークンから本人を取り出す共通処理(ADR-0010)。
use std::sync::Arc;

use crate::domain::admin::{AdminRepo, AdminStatus};
use crate::domain::auth::{IdTokenVerifier, LoginOutcome, SessionCheckOutcome};
use crate::domain::auto_login_token::{
    AutoLoginToken, AutoLoginTokenRepo, Principal, TokenGenerator, TokenHash, TokenHasher,
};
use crate::domain::clock::Clock;
use crate::domain::error::DomainResult;
use crate::domain::google_account::GoogleAccountRepo;
use crate::domain::user::{UserAccountState, UserRepo};
use crate::domain::user_operation_log::{UserOperation, UserOperationLogRepo};

/// sd01(認証)が使う外部依存。`entry` が具体を組み立てて渡す。
#[derive(Clone)]
pub struct AuthDeps {
    pub verifier: Arc<dyn IdTokenVerifier>,
    pub google_accounts: Arc<dyn GoogleAccountRepo>,
    pub users: Arc<dyn UserRepo>,
    pub admins: Arc<dyn AdminRepo>,
    pub auto_login_tokens: Arc<dyn AutoLoginTokenRepo>,
    pub user_operation_logs: Arc<dyn UserOperationLogRepo>,
    pub clock: Arc<dyn Clock>,
    pub token_generator: Arc<dyn TokenGenerator>,
    pub token_hasher: Arc<dyn TokenHasher>,
    /// 許可する Google Workspace のドメイン(既定 `g.neec.ac.jp`)
    pub allowed_hd: String,
}

/// Bearer の自動ログイントークンから解決した本人とハッシュ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedToken {
    pub principal: Principal,
    pub token_hash: TokenHash,
}

/// Bearer の生トークンを SHA-256 ハッシュで照会し、期限内の本人(ID とユーザー/管理者の区別)を返す。
/// 期限切れの行はここで DELETE する(ADR-0042)。
pub async fn resolve_token(
    deps: &AuthDeps,
    raw_token: &str,
) -> DomainResult<Option<ResolvedToken>> {
    let token_hash = deps.token_hasher.hash(raw_token);
    // sd01-3〜5: 自動ログイントークンを取得する()
    let Some(record) = deps.auto_login_tokens.find_by_hash(&token_hash).await? else {
        return Ok(None);
    };
    if record.is_expired(deps.clock.now()) {
        // 期限切れの行は DELETE して「トークンなし」にする(ADR-0042)
        deps.auto_login_tokens.delete_by_hash(&token_hash).await?;
        return Ok(None);
    }
    Ok(Some(ResolvedToken { principal: record.owner, token_hash }))
}

/// 認証が要る API の本人確認(ADR-0010)。トークンの期限に加えて、持ち主が今も使えるかを見る。
/// - ユーザー: 利用中なら通す。利用停止中・削除済みならトークンを消して通さない
///   (停止・削除のあと、`/auth/session` を叩くまで他の API を使えてしまわないように)
/// - 管理者: 利用中(`admins.admin_status = 1`)なら通す。停止中・存在しない場合はトークンを消して通さない(sd24)。
///   ユーザー側の利用停止(`google_accounts.user_status = 2`)は管理者認証を妨げない(ADR-0050)
pub async fn authenticate(deps: &AuthDeps, raw_token: &str) -> DomainResult<Option<Principal>> {
    let Some(ResolvedToken { principal, token_hash }) = resolve_token(deps, raw_token).await?
    else {
        return Ok(None);
    };
    match principal {
        Principal::User(user_id) => match deps.users.find_state(user_id).await? {
            Some(UserAccountState::Active) => Ok(Some(principal)),
            Some(UserAccountState::Suspended | UserAccountState::Deleted) | None => {
                deps.auto_login_tokens.delete_by_hash(&token_hash).await?;
                Ok(None)
            }
        },
        Principal::Admin(admin_id) => match deps.admins.find_status(admin_id).await? {
            Some(AdminStatus::Active) => Ok(Some(principal)),
            Some(AdminStatus::Suspended) | None => {
                deps.auto_login_tokens.delete_by_hash(&token_hash).await?;
                Ok(None)
            }
        },
    }
}

/// sd01-6〜13: 解決済みのトークンからユーザーの利用状態を確かめる(`check_session` から呼ぶ)。
pub async fn check_session_with_resolved(
    deps: &AuthDeps,
    resolved: Option<ResolvedToken>,
) -> DomainResult<SessionCheckOutcome> {
    let Some(ResolvedToken { principal: Principal::User(user_id), token_hash }) = resolved else {
        return Ok(SessionCheckOutcome::NoToken);
    };
    // sd01-6〜8: ユーザーの利用状態を取得する(ユーザーID)
    let state = deps.users.find_state(user_id).await?;
    match state {
        Some(UserAccountState::Active) => {
            // sd01-9〜11: 自動ログインを記録する()
            deps.user_operation_logs
                .record(user_id, UserOperation::AutoLogin, None, deps.clock.now())
                .await?;
            Ok(SessionCheckOutcome::LoggedIn { user_id })
        }
        Some(UserAccountState::Suspended) => {
            // sd01-12〜13: 自動ログイントークンを削除する()
            deps.auto_login_tokens.delete_by_hash(&token_hash).await?;
            Ok(SessionCheckOutcome::Suspended)
        }
        Some(UserAccountState::Deleted) | None => {
            // sd01-12〜13: 自動ログイントークンを削除する()
            deps.auto_login_tokens.delete_by_hash(&token_hash).await?;
            Ok(SessionCheckOutcome::NoToken)
        }
    }
}

/// sd01-2〜13: ログイン状態を確認する()。
pub async fn check_session(
    deps: &AuthDeps,
    raw_token: Option<&str>,
) -> DomainResult<SessionCheckOutcome> {
    let Some(raw_token) = raw_token else {
        return Ok(SessionCheckOutcome::NoToken);
    };
    let resolved = resolve_token(deps, raw_token).await?;
    check_session_with_resolved(deps, resolved).await
}

/// sd01-20〜33: ログインする(IDトークン)。
/// ID トークンそのものが不正(署名・期限・aud・iss)なら `DomainError::Unauthorized` を返す。
pub async fn login(deps: &AuthDeps, id_token: &str) -> DomainResult<LoginOutcome> {
    // sd01-21: IDトークンを検証する(署名・有効期限・発行先)
    let claims = deps.verifier.verify(id_token).await?;
    if !claims.is_school_account(&deps.allowed_hd) {
        return Ok(LoginOutcome::NotSchoolAccount);
    }

    // sd01-22〜24: Googleアカウントを取得する(Google識別子)。ここで GoogleアカウントID が分かる(ADR-0087)
    let Some(google_account) = deps.google_accounts.find_by_sub(&claims.sub).await? else {
        return Ok(LoginOutcome::NotRegistered);
    };

    // sd01-25〜27: 最新の世代のアカウントを取得する(GoogleアカウントID)
    let Some(latest_user) =
        deps.users.find_latest_by_google_account(google_account.google_account_id).await?
    else {
        return Ok(LoginOutcome::NotRegistered);
    };

    match latest_user.state {
        UserAccountState::Active => {
            // sd01-28〜30: 自動ログイントークンを登録する(ユーザーID)
            let now = deps.clock.now();
            let raw_token = deps.token_generator.generate()?;
            let token_hash = deps.token_hasher.hash(raw_token.as_str());
            let record =
                AutoLoginToken::issue(token_hash, Principal::User(latest_user.user_id), now);
            deps.auto_login_tokens.insert(&record).await?;

            // sd01-31〜33: ログインを記録する()
            deps.user_operation_logs
                .record(latest_user.user_id, UserOperation::Login, None, now)
                .await?;

            Ok(LoginOutcome::Success {
                user_id: latest_user.user_id,
                token: raw_token.into_inner(),
                expires_at: record.expires_at,
            })
        }
        UserAccountState::Suspended => Ok(LoginOutcome::Suspended),
        UserAccountState::Deleted => Ok(LoginOutcome::NotRegistered),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use async_trait::async_trait;
    use chrono::{DateTime, TimeDelta, TimeZone, Utc};

    use super::*;
    use crate::domain::admin::Admin;
    use crate::domain::auth::IdentityClaims;
    use crate::domain::auto_login_token::{AdminId, RawToken};
    use crate::domain::error::DomainError;
    use crate::domain::google_account::{GoogleAccount, GoogleAccountId, UserStatus};
    use crate::domain::user::{NewUser, SuspendedUserAccount, UserAccount, UserId, UserRecord};
    use crate::domain::user_operation_log::UserOperationLogEntry;

    struct FixedClock(Mutex<DateTime<Utc>>);

    impl FixedClock {
        fn new(at: DateTime<Utc>) -> Self {
            Self(Mutex::new(at))
        }

        fn advance(&self, delta: TimeDelta) {
            let mut guard = self.0.lock().expect("clock lock");
            *guard += delta;
        }
    }

    impl Clock for FixedClock {
        fn now(&self) -> DateTime<Utc> {
            *self.0.lock().expect("clock lock")
        }
    }

    struct FixedTokenGenerator(String);

    impl TokenGenerator for FixedTokenGenerator {
        fn generate(&self) -> DomainResult<RawToken> {
            RawToken::new(self.0.clone())
        }
    }

    /// テスト用の決定的ハッシュ: 入力文字列を 64 桁の 16 進文字列へ写す。
    struct FakeTokenHasher;

    impl TokenHasher for FakeTokenHasher {
        fn hash(&self, raw_token: &str) -> TokenHash {
            let mut acc: u128 = 0xcbf29ce484222325;
            for b in raw_token.bytes() {
                acc = acc.wrapping_mul(0x100000001b3) ^ u128::from(b);
            }
            let hex = format!("{acc:032x}{acc:032x}");
            TokenHash::new(hex).expect("valid 64-char hex")
        }
    }

    struct FakeVerifier(Mutex<DomainResult<IdentityClaims>>);

    impl FakeVerifier {
        fn new(result: DomainResult<IdentityClaims>) -> Self {
            Self(Mutex::new(result))
        }

        fn set(&self, result: DomainResult<IdentityClaims>) {
            *self.0.lock().expect("verifier lock") = result;
        }
    }

    #[async_trait]
    impl IdTokenVerifier for FakeVerifier {
        async fn verify(&self, _id_token: &str) -> DomainResult<IdentityClaims> {
            match &*self.0.lock().expect("verifier lock") {
                Ok(c) => Ok(c.clone()),
                Err(DomainError::Unauthorized) => Err(DomainError::Unauthorized),
                Err(e) => Err(DomainError::Internal(e.to_string())),
            }
        }
    }

    #[derive(Default)]
    struct FakeGoogleAccountRepo(Mutex<HashMap<String, GoogleAccount>>);

    impl FakeGoogleAccountRepo {
        fn insert(&self, account: GoogleAccount) {
            self.0
                .lock()
                .expect("google accounts lock")
                .insert(account.google_sub.clone(), account);
        }
    }

    #[async_trait]
    impl GoogleAccountRepo for FakeGoogleAccountRepo {
        async fn find_by_id(&self, id: GoogleAccountId) -> DomainResult<Option<GoogleAccount>> {
            Ok(self
                .0
                .lock()
                .expect("google accounts lock")
                .values()
                .find(|g| g.google_account_id == id)
                .cloned())
        }
        async fn find_by_sub(&self, google_sub: &str) -> DomainResult<Option<GoogleAccount>> {
            Ok(self.0.lock().expect("google accounts lock").get(google_sub).cloned())
        }
        async fn insert(
            &self,
            google_sub: &str,
            google_email: &str,
        ) -> DomainResult<GoogleAccountId> {
            self.insert_if_absent(google_sub, google_email).await
        }
        async fn insert_if_absent(
            &self,
            google_sub: &str,
            google_email: &str,
        ) -> DomainResult<GoogleAccountId> {
            let mut guard = self.0.lock().expect("google accounts lock");
            let accounts = &mut guard;
            // ユーザーID・管理者ID と取り違えたらテストが落ちるように、101 から付ける
            let next = GoogleAccountId(101 + accounts.len() as i64);
            let account = accounts.entry(google_sub.to_string()).or_insert_with(|| GoogleAccount {
                google_account_id: next,
                google_sub: google_sub.to_string(),
                google_email: google_email.to_string(),
                user_status: UserStatus::Active,
            });
            Ok(account.google_account_id)
        }
    }

    #[derive(Default)]
    struct FakeUserRepo {
        by_id: Mutex<HashMap<UserId, UserAccountState>>,
        latest_by_google: Mutex<HashMap<GoogleAccountId, UserAccount>>,
    }

    impl FakeUserRepo {
        fn put(&self, google_account_id: GoogleAccountId, account: UserAccount) {
            self.by_id.lock().expect("users by_id").insert(account.user_id, account.state);
            self.latest_by_google
                .lock()
                .expect("users by_google")
                .insert(google_account_id, account);
        }

        fn set_state(&self, user_id: UserId, state: UserAccountState) {
            self.by_id.lock().expect("users by_id").insert(user_id, state);
            for acc in self.latest_by_google.lock().expect("users by_google").values_mut() {
                if acc.user_id == user_id {
                    acc.state = state;
                }
            }
        }
    }

    #[async_trait]
    impl UserRepo for FakeUserRepo {
        async fn find_state(&self, user_id: UserId) -> DomainResult<Option<UserAccountState>> {
            Ok(self.by_id.lock().expect("users by_id").get(&user_id).copied())
        }

        async fn find_latest_by_google_account(
            &self,
            google_account_id: GoogleAccountId,
        ) -> DomainResult<Option<UserAccount>> {
            Ok(self
                .latest_by_google
                .lock()
                .expect("users by_google")
                .get(&google_account_id)
                .cloned())
        }

        async fn find_by_id(&self, _user_id: UserId) -> DomainResult<Option<UserRecord>> {
            Ok(None)
        }

        async fn insert(&self, _new_user: &NewUser) -> DomainResult<UserId> {
            Ok(UserId(1))
        }

        async fn update_notify_on(&self, _user_id: UserId, _notify_on: bool) -> DomainResult<()> {
            Ok(())
        }

        async fn list_suspended(&self) -> DomainResult<Vec<SuspendedUserAccount>> {
            Ok(vec![])
        }

        async fn unsuspend_by_user_id(&self, _user_id: UserId) -> DomainResult<bool> {
            Ok(false)
        }
    }

    #[derive(Default)]
    struct FakeAdminRepo(Mutex<HashMap<AdminId, AdminStatus>>);

    impl FakeAdminRepo {
        fn set_status(&self, admin_id: AdminId, status: AdminStatus) {
            self.0.lock().expect("admins lock").insert(admin_id, status);
        }
    }

    #[async_trait]
    impl AdminRepo for FakeAdminRepo {
        async fn find_by_id(&self, _admin_id: AdminId) -> DomainResult<Option<Admin>> {
            Ok(None)
        }
        async fn find_status(&self, admin_id: AdminId) -> DomainResult<Option<AdminStatus>> {
            Ok(self.0.lock().expect("admins lock").get(&admin_id).copied())
        }
        async fn find_by_google_account(
            &self,
            _sub: GoogleAccountId,
        ) -> DomainResult<Option<Admin>> {
            Ok(None)
        }
        async fn find_unlinked_by_email(&self, _email: &str) -> DomainResult<Option<Admin>> {
            Ok(None)
        }
        async fn exists_by_email(&self, _email: &str) -> DomainResult<bool> {
            Ok(false)
        }
        async fn list_all(&self) -> DomainResult<Vec<Admin>> {
            Ok(vec![])
        }
        async fn link_google_account(
            &self,
            _id: AdminId,
            _sub: GoogleAccountId,
        ) -> DomainResult<()> {
            Ok(())
        }
        async fn update_last_login_at(&self, _id: AdminId, _at: DateTime<Utc>) -> DomainResult<()> {
            Ok(())
        }
        async fn update_image_url(
            &self,
            _id: AdminId,
            _url: Option<&str>,
        ) -> DomainResult<Option<Admin>> {
            Ok(None)
        }
    }

    #[derive(Default)]
    struct FakeAutoLoginTokenRepo(Mutex<HashMap<TokenHash, AutoLoginToken>>);

    impl FakeAutoLoginTokenRepo {
        fn len(&self) -> usize {
            self.0.lock().expect("tokens lock").len()
        }

        fn contains(&self, hash: &TokenHash) -> bool {
            self.0.lock().expect("tokens lock").contains_key(hash)
        }
    }

    #[async_trait]
    impl AutoLoginTokenRepo for FakeAutoLoginTokenRepo {
        async fn find_by_hash(
            &self,
            token_hash: &TokenHash,
        ) -> DomainResult<Option<AutoLoginToken>> {
            Ok(self.0.lock().expect("tokens lock").get(token_hash).cloned())
        }

        async fn insert(&self, token: &AutoLoginToken) -> DomainResult<()> {
            self.0.lock().expect("tokens lock").insert(token.token_hash.clone(), token.clone());
            Ok(())
        }

        async fn delete_by_hash(&self, token_hash: &TokenHash) -> DomainResult<()> {
            self.0.lock().expect("tokens lock").remove(token_hash);
            Ok(())
        }

        async fn delete_all_by_user(&self, user_id: UserId) -> DomainResult<()> {
            self.0.lock().expect("tokens lock").retain(|_, t| t.owner != Principal::User(user_id));
            Ok(())
        }
    }

    #[derive(Default)]
    struct FakeUserOperationLogRepo(Mutex<Vec<(UserId, UserOperation, DateTime<Utc>)>>);

    impl FakeUserOperationLogRepo {
        fn entries(&self) -> Vec<(UserId, UserOperation, DateTime<Utc>)> {
            self.0.lock().expect("logs lock").clone()
        }
    }

    #[async_trait]
    impl UserOperationLogRepo for FakeUserOperationLogRepo {
        async fn record(
            &self,
            user_id: UserId,
            operation: UserOperation,
            _detail: Option<&str>,
            logged_at: DateTime<Utc>,
        ) -> DomainResult<()> {
            self.0.lock().expect("logs lock").push((user_id, operation, logged_at));
            Ok(())
        }

        async fn list_recent(
            &self,
            _limit: i64,
            _offset: i64,
        ) -> DomainResult<Vec<UserOperationLogEntry>> {
            Ok(vec![])
        }
    }

    struct Harness {
        verifier: Arc<FakeVerifier>,
        google_accounts: Arc<FakeGoogleAccountRepo>,
        users: Arc<FakeUserRepo>,
        admins: Arc<FakeAdminRepo>,
        tokens: Arc<FakeAutoLoginTokenRepo>,
        logs: Arc<FakeUserOperationLogRepo>,
        clock: Arc<FixedClock>,
        hasher: Arc<FakeTokenHasher>,
        fixed_raw_token: String,
    }

    impl Harness {
        fn new() -> Self {
            let now = Utc.with_ymd_and_hms(2026, 12, 17, 12, 0, 0).single().expect("valid time");
            let fixed_raw_token = "1".repeat(64);
            Self {
                verifier: Arc::new(FakeVerifier::new(Ok(school_claims("sub-1")))),
                google_accounts: Arc::new(FakeGoogleAccountRepo::default()),
                users: Arc::new(FakeUserRepo::default()),
                admins: Arc::new(FakeAdminRepo::default()),
                tokens: Arc::new(FakeAutoLoginTokenRepo::default()),
                logs: Arc::new(FakeUserOperationLogRepo::default()),
                clock: Arc::new(FixedClock::new(now)),
                hasher: Arc::new(FakeTokenHasher),
                fixed_raw_token,
            }
        }

        fn deps(&self) -> AuthDeps {
            AuthDeps {
                verifier: self.verifier.clone(),
                google_accounts: self.google_accounts.clone(),
                users: self.users.clone(),
                admins: self.admins.clone(),
                auto_login_tokens: self.tokens.clone(),
                user_operation_logs: self.logs.clone(),
                clock: self.clock.clone(),
                token_generator: Arc::new(FixedTokenGenerator(self.fixed_raw_token.clone())),
                token_hasher: self.hasher.clone(),
                allowed_hd: "g.neec.ac.jp".into(),
            }
        }

        fn seed_active_user(&self, sub: &str, user_id: i64) {
            self.google_accounts.insert(GoogleAccount {
                google_account_id: GoogleAccountId(101),
                google_sub: sub.into(),
                google_email: format!("{sub}@g.neec.ac.jp"),
                user_status: UserStatus::Active,
            });
            self.users.put(
                GoogleAccountId(101),
                UserAccount {
                    user_id: UserId(user_id),
                    generation: 1,
                    state: UserAccountState::Active,
                    deleted_at: None,
                },
            );
        }
    }

    fn school_claims(sub: &str) -> IdentityClaims {
        IdentityClaims {
            sub: sub.into(),
            email: format!("{sub}@g.neec.ac.jp"),
            email_verified: true,
            hd: Some("g.neec.ac.jp".into()),
            name: None,
        }
    }

    #[tokio::test]
    async fn login_idトークン不正は_unauthorized_を返す() {
        let h = Harness::new();
        h.verifier.set(Err(DomainError::Unauthorized));
        let err = login(&h.deps(), "bad-token").await.expect_err("unauthorized");
        assert!(matches!(err, DomainError::Unauthorized));
        assert_eq!(h.tokens.len(), 0);
        assert!(h.logs.entries().is_empty());
    }

    #[tokio::test]
    async fn login_学校のアカウント以外は_not_school_account_を返す() {
        let h = Harness::new();
        h.verifier.set(Ok(IdentityClaims {
            sub: "sub-1".into(),
            email: "user@gmail.com".into(),
            email_verified: true,
            hd: Some("gmail.com".into()),
            name: None,
        }));
        assert_eq!(login(&h.deps(), "t").await.expect("ok"), LoginOutcome::NotSchoolAccount);
        assert_eq!(h.tokens.len(), 0);
        assert!(h.logs.entries().is_empty());
    }

    #[tokio::test]
    async fn login_メール未確認は_not_school_account_を返す() {
        let h = Harness::new();
        h.verifier.set(Ok(IdentityClaims {
            sub: "sub-1".into(),
            email: "a024c0001@g.neec.ac.jp".into(),
            email_verified: false,
            hd: Some("g.neec.ac.jp".into()),
            name: None,
        }));
        assert_eq!(login(&h.deps(), "t").await.expect("ok"), LoginOutcome::NotSchoolAccount);
        assert_eq!(h.tokens.len(), 0);
    }

    #[tokio::test]
    async fn login_googleアカウントが無いときは未登録を返す() {
        let h = Harness::new();
        assert_eq!(login(&h.deps(), "t").await.expect("ok"), LoginOutcome::NotRegistered);
        assert_eq!(h.tokens.len(), 0);
    }

    #[tokio::test]
    async fn login_最新世代が削除済みなら未登録を返す() {
        let h = Harness::new();
        h.google_accounts.insert(GoogleAccount {
            google_account_id: GoogleAccountId(101),
            google_sub: "sub-1".into(),
            google_email: "sub-1@g.neec.ac.jp".into(),
            user_status: UserStatus::Active,
        });
        h.users.put(
            GoogleAccountId(101),
            UserAccount {
                user_id: UserId(10),
                generation: 2,
                state: UserAccountState::Deleted,
                deleted_at: None,
            },
        );
        assert_eq!(login(&h.deps(), "t").await.expect("ok"), LoginOutcome::NotRegistered);
        assert_eq!(h.tokens.len(), 0);
        assert!(h.logs.entries().is_empty());
    }

    #[tokio::test]
    async fn login_利用停止中なら_suspended_を返す() {
        let h = Harness::new();
        h.seed_active_user("sub-1", 10);
        h.users.set_state(UserId(10), UserAccountState::Suspended);
        assert_eq!(login(&h.deps(), "t").await.expect("ok"), LoginOutcome::Suspended);
        assert_eq!(h.tokens.len(), 0);
        assert!(h.logs.entries().is_empty());
    }

    #[tokio::test]
    async fn login_利用中なら30日期限のトークンを発行しログインを記録する() {
        let h = Harness::new();
        h.seed_active_user("sub-1", 42);
        let now = h.clock.now();

        let out = login(&h.deps(), "valid-jwt").await.expect("ok");
        assert_eq!(
            out,
            LoginOutcome::Success {
                user_id: UserId(42),
                token: h.fixed_raw_token.clone(),
                expires_at: now + TimeDelta::days(30),
            }
        );
        let expected_hash = h.hasher.hash(&h.fixed_raw_token);
        assert!(h.tokens.contains(&expected_hash));
        assert_eq!(h.logs.entries(), vec![(UserId(42), UserOperation::Login, now)]);
    }

    #[tokio::test]
    async fn session_トークン無しまたは未登録トークンは_no_token_を返す() {
        let h = Harness::new();
        assert_eq!(check_session(&h.deps(), None).await.expect("ok"), SessionCheckOutcome::NoToken);
        assert_eq!(
            check_session(&h.deps(), Some("unknown")).await.expect("ok"),
            SessionCheckOutcome::NoToken
        );
        assert!(h.logs.entries().is_empty());
    }

    #[tokio::test]
    async fn session_利用中の有効トークンはログイン中を返し自動ログインを記録する() {
        let h = Harness::new();
        h.seed_active_user("sub-1", 7);
        let deps = h.deps();
        let LoginOutcome::Success { token, .. } = login(&deps, "jwt").await.expect("login") else {
            panic!("ログインできるはず");
        };

        h.clock.advance(TimeDelta::days(29));
        let checked_at = h.clock.now();
        let out = check_session(&deps, Some(&token)).await.expect("session");
        assert_eq!(out, SessionCheckOutcome::LoggedIn { user_id: UserId(7) });
        assert_eq!(h.tokens.len(), 1);
        assert_eq!(h.logs.entries().len(), 2);
        assert_eq!(h.logs.entries()[1], (UserId(7), UserOperation::AutoLogin, checked_at));
    }

    #[tokio::test]
    async fn session_利用停止中ならトークンを削除して_suspended_を返す() {
        let h = Harness::new();
        h.seed_active_user("sub-1", 7);
        let deps = h.deps();
        let LoginOutcome::Success { token, .. } = login(&deps, "jwt").await.expect("login") else {
            panic!("ログインできるはず");
        };
        h.users.set_state(UserId(7), UserAccountState::Suspended);

        let out = check_session(&deps, Some(&token)).await.expect("session");
        assert_eq!(out, SessionCheckOutcome::Suspended);
        assert_eq!(h.tokens.len(), 0);
        // 自動ログインログは残さない(login 分の 1 件だけ)
        assert_eq!(h.logs.entries().len(), 1);
    }

    #[tokio::test]
    async fn session_削除済みならトークンを削除して_no_token_を返す() {
        let h = Harness::new();
        h.seed_active_user("sub-1", 7);
        let deps = h.deps();
        let LoginOutcome::Success { token, .. } = login(&deps, "jwt").await.expect("login") else {
            panic!("ログインできるはず");
        };
        h.users.set_state(UserId(7), UserAccountState::Deleted);

        let out = check_session(&deps, Some(&token)).await.expect("session");
        assert_eq!(out, SessionCheckOutcome::NoToken);
        assert_eq!(h.tokens.len(), 0);
        assert_eq!(h.logs.entries().len(), 1);
    }

    #[tokio::test]
    async fn session_期限切れならトークンを削除して_no_token_を返す() {
        let h = Harness::new();
        h.seed_active_user("sub-1", 7);
        let deps = h.deps();
        let LoginOutcome::Success { token, .. } = login(&deps, "jwt").await.expect("login") else {
            panic!("ログインできるはず");
        };

        // 30 日経過(期限ちょうど = 期限切れ)
        h.clock.advance(TimeDelta::days(30));
        let out = check_session(&deps, Some(&token)).await.expect("session");
        assert_eq!(out, SessionCheckOutcome::NoToken);
        assert_eq!(h.tokens.len(), 0);
        assert_eq!(h.logs.entries().len(), 1);
    }

    #[tokio::test]
    async fn authenticate_利用中のユーザーだけを通し停止中と削除済みはトークンを消す() {
        for (state, expected) in [
            (UserAccountState::Active, true),
            (UserAccountState::Suspended, false),
            (UserAccountState::Deleted, false),
        ] {
            let h = Harness::new();
            h.seed_active_user("sub-1", 7);
            let deps = h.deps();
            let LoginOutcome::Success { token, .. } = login(&deps, "jwt").await.expect("login")
            else {
                panic!("ログインできるはず");
            };
            h.users.set_state(UserId(7), state);

            let got = authenticate(&deps, &token).await.expect("authenticate");
            assert_eq!(got, expected.then_some(Principal::User(UserId(7))), "{state:?}");
            assert_eq!(h.tokens.len(), usize::from(expected), "{state:?}");
        }
    }

    #[tokio::test]
    async fn authenticate_利用中の管理者だけを通し停止中と不在はトークンを消す() {
        for (status, expected) in [
            (Some(AdminStatus::Active), true),
            (Some(AdminStatus::Suspended), false),
            (None, false),
        ] {
            let h = Harness::new();
            if let Some(st) = status {
                h.admins.set_status(AdminId(9), st);
            }
            let deps = h.deps();
            let raw = "e".repeat(64);
            let record = AutoLoginToken::issue(
                deps.token_hasher.hash(&raw),
                Principal::Admin(AdminId(9)),
                deps.clock.now(),
            );
            deps.auto_login_tokens.insert(&record).await.expect("insert");

            assert_eq!(
                authenticate(&deps, &raw).await.expect("authenticate"),
                expected.then_some(Principal::Admin(AdminId(9))),
                "{status:?}"
            );
            assert_eq!(h.tokens.len(), usize::from(expected), "{status:?}");
        }
    }

    #[tokio::test]
    async fn session_管理者のトークンは利用者側では_no_token_とし削除しない() {
        let h = Harness::new();
        let raw = "2".repeat(64);
        let hash = h.hasher.hash(&raw);
        let token =
            AutoLoginToken::issue(hash.clone(), Principal::Admin(AdminId(1)), h.clock.now());
        h.tokens.insert(&token).await.expect("insert");

        let out = check_session(&h.deps(), Some(&raw)).await.expect("session");
        assert_eq!(out, SessionCheckOutcome::NoToken);
        assert!(h.tokens.contains(&hash));
    }
}
