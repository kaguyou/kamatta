//! infra(PostgreSQL の DM 実装)をマイグレーション適用済みの本物の PostgreSQL で確かめるテスト。
//!
//! - `cargo test` だけでは実行しない(`#[ignore]`)
//! - `make test-db` が使い捨ての PostgreSQL 17 コンテナに対して `--ignored` で実行する
//! - 表を消すので、本番と同じ `DATABASE_URL` は読まない。専用の `KAMATTA_TEST_DATABASE_URL` だけを読み、
//!   つないだ先の DB 名が `kamatta_infra_test` でなければ消す前に止める。未設定ならスキップせず必ず失敗させる(ADR-0002)
use std::sync::Arc;

use async_trait::async_trait;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use chrono::{DateTime, TimeDelta, TimeZone, Utc};
use http_body_util::BodyExt;
use kamatta_backend::domain::auth::{IdTokenVerifier, IdentityClaims};
use kamatta_backend::domain::auto_login_token::{
    AdminId, AutoLoginToken, AutoLoginTokenRepo, Principal, TokenHasher,
};
use kamatta_backend::domain::clock::Clock;
use kamatta_backend::domain::error::DomainResult;
use kamatta_backend::domain::google_account::{GoogleAccountRepo, UserStatus};
use kamatta_backend::domain::user::{UserAccountState, UserId, UserRepo};
use kamatta_backend::domain::user_operation_log::{UserOperation, UserOperationLogRepo};
use kamatta_backend::entry::{build_auth_deps, router_with_deps};
use kamatta_backend::infra::crypto::Sha256TokenHasher;
use kamatta_backend::infra::db;
use kamatta_backend::infra::pg_auto_login_tokens::PgAutoLoginTokenRepo;
use kamatta_backend::infra::pg_google_accounts::PgGoogleAccountRepo;
use kamatta_backend::infra::pg_user_operation_logs::PgUserOperationLogRepo;
use kamatta_backend::infra::pg_users::PgUserRepo;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

/// 表を消してよい DB の名前。`make test-db`(scripts/test-migrations.sh)が使い捨てのコンテナに作る。
const TEST_DB_NAME: &str = "kamatta_infra_test";

async fn connect_test_db() -> PgPool {
    let url = std::env::var("KAMATTA_TEST_DATABASE_URL").expect(
        "KAMATTA_TEST_DATABASE_URL が未設定。make test-db から実行すること(スキップしない)",
    );
    let pool = db::connect(&url).await.expect("PostgreSQL への接続とマイグレーション適用に失敗");
    let (name,): (String,) =
        sqlx::query_as("SELECT current_database()").fetch_one(&pool).await.expect("DB 名");
    assert_eq!(name, TEST_DB_NAME, "表を消すテストなので、{TEST_DB_NAME} 以外の DB では回さない");
    pool
}

async fn reset_auth_tables(pool: &PgPool) {
    sqlx::query(
        "TRUNCATE TABLE user_operation_logs, auto_login_tokens, admins, users, google_accounts
         RESTART IDENTITY CASCADE",
    )
    .execute(pool)
    .await
    .expect("truncate");
}

fn fixed_time() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 17, 10, 0, 0).single().expect("valid time")
}

struct FixedClock(DateTime<Utc>);

impl Clock for FixedClock {
    fn now(&self) -> DateTime<Utc> {
        self.0
    }
}

struct StubVerifier(IdentityClaims);

#[async_trait]
impl IdTokenVerifier for StubVerifier {
    async fn verify(&self, _id_token: &str) -> DomainResult<IdentityClaims> {
        Ok(self.0.clone())
    }
}

