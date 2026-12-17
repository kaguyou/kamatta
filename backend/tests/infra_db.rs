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

async fn reset_admin_tables(pool: &PgPool) {
    sqlx::query(
        "TRUNCATE TABLE request_approvals, admin_operation_permission_requests,
                        admin_operation_logs, user_operation_logs, auto_login_tokens,
                        profiles, admins, users, google_accounts
         RESTART IDENTITY CASCADE",
    )
    .execute(pool)
    .await
    .expect("truncate");
}

#[tokio::test]
#[ignore = "要 PostgreSQL(make test-db で実行)"]
async fn pg_users_停止済み一覧は人ごとに1行で最新世代を返し過去世代idでも停止解除できる() {
    let pool = connect_test_db().await;
    reset_admin_tables(&pool).await;
    let now = fixed_time();

    sqlx::query(
        "INSERT INTO google_accounts (google_account_id, google_email, user_status, suspend_reason, suspended_at)
         VALUES ('sub-s1', 's1@g.neec.ac.jp', 2, '規約違反', $1),
                ('sub-ok', 'ok@g.neec.ac.jp', 1, NULL, NULL)",
    )
    .bind(now)
    .execute(&pool)
    .await
    .expect("google");

    // sub-s1 に 2 世代(世代 1 は削除済み、世代 2 が最新)
    let (u1,): (i64,) = sqlx::query_as(
        "INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at, is_deleted, deleted_at)
         VALUES ('sub-s1', 1, 1, 'a024c0010', true, $1, true, $1) RETURNING user_id",
    )
    .bind(now - TimeDelta::days(5))
    .fetch_one(&pool)
    .await
    .expect("u1");
    let (u2,): (i64,) = sqlx::query_as(
        "INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at)
         VALUES ('sub-s1', 2, 1, 'a024c0010', true, $1) RETURNING user_id",
    )
    .bind(now - TimeDelta::days(1))
    .fetch_one(&pool)
    .await
    .expect("u2");
    sqlx::query(
        "INSERT INTO profiles (user_id, display_name) VALUES ($1, '旧世代'), ($2, '最新世代')",
    )
    .bind(u1)
    .bind(u2)
    .execute(&pool)
    .await
    .expect("profiles");

    let repo = PgUserRepo::new(pool.clone());
    let list = repo.list_suspended().await.expect("list");
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].user_id, UserId(u2));
    assert_eq!(list[0].display_name.as_deref(), Some("最新世代"));
    assert_eq!(list[0].generation, 2);
    assert_eq!(list[0].suspend_reason, "規約違反");

    // 過去世代(u1)の ID を渡しても、その人(Googleアカウント)の停止が解除され理由・日時が NULL になる
    let out = repo.unsuspend_by_user_id(UserId(u1)).await.expect("unsuspend");
    assert!(out, "停止中の行を 1 件書き換える");
    assert!(repo.list_suspended().await.expect("list").is_empty());

    let (st, reason, at): (i32, Option<String>, Option<DateTime<Utc>>) = sqlx::query_as(
        "SELECT user_status, suspend_reason, suspended_at FROM google_accounts WHERE google_account_id = 'sub-s1'",
    )
    .fetch_one(&pool)
    .await
    .expect("check");
    assert_eq!(st, 1);
    assert_eq!(reason, None);
    assert_eq!(at, None);

    // すでに利用中なら書き換えない(停止中かどうかの判断は app: find_state は Active を返す)
    let out2 = repo.unsuspend_by_user_id(UserId(u2)).await.expect("again");
    assert!(!out2, "利用中の行は書き換えない");
    assert_eq!(
        repo.find_state(UserId(u2)).await.expect("state"),
        Some(kamatta_backend::domain::user::UserAccountState::Active)
    );
    // 無い ID でも何も書き換えない(見つからないの判断は app: find_state は None を返す)
    assert!(!repo.unsuspend_by_user_id(UserId(u2 + 1000)).await.expect("missing"));
    assert_eq!(repo.find_state(UserId(u2 + 1000)).await.expect("state"), None);
}

