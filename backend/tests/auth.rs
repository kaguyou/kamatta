//! 入口から通す sd01 認証の統合テスト(POST /auth/login・GET /auth/session・Authenticated extractor)。
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use axum::Router;
use axum::body::Body;
use axum::extract::FromRef;
use axum::http::{Method, Request, StatusCode, header};
use axum::routing::get;
use chrono::{DateTime, TimeDelta, TimeZone, Utc};
use http_body_util::BodyExt;
use kamatta_backend::app::auth::AuthDeps;
use kamatta_backend::domain::admin::{Admin, AdminRepo, AdminStatus};
use kamatta_backend::domain::auth::{IdTokenVerifier, IdentityClaims};
use kamatta_backend::domain::auto_login_token::{
    AdminId, AutoLoginToken, AutoLoginTokenRepo, Principal, RawToken, TokenGenerator, TokenHash,
};
use kamatta_backend::domain::clock::Clock;
use kamatta_backend::domain::error::{DomainError, DomainResult};
use kamatta_backend::domain::google_account::{
    GoogleAccount, GoogleAccountId, GoogleAccountRepo, UserStatus,
};
use kamatta_backend::domain::user::{
    NewUser, SuspendedUserAccount, UserAccount, UserAccountState, UserId, UserRecord, UserRepo,
};
use kamatta_backend::domain::user_operation_log::{
    UserOperation, UserOperationLogEntry, UserOperationLogRepo,
};
use kamatta_backend::entry::auth::Authenticated;
use kamatta_backend::entry::router_with_deps;
use kamatta_backend::infra::crypto::Sha256TokenHasher;
use serde_json::{Value, json};
use tower::ServiceExt;

struct FixedClock(Mutex<DateTime<Utc>>);

impl FixedClock {
    fn new(at: DateTime<Utc>) -> Self {
        Self(Mutex::new(at))
    }

    fn advance(&self, delta: TimeDelta) {
        *self.0.lock().expect("clock") += delta;
    }
}

impl Clock for FixedClock {
    fn now(&self) -> DateTime<Utc> {
        *self.0.lock().expect("clock")
    }
}

struct FixedTokenGenerator(String);

impl TokenGenerator for FixedTokenGenerator {
    fn generate(&self) -> DomainResult<RawToken> {
        RawToken::new(self.0.clone())
    }
}

struct FakeVerifier(Mutex<DomainResult<IdentityClaims>>);

impl FakeVerifier {
    fn set(&self, result: DomainResult<IdentityClaims>) {
        *self.0.lock().expect("verifier") = result;
    }
}

#[async_trait]
impl IdTokenVerifier for FakeVerifier {
    async fn verify(&self, _id_token: &str) -> DomainResult<IdentityClaims> {
        match &*self.0.lock().expect("verifier") {
            Ok(c) => Ok(c.clone()),
            Err(DomainError::Unauthorized) => Err(DomainError::Unauthorized),
            Err(e) => Err(DomainError::Internal(e.to_string())),
        }
    }
}

#[derive(Default)]
struct InMemoryGoogleAccounts(Mutex<HashMap<String, GoogleAccount>>);