#[tokio::test]
#[ignore = "要 PostgreSQL(make test-db で実行)"]
async fn pg_google_accounts_と_pg_users_は最新世代と停止と削除を正しく読む() {
    let pool = connect_test_db().await;
    reset_auth_tables(&pool).await;
    let now = fixed_time();

    sqlx::query(
        "INSERT INTO google_accounts (google_account_id, google_email, user_status)
         VALUES ('sub-multi', 'multi@g.neec.ac.jp', 1),
                ('sub-susp', 'susp@g.neec.ac.jp', 1)",
    )
    .execute(&pool)
    .await
    .expect("insert google_accounts");
    sqlx::query(
        "UPDATE google_accounts
            SET user_status = 2, suspend_reason = '規約違反', suspended_at = $1
          WHERE google_account_id = 'sub-susp'",
    )
    .bind(now)
    .execute(&pool)
    .await
    .expect("suspend sub-susp");

    // sub-multi: 世代 1(削除済み) と 世代 2(利用中)
    let (u1_id,): (i64,) = sqlx::query_as(
        "INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at, is_deleted, deleted_at)
         VALUES ('sub-multi', 1, 1, 'a024c0001', true, $1, true, $1)
         RETURNING user_id",
    )
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("insert gen 1");
    let (u2_id,): (i64,) = sqlx::query_as(
        "INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at)
         VALUES ('sub-multi', 2, 1, 'a024c0001', true, $1)
         RETURNING user_id",
    )
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("insert gen 2");

    // sub-susp: 世代 1(論理削除済みだが Googleアカウント が停止中 → Suspended が優先: ADR-0050)
    let (u_susp_id,): (i64,) = sqlx::query_as(
        "INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at, is_deleted, deleted_at)
         VALUES ('sub-susp', 1, 1, 'a024c0002', true, $1, true, $1)
         RETURNING user_id",
    )
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("insert susp user");

    let g_repo = PgGoogleAccountRepo::new(pool.clone());
    assert!(g_repo.find_by_id("missing").await.expect("find").is_none());
    let g_multi = g_repo.find_by_id("sub-multi").await.expect("find").expect("exists");
    assert_eq!(g_multi.google_email, "multi@g.neec.ac.jp");
    assert_eq!(g_multi.user_status, UserStatus::Active);
    let g_susp = g_repo.find_by_id("sub-susp").await.expect("find").expect("exists");
    assert_eq!(g_susp.user_status, UserStatus::Suspended);

    let u_repo = PgUserRepo::new(pool);
    assert_eq!(
        u_repo.find_state(UserId(u1_id)).await.expect("state"),
        Some(UserAccountState::Deleted)
    );
    assert_eq!(
        u_repo.find_state(UserId(u2_id)).await.expect("state"),
        Some(UserAccountState::Active)
    );
    assert_eq!(
        u_repo.find_state(UserId(u_susp_id)).await.expect("state"),
        Some(UserAccountState::Suspended)
    );
    assert_eq!(u_repo.find_state(UserId(999_999)).await.expect("state"), None);

    let latest =
        u_repo.find_latest_by_google_account("sub-multi").await.expect("latest").expect("exists");
    assert_eq!(latest.user_id, UserId(u2_id));
    assert_eq!(latest.generation, 2);
    assert_eq!(latest.state, UserAccountState::Active);

    let latest_susp =
        u_repo.find_latest_by_google_account("sub-susp").await.expect("latest").expect("exists");
    assert_eq!(latest_susp.state, UserAccountState::Suspended);
}

#[tokio::test]
#[ignore = "要 PostgreSQL(make test-db で実行)"]
async fn pg_auto_login_tokens_はユーザーと管理者のハッシュ登録と取得と削除ができる() {
    let pool = connect_test_db().await;
    reset_auth_tables(&pool).await;
    let now = fixed_time();

    sqlx::query(
        "INSERT INTO google_accounts (google_account_id, google_email)
         VALUES ('sub-t', 't@g.neec.ac.jp')",
    )
    .execute(&pool)
    .await
    .expect("google");
    let (user_id,): (i64,) = sqlx::query_as(
        "INSERT INTO users (google_account_id, generation, user_type, notify_on, created_at)
         VALUES ('sub-t', 1, 1, true, $1) RETURNING user_id",
    )
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("user");
    let (admin_id,): (i64,) = sqlx::query_as(
        "INSERT INTO admins (google_account_id, admin_email, admin_name, admin_status, created_at)
         VALUES ('sub-t', 'admin@g.neec.ac.jp', '管理者', 1, $1) RETURNING admin_id",
    )
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("admin");

    let repo = PgAutoLoginTokenRepo::new(pool);
    let hasher = Sha256TokenHasher;

    let user_hash = hasher.hash(&"1".repeat(64));
    let user_token =
        AutoLoginToken::issue(user_hash.clone(), Principal::User(UserId(user_id)), now);
    repo.insert(&user_token).await.expect("insert user token");

    let loaded_user = repo.find_by_hash(&user_hash).await.expect("find").expect("exists");
    assert_eq!(loaded_user, user_token);
    assert_eq!(loaded_user.expires_at, now + TimeDelta::days(30));

    let admin_hash = hasher.hash(&"2".repeat(64));
    let admin_token =
        AutoLoginToken::issue(admin_hash.clone(), Principal::Admin(AdminId(admin_id)), now);
    repo.insert(&admin_token).await.expect("insert admin token");

    let loaded_admin = repo.find_by_hash(&admin_hash).await.expect("find").expect("exists");
    assert_eq!(loaded_admin, admin_token);

    repo.delete_by_hash(&user_hash).await.expect("delete");
    assert!(repo.find_by_hash(&user_hash).await.expect("find").is_none());
    assert!(repo.find_by_hash(&admin_hash).await.expect("find").is_some());
}