#[tokio::test]
#[ignore = "要 PostgreSQL(make test-db で実行)"]
async fn pg_permission_requests_は行ロックとトランザクションで二重承認と同時承認を防ぐ() {
    use kamatta_backend::app::admin_permission_requests::{
        AdminPermissionRequestsDeps, approve_request,
    };
    use kamatta_backend::domain::permission_request::{
        AddAdminTarget, NewPermissionRequest, PermissionRequestRepo, PermissionRequestTarget,
    };
    use kamatta_backend::infra::pg_permission_requests::PgPermissionRequestRepo;

    let pool = connect_test_db().await;
    reset_admin_tables(&pool).await;
    let now = fixed_time();

    // 管理者 4 名(申請者 1 + 承認者 2・3・4)
    for (email, name) in [
        ("dev-admin@g.neec.ac.jp", "管理者1"),
        ("dev-admin2@g.neec.ac.jp", "管理者2"),
        ("dev-admin3@g.neec.ac.jp", "管理者3"),
        ("dev-admin4@g.neec.ac.jp", "管理者4"),
    ] {
        sqlx::query(
            "INSERT INTO admins (admin_email, admin_name, admin_status, created_at)
             VALUES ($1, $2, 1, $3)",
        )
        .bind(email)
        .bind(name)
        .bind(now)
        .execute(&pool)
        .await
        .expect("admin");
    }

    let repo = Arc::new(PgPermissionRequestRepo::new(pool.clone()));
    let req_id = repo
        .create(&NewPermissionRequest {
            requester_id: AdminId(1),
            target: PermissionRequestTarget::AddAdmin(AddAdminTarget {
                admin_name: "新任管理者".into(),
                admin_email: "new-admin@g.neec.ac.jp".into(),
            }),
            request_reason: "増員".into(),
            requested_at: now,
        })
        .await
        .expect("create");

    let deps = AdminPermissionRequestsDeps {
        permission_requests: repo.clone(),
        clock: Arc::new(FixedClock(now)),
    };

    // 同一管理者(AdminId(2))による同時二重承認 → 片方だけ成功、片方は Conflict
    let d1 = deps.clone();
    let d2 = deps.clone();
    let (r1, r2) = tokio::join!(
        approve_request(&d1, AdminId(2), req_id),
        approve_request(&d2, AdminId(2), req_id),
    );
    let ok_count = usize::from(r1.is_ok()) + usize::from(r2.is_ok());
    let conflict_count =
        usize::from(matches!(r1, Err(kamatta_backend::domain::error::DomainError::Conflict(_))))
            + usize::from(matches!(
                r2,
                Err(kamatta_backend::domain::error::DomainError::Conflict(_))
            ));
    assert_eq!(ok_count, 1);
    assert_eq!(conflict_count, 1);

    // 承認者 3 と 4 が同時に 2 人目・3 人目の承認を叩く → 行ロックで直列化され 1 人だけ実行、もう 1 人は Conflict
    let d3 = deps.clone();
    let d4 = deps.clone();
    let (r3, r4) = tokio::join!(
        approve_request(&d3, AdminId(3), req_id),
        approve_request(&d4, AdminId(4), req_id),
    );
    let exec_ok = [r3, r4];
    let succeeded: Vec<_> = exec_ok.iter().filter_map(|r| r.as_ref().ok()).collect();
    let conflicted = exec_ok
        .iter()
        .filter(|r| matches!(r, Err(kamatta_backend::domain::error::DomainError::Conflict(_))))
        .count();
    assert_eq!(succeeded.len(), 1);
    assert_eq!(conflicted, 1);
    assert!(succeeded[0].executed);
    assert_eq!(succeeded[0].approval_count, 2);

    // 新任管理者がちょうど 1 行だけ登録されている
    let (added,): (i64,) =
        sqlx::query_as("SELECT count(*) FROM admins WHERE admin_email = 'new-admin@g.neec.ac.jp'")
            .fetch_one(&pool)
            .await
            .expect("count");
    assert_eq!(added, 1);

    // 停止申請の 2 人目承認で対象管理者が停止され、トークンも失効する
    let susp_req_id = repo
        .create(&NewPermissionRequest {
            requester_id: AdminId(1),
            target: PermissionRequestTarget::SuspendAdmin {
                target_admin_id: AdminId(4),
                target_summary: "管理者4 (dev-admin4@g.neec.ac.jp)".into(),
            },
            request_reason: "異動".into(),
            requested_at: now,
        })
        .await
        .expect("create suspend");
    approve_request(&deps, AdminId(2), susp_req_id).await.expect("1st");
    let out = approve_request(&deps, AdminId(3), susp_req_id).await.expect("2nd");
    assert!(out.executed);

    let (st,): (i32,) = sqlx::query_as("SELECT admin_status FROM admins WHERE admin_id = 4")
        .fetch_one(&pool)
        .await
        .expect("status");
    assert_eq!(st, 2);
}