#[async_trait]
impl GoogleAccountRepo for InMemoryGoogleAccounts {
    async fn find_by_id(&self, id: GoogleAccountId) -> DomainResult<Option<GoogleAccount>> {
        Ok(self
            .0
            .lock()
            .expect("google_accounts")
            .values()
            .find(|g| g.google_account_id == id)
            .cloned())
    }
    async fn find_by_sub(&self, google_sub: &str) -> DomainResult<Option<GoogleAccount>> {
        Ok(self.0.lock().expect("google_accounts").get(google_sub).cloned())
    }
    async fn insert(&self, google_sub: &str, google_email: &str) -> DomainResult<GoogleAccountId> {
        self.insert_if_absent(google_sub, google_email).await
    }
    async fn insert_if_absent(
        &self,
        google_sub: &str,
        google_email: &str,
    ) -> DomainResult<GoogleAccountId> {
        let mut guard = self.0.lock().expect("google_accounts");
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
struct InMemoryUsers {
    states: Mutex<HashMap<UserId, UserAccountState>>,
    latest: Mutex<HashMap<GoogleAccountId, UserAccount>>,
}

#[async_trait]
impl UserRepo for InMemoryUsers {
    async fn find_state(&self, user_id: UserId) -> DomainResult<Option<UserAccountState>> {
        Ok(self.states.lock().expect("states").get(&user_id).copied())
    }

    async fn find_latest_by_google_account(
        &self,
        google_account_id: GoogleAccountId,
    ) -> DomainResult<Option<UserAccount>> {
        Ok(self.latest.lock().expect("latest").get(&google_account_id).cloned())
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
struct InMemoryAdmins(Mutex<HashMap<AdminId, AdminStatus>>);

#[async_trait]
impl AdminRepo for InMemoryAdmins {
    async fn find_by_id(&self, _admin_id: AdminId) -> DomainResult<Option<Admin>> {
        Ok(None)
    }
    async fn find_status(&self, admin_id: AdminId) -> DomainResult<Option<AdminStatus>> {
        Ok(self.0.lock().expect("admins").get(&admin_id).copied())
    }
    async fn find_by_google_account(&self, _sub: GoogleAccountId) -> DomainResult<Option<Admin>> {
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
    async fn link_google_account(&self, _id: AdminId, _sub: GoogleAccountId) -> DomainResult<()> {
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
struct InMemoryTokens(Mutex<HashMap<TokenHash, AutoLoginToken>>);

#[async_trait]
impl AutoLoginTokenRepo for InMemoryTokens {
    async fn find_by_hash(&self, token_hash: &TokenHash) -> DomainResult<Option<AutoLoginToken>> {
        Ok(self.0.lock().expect("tokens").get(token_hash).cloned())
    }

    async fn insert(&self, token: &AutoLoginToken) -> DomainResult<()> {
        self.0.lock().expect("tokens").insert(token.token_hash.clone(), token.clone());
        Ok(())
    }

    async fn delete_by_hash(&self, token_hash: &TokenHash) -> DomainResult<()> {
        self.0.lock().expect("tokens").remove(token_hash);
        Ok(())
    }

    async fn delete_all_by_user(&self, user_id: UserId) -> DomainResult<()> {
        self.0.lock().expect("tokens").retain(|_, t| t.owner != Principal::User(user_id));
        Ok(())
    }
}

#[derive(Default)]
struct InMemoryLogs(Mutex<Vec<(UserId, UserOperation)>>);

#[async_trait]
impl UserOperationLogRepo for InMemoryLogs {
    async fn record(
        &self,
        user_id: UserId,
        operation: UserOperation,
        _detail: Option<&str>,
        _logged_at: DateTime<Utc>,
    ) -> DomainResult<()> {
        self.0.lock().expect("logs").push((user_id, operation));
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

struct TestEnv {
    verifier: Arc<FakeVerifier>,
    google_accounts: Arc<InMemoryGoogleAccounts>,
    users: Arc<InMemoryUsers>,
    admins: Arc<InMemoryAdmins>,
    tokens: Arc<InMemoryTokens>,
    logs: Arc<InMemoryLogs>,
    clock: Arc<FixedClock>,
    raw_token: String,
}

impl TestEnv {
    fn new() -> Self {
        let now = Utc.with_ymd_and_hms(2026, 12, 17, 10, 0, 0).single().expect("valid time");
        let verifier = Arc::new(FakeVerifier(Mutex::new(Ok(IdentityClaims {
            sub: "sub-1".into(),
            email: "a024c0001@g.neec.ac.jp".into(),
            email_verified: true,
            hd: Some("g.neec.ac.jp".into()),
            name: None,
        }))));
        let google_accounts = Arc::new(InMemoryGoogleAccounts::default());
        google_accounts.0.lock().expect("lock").insert(
            "sub-1".into(),
            GoogleAccount {
                google_account_id: GoogleAccountId(101),
                google_sub: "sub-1".into(),
                google_email: "a024c0001@g.neec.ac.jp".into(),
                user_status: UserStatus::Active,
            },
        );
        let users = Arc::new(InMemoryUsers::default());
        users.states.lock().expect("lock").insert(UserId(1), UserAccountState::Active);
        users.latest.lock().expect("lock").insert(
            GoogleAccountId(101),
            UserAccount {
                user_id: UserId(1),
                generation: 1,
                state: UserAccountState::Active,
                deleted_at: None,
            },
        );
        let admins = Arc::new(InMemoryAdmins::default());
        Self {
            verifier,
            google_accounts,
            users,
            admins,
            tokens: Arc::new(InMemoryTokens::default()),
            logs: Arc::new(InMemoryLogs::default()),
            clock: Arc::new(FixedClock::new(now)),
            raw_token: "a".repeat(64),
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
            token_generator: Arc::new(FixedTokenGenerator(self.raw_token.clone())),
            token_hasher: Arc::new(Sha256TokenHasher),
            allowed_hd: "g.neec.ac.jp".into(),
        }
    }

    fn app(&self) -> Router {
        router_with_deps(self.deps())
    }
}

async fn send_json(
    app: Router,
    method: Method,
    uri: &str,
    bearer: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(tok) = bearer {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {tok}"));
    }
    let req = if let Some(b) = body {
        builder
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(b.to_string()))
            .expect("req")
    } else {
        builder.body(Body::empty()).expect("req")
    };
    let res = app.oneshot(req).await.expect("response");
    let status = res.status();
    let bytes = res.into_body().collect().await.expect("body").to_bytes();
    let v: Value = serde_json::from_slice(&bytes).expect("json");
    (status, v)
}

#[tokio::test]
async fn post_auth_login_は成功時にトークンと有効期限を返し不正トークンには401を返す() {
    let env = TestEnv::new();

    let (status, body) = send_json(
        env.app(),
        Method::POST,
        "/auth/login",
        None,
        Some(json!({ "id_token": "valid-jwt" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "success");
    assert_eq!(body["user_id"], 1);
    assert_eq!(body["token"], env.raw_token);
    assert_eq!(body["expires_at"], "2027-01-16T10:00:00Z");

    // ID トークンそのものが不正なら 401
    env.verifier.set(Err(DomainError::Unauthorized));
    let (status, body) = send_json(
        env.app(),
        Method::POST,
        "/auth/login",
        None,
        Some(json!({ "id_token": "invalid-jwt" })),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert!(body["error"].is_string());
}

#[tokio::test]
async fn get_auth_session_はログイン中と停止中とトークン無しを返す() {
    let env = TestEnv::new();

    // Bearer なし → no_token
    let (status, body) = send_json(env.app(), Method::GET, "/auth/session", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "no_token");

    // ログインしてトークンを得る
    let (_, login_body) = send_json(
        env.app(),
        Method::POST,
        "/auth/login",
        None,
        Some(json!({ "id_token": "valid-jwt" })),
    )
    .await;
    let token = login_body["token"].as_str().expect("token").to_string();

    // 有効な Bearer → logged_in + 自動ログイン記録
    let (status, body) =
        send_json(env.app(), Method::GET, "/auth/session", Some(&token), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "logged_in");
    assert_eq!(body["user_id"], 1);
    assert_eq!(
        *env.logs.0.lock().expect("logs"),
        vec![(UserId(1), UserOperation::Login), (UserId(1), UserOperation::AutoLogin)]
    );

    // 利用停止にすると suspended を返し、トークンは削除される
    env.users.states.lock().expect("lock").insert(UserId(1), UserAccountState::Suspended);
    let (status, body) =
        send_json(env.app(), Method::GET, "/auth/session", Some(&token), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "suspended");
    assert!(env.tokens.0.lock().expect("tokens").is_empty());

    // 削除済みなので次は no_token
    let (status, body) =
        send_json(env.app(), Method::GET, "/auth/session", Some(&token), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "no_token");
}

#[tokio::test]
async fn authenticated_extractor_は利用中のユーザーと管理者だけを通し未認証_期限切れ_停止中は401にする()
 {
    use kamatta_backend::domain::auto_login_token::TokenHasher;

    let env = TestEnv::new();
    env.users.states.lock().expect("lock").insert(UserId(11), UserAccountState::Active);
    env.admins.0.lock().expect("lock").insert(AdminId(99), AdminStatus::Active);
    let hasher = Sha256TokenHasher;
    let now = env.clock.now();

    let user_raw = "b".repeat(64);
    let admin_raw = "c".repeat(64);
    env.tokens
        .insert(&AutoLoginToken::issue(hasher.hash(&user_raw), Principal::User(UserId(11)), now))
        .await
        .expect("insert user token");
    env.tokens
        .insert(&AutoLoginToken::issue(hasher.hash(&admin_raw), Principal::Admin(AdminId(99)), now))
        .await
        .expect("insert admin token");

    async fn whoami(auth: Authenticated) -> axum::Json<Value> {
        match auth.principal() {
            Principal::User(id) => axum::Json(json!({ "kind": "user", "id": id.0 })),
            Principal::Admin(id) => axum::Json(json!({ "kind": "admin", "id": id.0 })),
        }
    }

    let protected = || Router::new().route("/whoami", get(whoami)).with_state(env.deps());

    // 未認証 → 401
    let (status, _) = send_json(protected(), Method::GET, "/whoami", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // ユーザー → kind=user, id=11
    let (status, body) =
        send_json(protected(), Method::GET, "/whoami", Some(&user_raw), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({ "kind": "user", "id": 11 }));

    // AuthDeps そのものでない状態(本番の AppState のように、ほかの機能の依存と並べたもの)からも、
    // FromRef で AuthDeps を取り出して本人を確かめられる(ADR-0085)
    #[derive(Clone)]
    struct WiderState {
        auth: AuthDeps,
        _other: u8,
    }
    impl FromRef<WiderState> for AuthDeps {
        fn from_ref(state: &WiderState) -> Self {
            state.auth.clone()
        }
    }
    let wider = Router::new()
        .route("/whoami", get(whoami))
        .with_state(WiderState { auth: env.deps(), _other: 0 });
    let (status, body) =
        send_json(wider.clone(), Method::GET, "/whoami", Some(&user_raw), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({ "kind": "user", "id": 11 }));
    let (status, _) = send_json(wider, Method::GET, "/whoami", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // 利用中の管理者 → kind=admin, id=99(sd24 で状態確認を実装済み)
    let (status, body) =
        send_json(protected(), Method::GET, "/whoami", Some(&admin_raw), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({ "kind": "admin", "id": 99 }));

    // 停止中の管理者 → 401 になり、トークンも削除される
    env.admins.0.lock().expect("lock").insert(AdminId(99), AdminStatus::Suspended);
    let (status, _) = send_json(protected(), Method::GET, "/whoami", Some(&admin_raw), None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert!(!env.tokens.0.lock().expect("tokens").contains_key(&hasher.hash(&admin_raw)));

    // 利用停止にすると 401 になり、トークンは消える(/auth/session を叩かなくても)
    env.users.states.lock().expect("lock").insert(UserId(11), UserAccountState::Suspended);
    let (status, _) = send_json(protected(), Method::GET, "/whoami", Some(&user_raw), None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert!(!env.tokens.0.lock().expect("tokens").contains_key(&hasher.hash(&user_raw)));
    env.users.states.lock().expect("lock").insert(UserId(11), UserAccountState::Active);
    env.tokens
        .insert(&AutoLoginToken::issue(hasher.hash(&user_raw), Principal::User(UserId(11)), now))
        .await
        .expect("insert user token again");

    // 30 日経過で期限切れ → 401
    env.clock.advance(TimeDelta::days(30));
    let (status, _) = send_json(protected(), Method::GET, "/whoami", Some(&user_raw), None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}