#[tokio::test]
#[ignore = "要 PostgreSQL(make test-db で実行)"]
async fn pg_user_operation_logs_はログインと自動ログインを記録できる() {
    let pool = connect_test_db().await;
    reset_auth_tables(&pool).await;
    let now = fixed_time();

    sqlx::query(
        "INSERT INTO google_accounts (google_account_id, google_email)
         VALUES ('sub-log', 'log@g.neec.ac.jp')",
    )
    .execute(&pool)
    .await
    .expect("google");
    let (user_id,): (i64,) = sqlx::query_as(
        "INSERT INTO users (google_account_id, generation, user_type, notify_on, created_at)
         VALUES ('sub-log', 1, 2, true, $1) RETURNING user_id",
    )
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("user");

    let repo = PgUserOperationLogRepo::new(pool.clone());
    repo.record(UserId(user_id), UserOperation::Login, None, now).await.expect("record login");
    repo.record(
        UserId(user_id),
        UserOperation::AutoLogin,
        Some("詳細"),
        now + TimeDelta::seconds(5),
    )
    .await
    .expect("record auto_login");

    let rows: Vec<(i64, i32, Option<String>)> = sqlx::query_as(
        "SELECT user_id, operation, operation_detail
           FROM user_operation_logs
          ORDER BY log_id ASC",
    )
    .fetch_all(&pool)
    .await
    .expect("select logs");
    assert_eq!(rows, vec![(user_id, 1, None), (user_id, 2, Some("詳細".into()))]);
}

#[tokio::test]
#[ignore = "要 PostgreSQL(make test-db で実行)"]
async fn 本物のdbを通してloginからsessionと停止による失効まで一貫して動く() {
    let pool = connect_test_db().await;
    reset_auth_tables(&pool).await;
    let now = fixed_time();

    sqlx::query(
        "INSERT INTO google_accounts (google_account_id, google_email)
         VALUES ('sub-e2e', 'a024c0099@g.neec.ac.jp')",
    )
    .execute(&pool)
    .await
    .expect("google");
    let (user_id,): (i64,) = sqlx::query_as(
        "INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at)
         VALUES ('sub-e2e', 1, 1, 'a024c0099', true, $1) RETURNING user_id",
    )
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("user");

    let verifier = Arc::new(StubVerifier(IdentityClaims {
        sub: "sub-e2e".into(),
        email: "a024c0099@g.neec.ac.jp".into(),
        email_verified: true,
        hd: Some("g.neec.ac.jp".into()),
    }));
    let deps = build_auth_deps(pool.clone(), verifier, Arc::new(FixedClock(now)), "g.neec.ac.jp");

    // 1. POST /auth/login
    let res = router_with_deps(deps.clone())
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(json!({ "id_token": "stub" }).to_string()))
                .expect("req"),
        )
        .await
        .expect("res");
    assert_eq!(res.status(), StatusCode::OK);
    let body: Value =
        serde_json::from_slice(&res.into_body().collect().await.expect("body").to_bytes())
            .expect("json");
    assert_eq!(body["status"], "success");
    assert_eq!(body["user_id"], user_id);
    let token = body["token"].as_str().expect("token").to_string();
    assert_eq!(token.len(), 64);

    // 2. GET /auth/session (利用中)
    let res = router_with_deps(deps.clone())
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/auth/session")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("res");
    assert_eq!(res.status(), StatusCode::OK);
    let body: Value =
        serde_json::from_slice(&res.into_body().collect().await.expect("body").to_bytes())
            .expect("json");
    assert_eq!(body["status"], "logged_in");
    assert_eq!(body["user_id"], user_id);

    // 3. Googleアカウントを停止 → GET /auth/session は suspended を返し、トークン行を消す
    sqlx::query(
        "UPDATE google_accounts
            SET user_status = 2, suspend_reason = '停止テスト', suspended_at = $1
          WHERE google_account_id = 'sub-e2e'",
    )
    .bind(now)
    .execute(&pool)
    .await
    .expect("suspend");

    let res = router_with_deps(deps)
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/auth/session")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("res");
    assert_eq!(res.status(), StatusCode::OK);
    let body: Value =
        serde_json::from_slice(&res.into_body().collect().await.expect("body").to_bytes())
            .expect("json");
    assert_eq!(body["status"], "suspended");

    let (remaining,): (i64,) = sqlx::query_as("SELECT count(*) FROM auto_login_tokens")
        .fetch_one(&pool)
        .await
        .expect("count");
    assert_eq!(remaining, 0);

    let ops: Vec<(i32,)> =
        sqlx::query_as("SELECT operation FROM user_operation_logs ORDER BY log_id ASC")
            .fetch_all(&pool)
            .await
            .expect("ops");
    assert_eq!(ops, vec![(1,), (2,)]);
}