#[tokio::test]
#[ignore = "要 PostgreSQL(make test-db で実行)"]
async fn 本物のdbでユーザー側停止中の管理者がログインからプロフィール編集とログ閲覧とログアウトまで動く()
 {
    use kamatta_backend::entry::{app_router, build_app_state};
    use kamatta_backend::infra::dev_auth::DevIdTokenVerifier;

    let pool = connect_test_db().await;
    reset_admin_tables(&pool).await;
    let now = fixed_time();

    // ユーザー側が利用停止中(user_status = 2)の Googleアカウント と、未紐づけの利用中管理者
    sqlx::query(
        "INSERT INTO google_accounts (google_account_id, google_email, user_status, suspend_reason, suspended_at)
         VALUES ('sub-dual', 'dev-admin@g.neec.ac.jp', 2, 'SNS側で停止', $1)",
    )
    .bind(now)
    .execute(&pool)
    .await
    .expect("google");
    sqlx::query(
        "INSERT INTO admins (admin_email, admin_name, admin_status, created_at)
         VALUES ('dev-admin@g.neec.ac.jp', '管理者太郎', 1, $1)",
    )
    .bind(now)
    .execute(&pool)
    .await
    .expect("admin");

    let state = build_app_state(
        pool.clone(),
        Arc::new(DevIdTokenVerifier),
        Arc::new(FixedClock(now)),
        "g.neec.ac.jp",
    );
    let app = app_router(state);

    // 1. ユーザー側が停止中でも管理者ログインが成功し、google_account_id と last_login_at が更新される(ADR-0050)
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/admin/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({ "id_token": "dev:sub-dual:dev-admin@g.neec.ac.jp" }).to_string(),
                ))
                .expect("req"),
        )
        .await
        .expect("res");
    assert_eq!(res.status(), StatusCode::OK);
    let body: Value =
        serde_json::from_slice(&res.into_body().collect().await.expect("body").to_bytes())
            .expect("json");
    assert_eq!(body["status"], "success");
    let token = body["token"].as_str().expect("token").to_string();

    // 2. プロフィール更新
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri("/admin/profile")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(json!({ "image_url": "https://example.com/a.png" }).to_string()))
                .expect("req"),
        )
        .await
        .expect("res");
    assert_eq!(res.status(), StatusCode::OK);
    let prof: Value =
        serde_json::from_slice(&res.into_body().collect().await.expect("body").to_bytes())
            .expect("json");
    assert_eq!(prof["image_url"], "https://example.com/a.png");
    assert!(prof["last_login_at"].is_string());

    // 3. 管理者ログ取得(種別 1 ログイン・種別 3 プロフィール編集)
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/admin/logs/admins")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("res");
    assert_eq!(res.status(), StatusCode::OK);
    let logs: Value =
        serde_json::from_slice(&res.into_body().collect().await.expect("body").to_bytes())
            .expect("json");
    assert_eq!(logs["logs"].as_array().expect("arr").len(), 2);

    // 4. ログアウト → トークン削除とログ種別 2 記録
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/admin/auth/logout")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("res");
    assert_eq!(res.status(), StatusCode::OK);

    let res = app
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/admin/profile")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("res");
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
}
