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
use kamatta_backend::domain::calendar::{
    CalendarPeriod, ScheduleId, UserScheduleRepo, ValidatedScheduleInput,
};
use kamatta_backend::domain::clock::Clock;
use kamatta_backend::domain::error::DomainResult;
use kamatta_backend::domain::event::EventQueryRepo;
use kamatta_backend::domain::facility::{
    BuildingId, CongestionLevel, CongestionStatusRepo, FacilityId, FacilityRepo, FacilityUsePlanId,
    FacilityUsePlanRepo, NewFacilityUsePlan,
};
use kamatta_backend::domain::google_account::{GoogleAccount, GoogleAccountRepo, UserStatus};
use kamatta_backend::domain::user::{UserAccountState, UserId, UserRepo};
use kamatta_backend::domain::user_operation_log::{UserOperation, UserOperationLogRepo};
use kamatta_backend::entry::{app_router, build_app_state, build_auth_deps, router_with_deps};
use kamatta_backend::infra::crypto::Sha256TokenHasher;
use kamatta_backend::infra::db;
use kamatta_backend::infra::pg_auto_login_tokens::PgAutoLoginTokenRepo;
use kamatta_backend::infra::pg_calendar::PgUserScheduleRepo;
use kamatta_backend::infra::pg_events::PgEventRepo;
use kamatta_backend::infra::pg_facilities::{
    PgCongestionStatusRepo, PgFacilityRepo, PgFacilityUsePlanRepo,
};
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
        "INSERT INTO google_accounts (google_sub, google_email, user_status)
         VALUES ('sub-multi', 'multi@g.neec.ac.jp', 1),
                ('sub-susp', 'susp@g.neec.ac.jp', 1)",
    )
    .execute(&pool)
    .await
    .expect("insert google_accounts");
    sqlx::query(
        "UPDATE google_accounts
            SET user_status = 2, suspend_reason = '規約違反', suspended_at = $1
          WHERE google_sub = 'sub-susp'",
    )
    .bind(now)
    .execute(&pool)
    .await
    .expect("suspend sub-susp");

    // sub-multi: 世代 1(削除済み) と 世代 2(利用中)
    let (u1_id,): (i64,) = sqlx::query_as(
        "INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at, is_deleted, deleted_at)
         VALUES ((SELECT google_account_id FROM google_accounts WHERE google_sub = 'sub-multi'), 1, 1, 'a024c0001', true, $1, true, $1)
         RETURNING user_id",
    )
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("insert gen 1");
    let (u2_id,): (i64,) = sqlx::query_as(
        "INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at)
         VALUES ((SELECT google_account_id FROM google_accounts WHERE google_sub = 'sub-multi'), 2, 1, 'a024c0001', true, $1)
         RETURNING user_id",
    )
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("insert gen 2");

    // sub-susp: 世代 1(論理削除済みだが Googleアカウント が停止中 → Suspended が優先: ADR-0050)
    let (u_susp_id,): (i64,) = sqlx::query_as(
        "INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at, is_deleted, deleted_at)
         VALUES ((SELECT google_account_id FROM google_accounts WHERE google_sub = 'sub-susp'), 1, 1, 'a024c0002', true, $1, true, $1)
         RETURNING user_id",
    )
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("insert susp user");

    let g_repo = PgGoogleAccountRepo::new(pool.clone());
    assert!(g_repo.find_by_sub("missing").await.expect("find").is_none());
    let g_multi = g_repo.find_by_sub("sub-multi").await.expect("find").expect("exists");
    assert_eq!(g_multi.google_email, "multi@g.neec.ac.jp");
    assert_eq!(g_multi.user_status, UserStatus::Active);
    let g_susp = g_repo.find_by_sub("sub-susp").await.expect("find").expect("exists");
    assert_eq!(g_susp.user_status, UserStatus::Suspended);
    // GoogleアカウントID(自前の番号)でも同じ行が取れる(ADR-0087)
    let by_id = g_repo.find_by_id(g_multi.google_account_id).await.expect("find").expect("exists");
    assert_eq!(by_id, g_multi);
    // 登録は付いた番号を返し、同じ Google識別子 なら行を増やさずに同じ番号を返す
    let new_id = g_repo.insert("sub-new", "new@g.neec.ac.jp").await.expect("insert");
    let again = g_repo.insert_if_absent("sub-new", "other@g.neec.ac.jp").await.expect("again");
    assert_eq!(again, new_id);
    let g_new = g_repo.find_by_id(new_id).await.expect("find").expect("exists");
    assert_eq!(
        (g_new.google_sub.as_str(), g_new.google_email.as_str()),
        ("sub-new", "new@g.neec.ac.jp")
    );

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

    let latest = u_repo
        .find_latest_by_google_account(g_multi.google_account_id)
        .await
        .expect("latest")
        .expect("exists");
    assert_eq!(latest.user_id, UserId(u2_id));
    assert_eq!(latest.generation, 2);
    assert_eq!(latest.state, UserAccountState::Active);

    let latest_susp = u_repo
        .find_latest_by_google_account(g_susp.google_account_id)
        .await
        .expect("latest")
        .expect("exists");
    assert_eq!(latest_susp.state, UserAccountState::Suspended);
}

#[tokio::test]
#[ignore = "要 PostgreSQL(make test-db で実行)"]
async fn pg_auto_login_tokens_はユーザーと管理者のハッシュ登録と取得と削除ができる() {
    let pool = connect_test_db().await;
    reset_auth_tables(&pool).await;
    let now = fixed_time();

    sqlx::query(
        "INSERT INTO google_accounts (google_sub, google_email)
         VALUES ('sub-t', 't@g.neec.ac.jp')",
    )
    .execute(&pool)
    .await
    .expect("google");
    let (user_id,): (i64,) = sqlx::query_as(
        "INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at)
         VALUES ((SELECT google_account_id FROM google_accounts WHERE google_sub = 'sub-t'), 1, 1, 'a024c0007', true, $1) RETURNING user_id",
    )
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("user");
    let (admin_id,): (i64,) = sqlx::query_as(
        "INSERT INTO admins (google_account_id, admin_email, admin_name, admin_status, created_at)
         VALUES ((SELECT google_account_id FROM google_accounts WHERE google_sub = 'sub-t'), 'admin@g.neec.ac.jp', '管理者', 1, $1) RETURNING admin_id",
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
        "INSERT INTO google_accounts (google_sub, google_email)
         VALUES ('sub-log', 'log@g.neec.ac.jp')",
    )
    .execute(&pool)
    .await
    .expect("google");
    let (user_id,): (i64,) = sqlx::query_as(
        "INSERT INTO users (google_account_id, generation, user_type, notify_on, created_at)
         VALUES ((SELECT google_account_id FROM google_accounts WHERE google_sub = 'sub-log'), 1, 2, true, $1) RETURNING user_id",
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
async fn pg_user_operation_logs_の一覧は操作内容から対象の種類とidを返す() {
    let pool = connect_test_db().await;
    reset_auth_tables(&pool).await;
    let now = fixed_time();

    sqlx::query(
        "INSERT INTO google_accounts (google_sub, google_email)
         VALUES ('sub-target', 'target@g.neec.ac.jp')",
    )
    .execute(&pool)
    .await
    .expect("google");
    let (user_id,): (i64,) = sqlx::query_as(
        "INSERT INTO users (google_account_id, generation, user_type, notify_on, created_at)
         VALUES ((SELECT google_account_id FROM google_accounts WHERE google_sub = 'sub-target'), 1, 2, true, $1) RETURNING user_id",
    )
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("user");

    let repo = PgUserOperationLogRepo::new(pool.clone());
    repo.record(UserId(user_id), UserOperation::Login, None, now).await.expect("login");
    repo.record(
        UserId(user_id),
        UserOperation::CreatePost,
        Some("post_id=1042"),
        now + TimeDelta::seconds(1),
    )
    .await
    .expect("post");
    repo.record(
        UserId(user_id),
        UserOperation::CreateReport,
        Some("report_id=3,target_type=event,target_id=212,reason=1"),
        now + TimeDelta::seconds(2),
    )
    .await
    .expect("report");

    // 新しい順: 通報(対象はイベント #212)→ 投稿の作成(投稿 #1042)→ ログイン(対象なし)
    let logs = repo.list_recent(10, 0).await.expect("list");
    let targets: Vec<(Option<String>, Option<i64>)> =
        logs.iter().map(|l| (l.target_type.clone(), l.target_id)).collect();
    assert_eq!(
        targets,
        vec![(Some("event".into()), Some(212)), (Some("post".into()), Some(1042)), (None, None)]
    );
}

#[tokio::test]
#[ignore = "要 PostgreSQL(make test-db で実行)"]
async fn 本物のdbを通してloginからsessionと停止による失効まで一貫して動く() {
    let pool = connect_test_db().await;
    reset_auth_tables(&pool).await;
    let now = fixed_time();

    sqlx::query(
        "INSERT INTO google_accounts (google_sub, google_email)
         VALUES ('sub-e2e', 'a024c0099@g.neec.ac.jp')",
    )
    .execute(&pool)
    .await
    .expect("google");
    let (user_id,): (i64,) = sqlx::query_as(
        "INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at)
         VALUES ((SELECT google_account_id FROM google_accounts WHERE google_sub = 'sub-e2e'), 1, 1, 'a024c0099', true, $1) RETURNING user_id",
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
        name: None,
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
          WHERE google_sub = 'sub-e2e'",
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

async fn reset_all_user_tables(pool: &PgPool) {
    sqlx::query(
        "TRUNCATE TABLE
            notifications, follows, user_schedules, event_questions, event_announcements,
            event_participations, event_shares, event_likes, events,
            direct_messages, direct_message_rooms,
            poll_votes, poll_options, post_shares, post_likes, posts,
            notification_type_settings, profiles, departments,
            request_approvals, admin_operation_permission_requests, admin_operation_logs,
            user_operation_logs, auto_login_tokens, admins, users, google_accounts,
            facilities, floors, buildings
         RESTART IDENTITY CASCADE",
    )
    .execute(pool)
    .await
    .expect("truncate all");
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
async fn 本物のdbで新規登録と設定変更とログアウトと再登録が通る() {
    let pool = connect_test_db().await;
    reset_all_user_tables(&pool).await;
    let now = fixed_time();

    let verifier = Arc::new(StubVerifier(IdentityClaims {
        sub: "sub-reg".into(),
        email: "a024c0123@g.neec.ac.jp".into(),
        email_verified: true,
        hd: Some("g.neec.ac.jp".into()),
        name: Some("山田 花子".into()),
    }));
    let state = build_app_state(pool.clone(), verifier, Arc::new(FixedClock(now)), "g.neec.ac.jp");

    // 1. POST /auth/register → 世代 1 の学生アカウントとプロフィールを作成
    let res = app_router(state.clone())
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/auth/register")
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
    let user_id = body["user_id"].as_i64().expect("user_id");
    let token = body["token"].as_str().expect("token").to_string();

    // 2. PUT /settings/notifications/kinds/1 (オフ) & PATCH /settings/notifications (全体オフ)
    let res = app_router(state.clone())
        .oneshot(
            Request::builder()
                .method(Method::PUT)
                .uri("/settings/notifications/kinds/1")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(json!({ "enabled": false }).to_string()))
                .expect("req"),
        )
        .await
        .expect("res");
    assert_eq!(res.status(), StatusCode::OK);

    let res = app_router(state.clone())
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri("/settings/notifications")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(json!({ "notify_on": false }).to_string()))
                .expect("req"),
        )
        .await
        .expect("res");
    assert_eq!(res.status(), StatusCode::OK);

    // 3. GET /settings で保存内容を確認
    let res = app_router(state.clone())
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/settings")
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
    assert_eq!(body["user_id"], user_id);
    assert_eq!(body["display_name"], "山田 花子");
    assert_eq!(body["user_type"], "student");
    assert_eq!(body["email"], "a024c0123@g.neec.ac.jp");
    assert_eq!(body["notify_on"], false);
    assert_eq!(body["disabled_notification_kinds"], json!([1]));

    // 4. POST /auth/logout → トークン削除と操作ログ(5)記録
    let res = app_router(state.clone())
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/auth/logout")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("res");
    assert_eq!(res.status(), StatusCode::OK);

    let (token_count,): (i64,) = sqlx::query_as("SELECT count(*) FROM auto_login_tokens")
        .fetch_one(&pool)
        .await
        .expect("count");
    assert_eq!(token_count, 0);

    let ops: Vec<(i32,)> =
        sqlx::query_as("SELECT operation FROM user_operation_logs ORDER BY log_id ASC")
            .fetch_all(&pool)
            .await
            .expect("ops");
    assert_eq!(ops, vec![(3,), (5,)]);
}

#[tokio::test]
#[ignore = "要 PostgreSQL(make test-db で実行)"]
async fn アカウント削除の論理削除と中止通知と件数減算および30日以内の復活が正確に動く() {
    use kamatta_backend::domain::account_lifecycle::AccountLifecycleRepo;
    use kamatta_backend::infra::pg_account_lifecycle::PgAccountLifecycleRepo;

    let pool = connect_test_db().await;
    reset_all_user_tables(&pool).await;
    let base = fixed_time();
    let earlier_deleted = base - TimeDelta::hours(2);
    let delete_time = base;

    // ユーザー 3 人: 対象(u1)、相手(u2: 利用中)、削除済み相手(u3: 削除中なので中止通知を受けない)
    sqlx::query(
        "INSERT INTO google_accounts (google_sub, google_email)
         VALUES ('g1', 'a024c0001@g.neec.ac.jp'),
                ('g2', 'a024c0002@g.neec.ac.jp'),
                ('g3', 'a024c0003@g.neec.ac.jp')",
    )
    .execute(&pool)
    .await
    .expect("ga");
    let (u1,): (i64,) = sqlx::query_as(
        "INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at)
         VALUES ((SELECT google_account_id FROM google_accounts WHERE google_sub = 'g1'), 1, 1, 'a024c0001', true, $1) RETURNING user_id",
    )
    .bind(base - TimeDelta::days(10))
    .fetch_one(&pool)
    .await
    .expect("u1");
    let (u2,): (i64,) = sqlx::query_as(
        "INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at)
         VALUES ((SELECT google_account_id FROM google_accounts WHERE google_sub = 'g2'), 1, 1, 'a024c0002', true, $1) RETURNING user_id",
    )
    .bind(base - TimeDelta::days(10))
    .fetch_one(&pool)
    .await
    .expect("u2");
    let (u3,): (i64,) = sqlx::query_as(
        "INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at, is_deleted, deleted_at)
         VALUES ((SELECT google_account_id FROM google_accounts WHERE google_sub = 'g3'), 1, 1, 'a024c0003', true, $1, true, $2) RETURNING user_id",
    )
    .bind(base - TimeDelta::days(10))
    .bind(earlier_deleted)
    .fetch_one(&pool)
    .await
    .expect("u3");

    sqlx::query(
        "INSERT INTO profiles (user_id, display_name, following_count, follower_count)
         VALUES ($1, 'U1', 1, 1), ($2, 'U2', 1, 1), ($3, 'U3', 0, 0)",
    )
    .bind(u1)
    .bind(u2)
    .bind(u3)
    .execute(&pool)
    .await
    .expect("profiles");

    // 相互フォロー(u1 <-> u2)
    sqlx::query(
        "INSERT INTO follows (followee_id, follower_id, followed_at)
         VALUES ($1, $2, $3), ($2, $1, $3)",
    )
    .bind(u1)
    .bind(u2)
    .bind(base - TimeDelta::days(5))
    .execute(&pool)
    .await
    .expect("follows");

    // 投稿: u1 の公開投稿、u1 の事前削除済み投稿(復活時に戻ってはいけない)、u2 の投稿(u1 がいいね・共有・投票)
    let (u1_post,): (i64,) = sqlx::query_as(
        "INSERT INTO posts (author_id, post_body, posted_at, visibility, is_draft, is_pinned)
         VALUES ($1, 'u1 の投稿', $2, 1, false, false) RETURNING post_id",
    )
    .bind(u1)
    .bind(base - TimeDelta::days(2))
    .fetch_one(&pool)
    .await
    .expect("u1_post");
    let (u1_old_deleted_post,): (i64,) = sqlx::query_as(
        "INSERT INTO posts (author_id, post_body, posted_at, visibility, is_draft, is_pinned, is_deleted, deleted_at)
         VALUES ($1, '前に自分で消した投稿', $2, 1, false, false, true, $3) RETURNING post_id",
    )
    .bind(u1)
    .bind(base - TimeDelta::days(4))
    .bind(earlier_deleted)
    .fetch_one(&pool)
    .await
    .expect("u1_old_deleted_post");
    let (u2_post,): (i64,) = sqlx::query_as(
        "INSERT INTO posts (author_id, post_body, posted_at, like_count, share_count, visibility, is_draft, is_pinned)
         VALUES ($1, 'u2 の投稿', $2, 1, 1, 1, false, false) RETURNING post_id",
    )
    .bind(u2)
    .bind(base - TimeDelta::days(3))
    .fetch_one(&pool)
    .await
    .expect("u2_post");

    sqlx::query("INSERT INTO post_likes (user_id, post_id, liked_at) VALUES ($1, $2, $3)")
        .bind(u1)
        .bind(u2_post)
        .bind(base - TimeDelta::days(1))
        .execute(&pool)
        .await
        .expect("post_like");
    sqlx::query("INSERT INTO post_shares (user_id, post_id, shared_at) VALUES ($1, $2, $3)")
        .bind(u1)
        .bind(u2_post)
        .bind(base - TimeDelta::days(1))
        .execute(&pool)
        .await
        .expect("post_share");
    sqlx::query(
        "INSERT INTO poll_options (post_id, sort_order, option_text) VALUES ($1, 1, 'はい'), ($1, 2, 'いいえ')",
    )
    .bind(u2_post)
    .execute(&pool)
    .await
    .expect("poll_options");
    sqlx::query(
        "INSERT INTO poll_votes (user_id, post_id, sort_order, voted_at) VALUES ($1, $2, 1, $3)",
    )
    .bind(u1)
    .bind(u2_post)
    .bind(base - TimeDelta::days(1))
    .execute(&pool)
    .await
    .expect("poll_vote");

    // DM と予定
    let (room_id,): (i64,) = sqlx::query_as(
        "INSERT INTO direct_message_rooms (member1_id, member2_id, created_at)
         VALUES ($1, $2, $3) RETURNING direct_message_room_id",
    )
    .bind(u1.min(u2))
    .bind(u1.max(u2))
    .bind(base - TimeDelta::days(3))
    .fetch_one(&pool)
    .await
    .expect("room");
    sqlx::query(
        "INSERT INTO direct_messages (direct_message_room_id, sender_id, message_body, sent_at)
         VALUES ($1, $2, 'こんにちは', $3)",
    )
    .bind(room_id)
    .bind(u1)
    .bind(base - TimeDelta::days(1))
    .execute(&pool)
    .await
    .expect("dm");
    sqlx::query(
        "INSERT INTO user_schedules (user_id, schedule_title, category, starts_at, ends_at, all_day)
         VALUES ($1, '授業', 1, $2, $3, false)",
    )
    .bind(u1)
    .bind(base + TimeDelta::days(1))
    .bind(base + TimeDelta::days(1) + TimeDelta::hours(1))
    .execute(&pool)
    .await
    .expect("schedule");

    // u1 主催の開催前イベント(u2 と削除済み u3 が参加)、お知らせ、質問
    let (ev_id,): (i64,) = sqlx::query_as(
        "INSERT INTO events (organizer_id, event_title, organizer_display_name, starts_at, ends_at, visibility, has_capacity, event_status, posted_at, venue_type, event_place)
         VALUES ($1, '交流会', 'U1', $2, $3, 1, false, 1, $4, 3, 'https://example.com')
         RETURNING event_id",
    )
    .bind(u1)
    .bind(base + TimeDelta::days(5))
    .bind(base + TimeDelta::days(5) + TimeDelta::hours(2))
    .bind(base - TimeDelta::days(1))
    .fetch_one(&pool)
    .await
    .expect("event");
    sqlx::query(
        "INSERT INTO event_participations (user_id, event_id, participation_status, applied_at)
         VALUES ($1, $2, 1, $3), ($4, $2, 1, $3)",
    )
    .bind(u2)
    .bind(ev_id)
    .bind(base - TimeDelta::hours(5))
    .bind(u3)
    .execute(&pool)
    .await
    .expect("participations");
    sqlx::query(
        "INSERT INTO event_announcements (event_id, author_id, announcement_body, posted_at)
         VALUES ($1, $2, '持ち物案内', $3)",
    )
    .bind(ev_id)
    .bind(u1)
    .bind(base - TimeDelta::hours(4))
    .execute(&pool)
    .await
    .expect("announcement");
    sqlx::query(
        "INSERT INTO event_questions (event_id, author_id, question_body, posted_at)
         VALUES ($1, $2, '何時からですか', $3)",
    )
    .bind(ev_id)
    .bind(u2)
    .bind(base - TimeDelta::hours(3))
    .execute(&pool)
    .await
    .expect("question");

    // 1. 論理削除を実行(sd23-51〜104)
    let repo = PgAccountLifecycleRepo::new(pool.clone());
    let del_summary = repo.soft_delete_user_data(UserId(u1), delete_time).await.expect("delete");
    // 利用中の u2 だけに中止通知(種別 10)が作られ、削除中の u3 には作られない
    assert_eq!(del_summary.canceled_event_notifications, 1);

    let notif_rows: Vec<(i64, i32, Option<i64>)> =
        sqlx::query_as("SELECT to_user_id, notification_kind, event_id FROM notifications")
            .fetch_all(&pool)
            .await
            .expect("notif");
    assert_eq!(notif_rows, vec![(u2, 10, Some(ev_id))]);

    // u2 の投稿のいいね数・共有数、u2 のフォロー数・フォロワー数が 0 に減っている
    let (u2_likes, u2_shares): (i32, i32) =
        sqlx::query_as("SELECT like_count, share_count FROM posts WHERE post_id = $1")
            .bind(u2_post)
            .fetch_one(&pool)
            .await
            .expect("u2_post");
    assert_eq!((u2_likes, u2_shares), (0, 0));

    let (u2_following, u2_follower): (i32, i32) =
        sqlx::query_as("SELECT following_count, follower_count FROM profiles WHERE user_id = $1")
            .bind(u2)
            .fetch_one(&pool)
            .await
            .expect("u2_profile");
    assert_eq!((u2_following, u2_follower), (0, 0));

    let (u1_deleted,): (bool,) = sqlx::query_as("SELECT is_deleted FROM users WHERE user_id = $1")
        .bind(u1)
        .fetch_one(&pool)
        .await
        .expect("u1");
    assert!(u1_deleted);

    // 2. 30 日以内の復活を実行(sd02-34〜81)
    let res_summary = repo.restore_user_data(UserId(u1), delete_time).await.expect("restore");
    assert_eq!(res_summary.restored_posts, 1);

    // 復活後: u1 の公開投稿は戻るが、以前に自分で消していた投稿は削除済みのまま
    let (u1_post_del,): (bool,) = sqlx::query_as("SELECT is_deleted FROM posts WHERE post_id = $1")
        .bind(u1_post)
        .fetch_one(&pool)
        .await
        .expect("u1_post");
    let (old_post_del,): (bool,) =
        sqlx::query_as("SELECT is_deleted FROM posts WHERE post_id = $1")
            .bind(u1_old_deleted_post)
            .fetch_one(&pool)
            .await
            .expect("old_post");
    assert!(!u1_post_del);
    assert!(old_post_del);

    // u2 の投稿のいいね数・共有数、u2 のフォロー数・フォロワー数が 1 に戻っている
    let (u2_likes, u2_shares): (i32, i32) =
        sqlx::query_as("SELECT like_count, share_count FROM posts WHERE post_id = $1")
            .bind(u2_post)
            .fetch_one(&pool)
            .await
            .expect("u2_post");
    assert_eq!((u2_likes, u2_shares), (1, 1));

    let (u2_following, u2_follower): (i32, i32) =
        sqlx::query_as("SELECT following_count, follower_count FROM profiles WHERE user_id = $1")
            .bind(u2)
            .fetch_one(&pool)
            .await
            .expect("u2_profile");
    assert_eq!((u2_following, u2_follower), (1, 1));

    let (u1_deleted,): (bool,) = sqlx::query_as("SELECT is_deleted FROM users WHERE user_id = $1")
        .bind(u1)
        .fetch_one(&pool)
        .await
        .expect("u1");
    assert!(!u1_deleted);
}

/// 削除・復活のテスト用に、Googleアカウント・世代 1 のユーザー・プロフィールを作る。
async fn insert_user_with_profile(pool: &PgPool, ga: &str, created_at: DateTime<Utc>) -> i64 {
    sqlx::query("INSERT INTO google_accounts (google_sub, google_email) VALUES ($1, $2)")
        .bind(ga)
        .bind(format!("{ga}@g.neec.ac.jp"))
        .execute(pool)
        .await
        .expect("ga");
    let (uid,): (i64,) = sqlx::query_as(
        "INSERT INTO users (google_account_id, generation, user_type, notify_on, created_at)
         VALUES ((SELECT google_account_id FROM google_accounts WHERE google_sub = $1), 1, 2, true, $2) RETURNING user_id",
    )
    .bind(ga)
    .bind(created_at)
    .fetch_one(pool)
    .await
    .expect("user");
    sqlx::query("INSERT INTO profiles (user_id, display_name) VALUES ($1, $2)")
        .bind(uid)
        .bind(ga)
        .execute(pool)
        .await
        .expect("profile");
    uid
}

#[tokio::test]
#[ignore = "要 PostgreSQL(make test-db で実行)"]
async fn 登録はユーザーとプロフィールを1つのトランザクションで作りプロフィールが失敗したらユーザーも残さない()
 {
    use kamatta_backend::domain::account_lifecycle::AccountLifecycleRepo;
    use kamatta_backend::domain::department::DepartmentId;
    use kamatta_backend::domain::error::DomainError;
    use kamatta_backend::domain::user::{NewUser, UserType};
    use kamatta_backend::infra::pg_account_lifecycle::PgAccountLifecycleRepo;

    let pool = connect_test_db().await;
    reset_all_user_tables(&pool).await;
    let now = fixed_time();
    let repo = PgAccountLifecycleRepo::new(pool.clone());
    sqlx::query(
        "INSERT INTO google_accounts (google_sub, google_email)
         VALUES ('g-ok', 'a024c0001@g.neec.ac.jp'), ('g-ng', 'a024c0002@g.neec.ac.jp')",
    )
    .execute(&pool)
    .await
    .expect("ga");
    let google_accounts = PgGoogleAccountRepo::new(pool.clone());
    let ga_ok = google_accounts.find_by_sub("g-ok").await.expect("ga").expect("exists");
    let ga_ng = google_accounts.find_by_sub("g-ng").await.expect("ga").expect("exists");
    let new_user = |ga: &GoogleAccount, num: &str| NewUser {
        google_account_id: ga.google_account_id,
        generation: 1,
        user_type: UserType::Student,
        student_number: Some(num.into()),
        notify_on: true,
        created_at: now,
    };

    // 1. 失敗: 存在しない学科 ID でプロフィールの INSERT が外部キー違反になる → ユーザーの行も残らない
    let res = repo
        .create_user_with_profile(
            &new_user(&ga_ng, "a024c0002"),
            "失敗する人",
            Some(DepartmentId(999_999)),
        )
        .await;
    assert!(matches!(res, Err(DomainError::Internal(_))), "外部キー違反はエラー: {res:?}");
    let (users_ng,): (i64,) =
        sqlx::query_as("SELECT count(*) FROM users WHERE google_account_id = $1")
            .bind(ga_ng.google_account_id.0)
            .fetch_one(&pool)
            .await
            .expect("count");
    let (profiles_all,): (i64,) =
        sqlx::query_as("SELECT count(*) FROM profiles").fetch_one(&pool).await.expect("count");
    assert_eq!((users_ng, profiles_all), (0, 0), "ユーザーだけが残ってはいけない");

    // 2. 成功: ユーザーとプロフィールが両方できる
    let uid = repo
        .create_user_with_profile(&new_user(&ga_ok, "a024c0001"), "山田 花子", None)
        .await
        .expect("create");
    let (name,): (String,) = sqlx::query_as("SELECT display_name FROM profiles WHERE user_id = $1")
        .bind(uid.0)
        .fetch_one(&pool)
        .await
        .expect("profile");
    assert_eq!(name, "山田 花子");

    // 3. 同じ Googleアカウント・世代の 2 回目は Conflict(409)で、プロフィールも増えない
    let dup = repo.create_user_with_profile(&new_user(&ga_ok, "a024c0001"), "二重", None).await;
    assert!(matches!(dup, Err(DomainError::Conflict(_))), "重複は Conflict: {dup:?}");
    let (profiles_all,): (i64,) =
        sqlx::query_as("SELECT count(*) FROM profiles").fetch_one(&pool).await.expect("count");
    assert_eq!(profiles_all, 1);
}

#[tokio::test]
#[ignore = "要 PostgreSQL(make test-db で実行)"]
async fn 復活は後から削除された相手とのフォローと参加を戻さず相手の件数も増やさない() {
    use kamatta_backend::domain::account_lifecycle::AccountLifecycleRepo;
    use kamatta_backend::infra::pg_account_lifecycle::PgAccountLifecycleRepo;

    let pool = connect_test_db().await;
    reset_all_user_tables(&pool).await;
    let base = fixed_time();
    let a_deleted_at = base;
    let b_deleted_at = base + TimeDelta::hours(1);
    let a = insert_user_with_profile(&pool, "ga", base - TimeDelta::days(10)).await;
    let b = insert_user_with_profile(&pool, "gb", base - TimeDelta::days(10)).await;

    // A と B は相互フォロー(件数もそろえる)
    sqlx::query(
        "INSERT INTO follows (followee_id, follower_id, followed_at) VALUES ($1, $2, $3), ($2, $1, $3)",
    )
    .bind(a)
    .bind(b)
    .bind(base - TimeDelta::days(5))
    .execute(&pool)
    .await
    .expect("follows");
    sqlx::query(
        "UPDATE profiles SET following_count = 1, follower_count = 1 WHERE user_id IN ($1, $2)",
    )
    .bind(a)
    .bind(b)
    .execute(&pool)
    .await
    .expect("counts");

    // A 主催のイベントに B が参加
    let (ev,): (i64,) = sqlx::query_as(
        "INSERT INTO events (organizer_id, event_title, organizer_display_name, starts_at, ends_at, visibility, has_capacity, event_status, posted_at, venue_type, event_place)
         VALUES ($1, '交流会', 'A', $2, $3, 1, false, 1, $4, 3, 'https://example.com')
         RETURNING event_id",
    )
    .bind(a)
    .bind(base + TimeDelta::days(5))
    .bind(base + TimeDelta::days(5) + TimeDelta::hours(2))
    .bind(base - TimeDelta::days(1))
    .fetch_one(&pool)
    .await
    .expect("event");
    sqlx::query(
        "INSERT INTO event_participations (user_id, event_id, participation_status, applied_at)
         VALUES ($1, $2, 1, $3)",
    )
    .bind(b)
    .bind(ev)
    .bind(base - TimeDelta::hours(5))
    .execute(&pool)
    .await
    .expect("participation");

    // A が削除 → B が削除 → A が復活
    let repo = PgAccountLifecycleRepo::new(pool.clone());
    repo.soft_delete_user_data(UserId(a), a_deleted_at).await.expect("delete a");
    repo.soft_delete_user_data(UserId(b), b_deleted_at).await.expect("delete b");
    let counts_before: (i32, i32) =
        sqlx::query_as("SELECT following_count, follower_count FROM profiles WHERE user_id = $1")
            .bind(b)
            .fetch_one(&pool)
            .await
            .expect("b counts");
    repo.restore_user_data(UserId(a), a_deleted_at).await.expect("restore a");

    // フォローはどちら向きも削除のまま、B の件数は復活の前と同じ
    let follows: Vec<(bool,)> =
        sqlx::query_as("SELECT is_deleted FROM follows").fetch_all(&pool).await.expect("follows");
    assert_eq!(follows, vec![(true,), (true,)], "削除中の B とのフォローは戻さない");
    let counts_after: (i32, i32) =
        sqlx::query_as("SELECT following_count, follower_count FROM profiles WHERE user_id = $1")
            .bind(b)
            .fetch_one(&pool)
            .await
            .expect("b counts");
    assert_eq!(counts_after, counts_before);
    assert_eq!(counts_after, (0, 0));
    // 復活した A の件数も、戻さなかったフォローの分を数えない(前は 1/1 のまま残っていた)
    let a_counts: (i32, i32) =
        sqlx::query_as("SELECT following_count, follower_count FROM profiles WHERE user_id = $1")
            .bind(a)
            .fetch_one(&pool)
            .await
            .expect("a counts");
    assert_eq!(a_counts, (0, 0), "戻さなかったフォローは本人の件数にも数えない");

    // A のイベントは戻るが、削除中の B の参加は戻らない
    let (ev_deleted,): (bool,) =
        sqlx::query_as("SELECT is_deleted FROM events WHERE event_id = $1")
            .bind(ev)
            .fetch_one(&pool)
            .await
            .expect("event");
    assert!(!ev_deleted);
    let (part_deleted,): (bool,) = sqlx::query_as(
        "SELECT is_deleted FROM event_participations WHERE user_id = $1 AND event_id = $2",
    )
    .bind(b)
    .bind(ev)
    .fetch_one(&pool)
    .await
    .expect("participation");
    assert!(part_deleted, "削除中の B の参加は戻さない");
}

#[tokio::test]
#[ignore = "要 PostgreSQL(make test-db で実行)"]
async fn 復活は削除された投稿へのいいねを戻さずいいね数も増やさない() {
    use kamatta_backend::domain::account_lifecycle::AccountLifecycleRepo;
    use kamatta_backend::infra::pg_account_lifecycle::PgAccountLifecycleRepo;

    let pool = connect_test_db().await;
    reset_all_user_tables(&pool).await;
    let base = fixed_time();
    let a = insert_user_with_profile(&pool, "ga", base - TimeDelta::days(10)).await;
    let c = insert_user_with_profile(&pool, "gc", base - TimeDelta::days(10)).await;

    // C の投稿 P(後で削除される)と Q(残る)に、A がいいねしている
    let mut posts = Vec::new();
    for body in ["P", "Q"] {
        let (pid,): (i64,) = sqlx::query_as(
            "INSERT INTO posts (author_id, post_body, posted_at, like_count, visibility, is_draft, is_pinned)
             VALUES ($1, $2, $3, 1, 1, false, false) RETURNING post_id",
        )
        .bind(c)
        .bind(body)
        .bind(base - TimeDelta::days(2))
        .fetch_one(&pool)
        .await
        .expect("post");
        sqlx::query("INSERT INTO post_likes (user_id, post_id, liked_at) VALUES ($1, $2, $3)")
            .bind(a)
            .bind(pid)
            .bind(base - TimeDelta::days(1))
            .execute(&pool)
            .await
            .expect("like");
        posts.push(pid);
    }
    let (p, q) = (posts[0], posts[1]);

    // A が削除 → P が(C によって)削除 → A が復活
    let repo = PgAccountLifecycleRepo::new(pool.clone());
    repo.soft_delete_user_data(UserId(a), base).await.expect("delete a");
    sqlx::query("UPDATE posts SET is_deleted = true, deleted_at = $2 WHERE post_id = $1")
        .bind(p)
        .bind(base + TimeDelta::hours(1))
        .execute(&pool)
        .await
        .expect("delete p");
    repo.restore_user_data(UserId(a), base).await.expect("restore a");

    let like_state = |pid: i64| {
        let pool = pool.clone();
        async move {
            let (deleted,): (bool,) = sqlx::query_as(
                "SELECT is_deleted FROM post_likes WHERE user_id = $1 AND post_id = $2",
            )
            .bind(a)
            .bind(pid)
            .fetch_one(&pool)
            .await
            .expect("like");
            let (count,): (i32,) =
                sqlx::query_as("SELECT like_count FROM posts WHERE post_id = $1")
                    .bind(pid)
                    .fetch_one(&pool)
                    .await
                    .expect("count");
            (deleted, count)
        }
    };
    // 削除された P へのいいねは削除のまま、P のいいね数は削除で減った 0 のまま
    assert_eq!(like_state(p).await, (true, 0));
    // 残っている Q へのいいねは戻り、いいね数も 1 に戻る(絞り込みが全部を止めていないこと)
    assert_eq!(like_state(q).await, (false, 1));
}

/// Issue #152 台帳 23: アカウント復活時、削除済み投稿へのコメント・投票と削除済みユーザーとの DM は戻さず、
/// 相手が未削除(または今回一緒に復活した自分の投稿)の行だけを戻す。
#[tokio::test]
#[ignore = "要 PostgreSQL(make test-db で実行)"]
async fn 復活は削除済み投稿へのコメントと投票と削除済みユーザーとのdmを戻さず相手が生きている行だけ戻す()
 {
    use kamatta_backend::domain::account_lifecycle::AccountLifecycleRepo;
    use kamatta_backend::infra::pg_account_lifecycle::PgAccountLifecycleRepo;

    let pool = connect_test_db().await;
    reset_all_user_tables(&pool).await;
    let base = fixed_time();
    let a = insert_user_with_profile(&pool, "restore-a", base - TimeDelta::days(10)).await;
    let b = insert_user_with_profile(&pool, "restore-b", base - TimeDelta::days(10)).await;
    let c = insert_user_with_profile(&pool, "restore-c", base - TimeDelta::days(10)).await;

    // C の投稿 p_del(後で削除される)と p_alive(残る)、それぞれにアンケート選択肢を付ける
    let mut c_posts = Vec::new();
    for body in ["削除される投稿", "残る投稿"] {
        let (pid,): (i64,) = sqlx::query_as(
            "INSERT INTO posts (author_id, post_body, posted_at, visibility, is_draft, is_pinned)
             VALUES ($1, $2, $3, 1, false, false) RETURNING post_id",
        )
        .bind(c)
        .bind(body)
        .bind(base - TimeDelta::days(3))
        .fetch_one(&pool)
        .await
        .expect("c post");
        sqlx::query(
            "INSERT INTO poll_options (post_id, sort_order, option_text)
             VALUES ($1, 1, 'はい'), ($1, 2, 'いいえ')",
        )
        .bind(pid)
        .execute(&pool)
        .await
        .expect("poll opts");
        sqlx::query(
            "INSERT INTO poll_votes (user_id, post_id, sort_order, voted_at)
             VALUES ($1, $2, 1, $3)",
        )
        .bind(a)
        .bind(pid)
        .bind(base - TimeDelta::days(2))
        .execute(&pool)
        .await
        .expect("vote");
        c_posts.push(pid);
    }
    let (p_del, p_alive) = (c_posts[0], c_posts[1]);

    // A 自身の投稿と、A のコメント 3 件(自分の投稿・削除される投稿・残る投稿)
    let (a_own_post,): (i64,) = sqlx::query_as(
        "INSERT INTO posts (author_id, post_body, posted_at, visibility, is_draft, is_pinned)
         VALUES ($1, 'A自身の投稿', $2, 1, false, false) RETURNING post_id",
    )
    .bind(a)
    .bind(base - TimeDelta::days(3))
    .fetch_one(&pool)
    .await
    .expect("a own post");

    let mut comments = Vec::new();
    for (parent, body) in [
        (a_own_post, "自分へのコメント"),
        (p_del, "削除投稿へのコメント"),
        (p_alive, "生存投稿へのコメント"),
    ] {
        let (cid,): (i64,) = sqlx::query_as(
            "INSERT INTO posts (author_id, reply_to_id, post_body, posted_at, visibility, is_draft, is_pinned)
             VALUES ($1, $2, $3, $4, 1, false, false) RETURNING post_id",
        )
        .bind(a)
        .bind(parent)
        .bind(body)
        .bind(base - TimeDelta::days(2))
        .fetch_one(&pool)
        .await
        .expect("comment");
        comments.push(cid);
    }
    let (c_own, c_on_del, c_on_alive) = (comments[0], comments[1], comments[2]);

    // DM ルーム 2 つ: (A, B[後で削除]) と (A, C[残る])
    let (ab_m1, ab_m2) = if a < b { (a, b) } else { (b, a) };
    let (room_ab,): (i64,) = sqlx::query_as(
        "INSERT INTO direct_message_rooms (member1_id, member2_id, created_at)
         VALUES ($1, $2, $3) RETURNING direct_message_room_id",
    )
    .bind(ab_m1)
    .bind(ab_m2)
    .bind(base - TimeDelta::days(5))
    .fetch_one(&pool)
    .await
    .expect("room ab");
    let (dm_a_to_b,): (i64,) = sqlx::query_as(
        "INSERT INTO direct_messages (direct_message_room_id, sender_id, message_body, sent_at)
         VALUES ($1, $2, 'AからBへ', $3) RETURNING direct_message_id",
    )
    .bind(room_ab)
    .bind(a)
    .bind(base - TimeDelta::days(2))
    .fetch_one(&pool)
    .await
    .expect("dm a->b");
    let (dm_b_to_a,): (i64,) = sqlx::query_as(
        "INSERT INTO direct_messages (direct_message_room_id, sender_id, message_body, sent_at)
         VALUES ($1, $2, 'BからAへ', $3) RETURNING direct_message_id",
    )
    .bind(room_ab)
    .bind(b)
    .bind(base - TimeDelta::days(2))
    .fetch_one(&pool)
    .await
    .expect("dm b->a");

    let (ac_m1, ac_m2) = if a < c { (a, c) } else { (c, a) };
    let (room_ac,): (i64,) = sqlx::query_as(
        "INSERT INTO direct_message_rooms (member1_id, member2_id, created_at)
         VALUES ($1, $2, $3) RETURNING direct_message_room_id",
    )
    .bind(ac_m1)
    .bind(ac_m2)
    .bind(base - TimeDelta::days(5))
    .fetch_one(&pool)
    .await
    .expect("room ac");
    let (dm_a_to_c,): (i64,) = sqlx::query_as(
        "INSERT INTO direct_messages (direct_message_room_id, sender_id, message_body, sent_at)
         VALUES ($1, $2, 'AからCへ', $3) RETURNING direct_message_id",
    )
    .bind(room_ac)
    .bind(a)
    .bind(base - TimeDelta::days(2))
    .fetch_one(&pool)
    .await
    .expect("dm a->c");

    // A が退会 → C の p_del が削除・B が退会 → A が復活
    let repo = PgAccountLifecycleRepo::new(pool.clone());
    repo.soft_delete_user_data(UserId(a), base).await.expect("delete a");
    sqlx::query("UPDATE posts SET is_deleted = true, deleted_at = $2 WHERE post_id = $1")
        .bind(p_del)
        .bind(base + TimeDelta::hours(1))
        .execute(&pool)
        .await
        .expect("delete p_del");
    repo.soft_delete_user_data(UserId(b), base + TimeDelta::hours(2)).await.expect("delete b");

    let summary = repo.restore_user_data(UserId(a), base).await.expect("restore a");
    assert_eq!(
        summary.restored_posts, 3,
        "自分の親投稿・自分へのコメント・生存投稿へのコメントの 3 件だけが戻る"
    );

    let post_deleted = |pid: i64| {
        let pool = pool.clone();
        async move {
            let (d,): (bool,) = sqlx::query_as("SELECT is_deleted FROM posts WHERE post_id = $1")
                .bind(pid)
                .fetch_one(&pool)
                .await
                .expect("post");
            d
        }
    };
    assert!(!post_deleted(a_own_post).await, "自分の親投稿は戻る");
    assert!(!post_deleted(c_own).await, "同時に戻った自分の親投稿へのコメントは戻る");
    assert!(!post_deleted(c_on_alive).await, "未削除投稿へのコメントは戻る");
    assert!(post_deleted(c_on_del).await, "削除済み投稿へのコメントは戻らない");

    let vote_deleted = |pid: i64| {
        let pool = pool.clone();
        async move {
            let (d,): (bool,) = sqlx::query_as(
                "SELECT is_deleted FROM poll_votes WHERE user_id = $1 AND post_id = $2",
            )
            .bind(a)
            .bind(pid)
            .fetch_one(&pool)
            .await
            .expect("vote");
            d
        }
    };
    assert!(!vote_deleted(p_alive).await, "未削除投稿への投票は戻る");
    assert!(vote_deleted(p_del).await, "削除済み投稿への投票は戻らない");

    let dm_deleted = |mid: i64| {
        let pool = pool.clone();
        async move {
            let (d,): (bool,) = sqlx::query_as(
                "SELECT is_deleted FROM direct_messages WHERE direct_message_id = $1",
            )
            .bind(mid)
            .fetch_one(&pool)
            .await
            .expect("dm");
            d
        }
    };
    assert!(!dm_deleted(dm_a_to_c).await, "未削除ユーザー C への DM は戻る");
    assert!(dm_deleted(dm_a_to_b).await, "削除済みユーザー B への DM は戻らない");
    assert!(dm_deleted(dm_b_to_a).await, "削除済みユーザー B からの DM も戻らない");
}

#[tokio::test]
#[ignore = "要 PostgreSQL(make test-db で実行)"]
async fn pg_users_停止済み一覧は人ごとに1行で最新世代を返し過去世代idでも停止解除できる() {
    let pool = connect_test_db().await;
    reset_admin_tables(&pool).await;
    let now = fixed_time();

    sqlx::query(
        "INSERT INTO google_accounts (google_sub, google_email, user_status, suspend_reason, suspended_at)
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
         VALUES ((SELECT google_account_id FROM google_accounts WHERE google_sub = 'sub-s1'), 1, 1, 'a024c0010', true, $1, true, $1) RETURNING user_id",
    )
    .bind(now - TimeDelta::days(5))
    .fetch_one(&pool)
    .await
    .expect("u1");
    let (u2,): (i64,) = sqlx::query_as(
        "INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at)
         VALUES ((SELECT google_account_id FROM google_accounts WHERE google_sub = 'sub-s1'), 2, 1, 'a024c0010', true, $1) RETURNING user_id",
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
        "SELECT user_status, suspend_reason, suspended_at FROM google_accounts WHERE google_sub = 'sub-s1'",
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
    use kamatta_backend::infra::dev_auth::DevIdTokenVerifier;

    let pool = connect_test_db().await;
    reset_admin_tables(&pool).await;
    let now = fixed_time();

    // ユーザー側が利用停止中(user_status = 2)の Googleアカウント と、未紐づけの利用中管理者
    sqlx::query(
        "INSERT INTO google_accounts (google_sub, google_email, user_status, suspend_reason, suspended_at)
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

    // 2. プロフィール画像アップロード(sd35-14〜17) → 更新(sd35-18〜25)
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/admin/profile/media/upload-url")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({ "content_type": "image/png", "size_bytes": 12 }).to_string(),
                ))
                .expect("req"),
        )
        .await
        .expect("res");
    assert_eq!(res.status(), StatusCode::OK);
    let issued: Value =
        serde_json::from_slice(&res.into_body().collect().await.expect("body").to_bytes())
            .expect("json");
    let upload_url = issued["upload_url"].as_str().expect("upload_url");
    let storage_path = issued["storage_path"].as_str().expect("storage_path");

    let put_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PUT)
                .uri(upload_url)
                .header(header::CONTENT_TYPE, "image/png")
                .body(Body::from(b"fake-png-12b".to_vec()))
                .expect("put"),
        )
        .await
        .expect("put res");
    assert_eq!(put_res.status(), StatusCode::OK);

    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri("/admin/profile")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(json!({ "image_url": storage_path }).to_string()))
                .expect("req"),
        )
        .await
        .expect("res");
    assert_eq!(res.status(), StatusCode::OK);
    let prof: Value =
        serde_json::from_slice(&res.into_body().collect().await.expect("body").to_bytes())
            .expect("json");
    assert_eq!(prof["image_storage_path"], storage_path);
    assert!(prof["image_url"].as_str().expect("signed url").starts_with("/dev/media/files/"));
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

#[tokio::test]
#[ignore = "要 PostgreSQL(make test-db で実行)"]
async fn 本物のdbで公開範囲の強制とコメント引き継ぎと共有とベル通知が仕様どおり動く() {
    let pool = connect_test_db().await;
    reset_all_user_tables(&pool).await;
    let now = fixed_time();

    // 学科 2 つ
    let (dept_it,): (i64,) = sqlx::query_as(
        "INSERT INTO departments (college, department_name) VALUES ('ITカレッジ', 'ITスペシャリスト科') RETURNING department_id",
    )
    .fetch_one(&pool)
    .await
    .expect("dept_it");
    let (dept_des,): (i64,) = sqlx::query_as(
        "INSERT INTO departments (college, department_name) VALUES ('デザインカレッジ', 'グラフィックデザイン科') RETURNING department_id",
    )
    .fetch_one(&pool)
    .await
    .expect("dept_des");

    // ユーザー 5 人:
    //  a: 学科 IT の学生(投稿者。学科 Design 限定で投稿する)
    //  b: 学科 Design の学生(範囲内。bell ON + 通知 ON → 通知を受ける、共有・コメントする)
    //  c: 学科 IT の学生(範囲外。b をフォローし a のベルも ON だが範囲外なのでどこにも出ない・通知も来ない)
    //  d: 教職員(すべて見られる、bell ON だが種別 5 をオフにしているので通知は来ない)
    //  e: 学科 Design の学生だが削除済み(bell ON でも通知は来ない)
    sqlx::query(
        "INSERT INTO google_accounts (google_sub, google_email)
         VALUES ('ga-a', 'a024c0001@g.neec.ac.jp'),
                ('ga-b', 'a024c0002@g.neec.ac.jp'),
                ('ga-c', 'a024c0003@g.neec.ac.jp'),
                ('ga-d', 'staff1@g.neec.ac.jp'),
                ('ga-e', 'a024c0005@g.neec.ac.jp')",
    )
    .execute(&pool)
    .await
    .expect("ga");

    let insert_user = |ga: &'static str, utype: i32, sn: Option<&'static str>, deleted: bool| {
        let pool = pool.clone();
        async move {
            let deleted_at = deleted.then_some(now);
            let (uid,): (i64,) = sqlx::query_as(
                "INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at, is_deleted, deleted_at)
                 VALUES ((SELECT google_account_id FROM google_accounts WHERE google_sub = $1), 1, $2, $3, true, $4, $5, $6) RETURNING user_id",
            )
            .bind(ga)
            .bind(utype)
            .bind(sn)
            .bind(now)
            .bind(deleted)
            .bind(deleted_at)
            .fetch_one(&pool)
            .await
            .expect("user");
            uid
        }
    };
    let ua = insert_user("ga-a", 1, Some("a024c0001"), false).await;
    let ub = insert_user("ga-b", 1, Some("a024c0002"), false).await;
    let uc = insert_user("ga-c", 1, Some("a024c0003"), false).await;
    let ud = insert_user("ga-d", 2, None, false).await;
    let ue = insert_user("ga-e", 1, Some("a024c0005"), true).await;

    sqlx::query(
        "INSERT INTO profiles (user_id, department_id, grade, display_name)
         VALUES ($1, $6, 2, '学生A'), ($2, $7, 1, '学生B'), ($3, $6, 2, '学生C'), ($4, NULL, NULL, '教職員D'), ($5, $7, 1, '削除済E')",
    )
    .bind(ua)
    .bind(ub)
    .bind(uc)
    .bind(ud)
    .bind(ue)
    .bind(dept_it)
    .bind(dept_des)
    .execute(&pool)
    .await
    .expect("profiles");

    // c は b をフォロー。b・c・d・e は a のベルをオン。d は種別 5(新しい投稿)だけオフ
    sqlx::query("INSERT INTO follows (followee_id, follower_id, followed_at) VALUES ($1, $2, $3)")
        .bind(ub)
        .bind(uc)
        .bind(now)
        .execute(&pool)
        .await
        .expect("follow");
    sqlx::query(
        "INSERT INTO user_notification_settings (target_user_id, setter_id, created_at)
         VALUES ($1, $2, $6), ($1, $3, $6), ($1, $4, $6), ($1, $5, $6)",
    )
    .bind(ua)
    .bind(ub)
    .bind(uc)
    .bind(ud)
    .bind(ue)
    .bind(now)
    .execute(&pool)
    .await
    .expect("bell");
    sqlx::query(
        "INSERT INTO notification_type_settings (user_id, notification_kind) VALUES ($1, 5)",
    )
    .bind(ud)
    .execute(&pool)
    .await
    .expect("disable kind 5");

    // トークン発行
    let token_repo = PgAutoLoginTokenRepo::new(pool.clone());
    let hasher = Sha256TokenHasher;
    let make_token = |ch: &str, uid: i64| {
        let raw = ch.repeat(64);
        let h = hasher.hash(&raw);
        let tok = AutoLoginToken::issue(h, Principal::User(UserId(uid)), now);
        (raw, tok)
    };
    let (tok_a, t_a) = make_token("a", ua);
    let (tok_b, t_b) = make_token("b", ub);
    let (tok_c, t_c) = make_token("c", uc);
    let (tok_d, t_d) = make_token("d", ud);
    for t in [t_a, t_b, t_c, t_d] {
        token_repo.insert(&t).await.expect("insert tok");
    }

    let verifier = Arc::new(StubVerifier(IdentityClaims {
        sub: "unused".into(),
        email: "unused@g.neec.ac.jp".into(),
        email_verified: true,
        hd: Some("g.neec.ac.jp".into()),
        name: None,
    }));
    let state = build_app_state(pool.clone(), verifier, Arc::new(FixedClock(now)), "g.neec.ac.jp");
    let app = app_router(state);

    let req_json = |app: axum::Router, m: Method, uri: String, tok: String, body: Option<Value>| async move {
        let mut b = Request::builder()
            .method(m)
            .uri(&uri)
            .header(header::AUTHORIZATION, format!("Bearer {tok}"));
        let req = if let Some(v) = body {
            b = b.header(header::CONTENT_TYPE, "application/json");
            b.body(Body::from(v.to_string())).expect("req")
        } else {
            b.body(Body::empty()).expect("req")
        };
        let res = app.oneshot(req).await.expect("res");
        let status = res.status();
        let bytes = res.into_body().collect().await.expect("body").to_bytes();
        let json: Value = serde_json::from_slice(&bytes).unwrap_or_else(|_| json!({}));
        (status, json)
    };

    // 1. 学生A(IT科)がデザイン科限定で投稿作成 → 本人(IT科)でも見られる
    let (st, created) = req_json(
        app.clone(),
        Method::POST,
        "/posts".into(),
        tok_a.clone(),
        Some(json!({
            "body": "デザイン科の皆さんへ",
            "visibility": "selected_departments",
            "department_ids": [dept_des]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let post_id = created["post_id"].as_i64().expect("post_id");

    // ベル通知(種別 5): 範囲内かつ利用中かつオンの学生B だけに届く(範囲外 C・種別5オフ D・削除済 E には作られない)
    let bell_notifs: Vec<(i64, i32)> = sqlx::query_as(
        "SELECT to_user_id, notification_kind FROM notifications WHERE post_id = $1 ORDER BY to_user_id",
    )
    .bind(post_id)
    .fetch_all(&pool)
    .await
    .expect("notifs");
    assert_eq!(bell_notifs, vec![(ub, 5)]);

    // 2. 学生B(デザイン科)が投稿を共有し、コメントを付ける
    let (st, _) =
        req_json(app.clone(), Method::POST, format!("/posts/{post_id}/share"), tok_b.clone(), None)
            .await;
    assert_eq!(st, StatusCode::OK);

    let (st, comment) = req_json(
        app.clone(),
        Method::POST,
        format!("/posts/{post_id}/comments"),
        tok_b.clone(),
        Some(json!({ "body": "見ました!" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let comment_id = comment["post_id"].as_i64().expect("comment_id");
    assert_eq!(comment["visibility"], "selected_departments");
    assert_eq!(comment["visibility_department_ids"], json!([dept_des]));

    // 3. 学生A(IT科・親投稿者)は、デザイン科に属していなくても自分の投稿へのコメントを見られ、返信通知(種別 3)も届く
    let (st, detail_a) =
        req_json(app.clone(), Method::GET, format!("/posts/{post_id}"), tok_a.clone(), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(detail_a["comments"].as_array().expect("comments").len(), 1);
    assert_eq!(detail_a["comments"][0]["post_id"], comment_id);

    let reply_notifs: Vec<(i64, i32)> = sqlx::query_as(
        "SELECT to_user_id, notification_kind FROM notifications WHERE post_id = $1",
    )
    .bind(comment_id)
    .fetch_all(&pool)
    .await
    .expect("reply notifs");
    assert_eq!(reply_notifs, vec![(ua, 3)]);

    // 4. 学生C(IT科・範囲外)は B をフォローしていて B が共有していても、全体・フォロー中・件数すべて 0、詳細・コメント・リアクションは 404
    let (st, tl_c) = req_json(app.clone(), Method::GET, "/posts".into(), tok_c.clone(), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(tl_c["posts"], json!([]));

    let (st, ftl_c) =
        req_json(app.clone(), Method::GET, "/posts/following".into(), tok_c.clone(), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(ftl_c["posts"], json!([]));

    let (st, cnt_c) = req_json(
        app.clone(),
        Method::GET,
        "/posts/count?tab=following".into(),
        tok_c.clone(),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(cnt_c["count"], 0);

    for uri in [format!("/posts/{post_id}"), format!("/posts/{comment_id}")] {
        let (st, _) = req_json(app.clone(), Method::GET, uri, tok_c.clone(), None).await;
        assert_eq!(st, StatusCode::NOT_FOUND);
    }
    let (st, _) =
        req_json(app.clone(), Method::POST, format!("/posts/{post_id}/like"), tok_c.clone(), None)
            .await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    // 5. 教職員Dはすべて見られる
    let (st, detail_d) =
        req_json(app.clone(), Method::GET, format!("/posts/{post_id}"), tok_d.clone(), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(detail_d["comments"].as_array().expect("comments").len(), 1);
}

#[tokio::test]
#[ignore = "要 PostgreSQL(make test-db で実行)"]
async fn 本物のdbで下書き公開と編集済み表示とリアクション件数増減と論理削除が動く() {
    let pool = connect_test_db().await;
    reset_all_user_tables(&pool).await;
    let now = fixed_time();

    let (dept1,): (i64,) = sqlx::query_as(
        "INSERT INTO departments (college, department_name) VALUES ('ITカレッジ', 'AIシステム科') RETURNING department_id",
    )
    .fetch_one(&pool)
    .await
    .expect("dept1");

    sqlx::query(
        "INSERT INTO google_accounts (google_sub, google_email)
         VALUES ('ga-p1', 'a024c0010@g.neec.ac.jp'), ('ga-p2', 'a024c0011@g.neec.ac.jp')",
    )
    .execute(&pool)
    .await
    .expect("ga");
    let (u1,): (i64,) = sqlx::query_as(
        "INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at)
         VALUES ((SELECT google_account_id FROM google_accounts WHERE google_sub = 'ga-p1'), 1, 1, 'a024c0010', true, $1) RETURNING user_id",
    )
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("u1");
    let (u2,): (i64,) = sqlx::query_as(
        "INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at)
         VALUES ((SELECT google_account_id FROM google_accounts WHERE google_sub = 'ga-p2'), 1, 1, 'a024c0011', true, $1) RETURNING user_id",
    )
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("u2");
    let (admin_id,): (i64,) = sqlx::query_as(
        "INSERT INTO admins (admin_email, admin_name, admin_status, created_at)
         VALUES ('dev-admin@g.neec.ac.jp', '管理者', 1, $1) RETURNING admin_id",
    )
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("admin");

    sqlx::query(
        "INSERT INTO profiles (user_id, department_id, grade, display_name)
         VALUES ($1, $3, 3, '投稿者1'), ($2, $3, 1, '閲覧者2')",
    )
    .bind(u1)
    .bind(u2)
    .bind(dept1)
    .execute(&pool)
    .await
    .expect("profiles");

    // u2 → u1 の未読 DM を 1 通用意(sd03-6〜9 の has_unread_dm 確認用)
    let (room_id,): (i64,) = sqlx::query_as(
        "INSERT INTO direct_message_rooms (member1_id, member2_id, created_at)
         VALUES ($1, $2, $3) RETURNING direct_message_room_id",
    )
    .bind(u1.min(u2))
    .bind(u1.max(u2))
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("room");
    sqlx::query(
        "INSERT INTO direct_messages (direct_message_room_id, sender_id, message_body, sent_at, is_read)
         VALUES ($1, $2, '未読メッセージ', $3, false)",
    )
    .bind(room_id)
    .bind(u2)
    .bind(now)
    .execute(&pool)
    .await
    .expect("dm");

    let token_repo = PgAutoLoginTokenRepo::new(pool.clone());
    let hasher = Sha256TokenHasher;
    let tok1 = "1".repeat(64);
    let tok2 = "2".repeat(64);
    let tok_adm = "f".repeat(64);
    for (raw, principal) in [
        (&tok1, Principal::User(UserId(u1))),
        (&tok2, Principal::User(UserId(u2))),
        (&tok_adm, Principal::Admin(AdminId(admin_id))),
    ] {
        let h = hasher.hash(raw);
        token_repo.insert(&AutoLoginToken::issue(h, principal, now)).await.expect("tok");
    }

    let verifier = Arc::new(StubVerifier(IdentityClaims {
        sub: "unused".into(),
        email: "unused@g.neec.ac.jp".into(),
        email_verified: true,
        hd: Some("g.neec.ac.jp".into()),
        name: None,
    }));
    let app = app_router(build_app_state(
        pool.clone(),
        verifier,
        Arc::new(FixedClock(now)),
        "g.neec.ac.jp",
    ));

    let call = |m: Method, uri: String, tok: String, body: Option<Value>| {
        let app = app.clone();
        async move {
            let mut b = Request::builder()
                .method(m)
                .uri(&uri)
                .header(header::AUTHORIZATION, format!("Bearer {tok}"));
            let req = if let Some(v) = body {
                b = b.header(header::CONTENT_TYPE, "application/json");
                b.body(Body::from(v.to_string())).expect("req")
            } else {
                b.body(Body::empty()).expect("req")
            };
            let res = app.oneshot(req).await.expect("res");
            let status = res.status();
            let bytes = res.into_body().collect().await.expect("body").to_bytes();
            let json: Value = serde_json::from_slice(&bytes).unwrap_or_else(|_| json!({}));
            (status, json)
        }
    };

    // 1. 下書き保存(公開範囲・学科・アンケート付き) → 一覧確認 → 公開(updated_at は NULL のまま)
    let (st, draft) = call(
        Method::POST,
        "/posts/drafts".into(),
        tok1.clone(),
        Some(json!({
            "body": "下書き本文",
            "visibility": "selected_departments",
            "department_ids": [dept1],
            "place": "中庭",
            "poll_options": ["はい", "いいえ"]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let post_id = draft["post_id"].as_i64().expect("post_id");

    let (st, drafts) = call(Method::GET, "/posts/drafts".into(), tok1.clone(), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(drafts["drafts"][0]["visibility_department_ids"], json!([dept1]));
    assert_eq!(drafts["drafts"][0]["poll_options"], json!(["はい", "いいえ"]));

    let (st, published) = call(
        Method::POST,
        "/posts".into(),
        tok1.clone(),
        Some(json!({
            "draft_id": post_id,
            "body": "公開した本文",
            "visibility": "whole_campus",
            "department_ids": [],
            "place": "中庭",
            "poll_options": ["賛成", "反対", "どちらでも"]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    assert_eq!(published["is_edited"], false);
    assert!(published["updated_at"].is_null());

    // 2. タイムラインの未読 DM フラグと学年絞り込み(sd03・sd10)
    let (st, tl1) =
        call(Method::GET, format!("/posts?department_id={dept1}&grade=3"), tok1.clone(), None)
            .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(tl1["has_unread_dm"], true);
    assert_eq!(tl1["posts"].as_array().expect("posts").len(), 1);

    let (st, cnt_g1) = call(Method::GET, "/posts/count?grade=1".into(), tok1.clone(), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(cnt_g1["count"], 0);

    // 3. いいね・取り消し(物理削除 + like_count ± 1)・共有・投票(1 人 1 票)
    let (st, l1) = call(Method::POST, format!("/posts/{post_id}/like"), tok2.clone(), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(l1, json!({ "post_id": post_id, "liked": true, "like_count": 1 }));

    let (st, l2) = call(Method::POST, format!("/posts/{post_id}/like"), tok2.clone(), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(l2, json!({ "post_id": post_id, "liked": false, "like_count": 0 }));
    let (like_rows,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM post_likes WHERE post_id = $1")
        .bind(post_id)
        .fetch_one(&pool)
        .await
        .expect("like rows");
    assert_eq!(like_rows, 0, "いいね取り消しは物理削除(ADR-0009)");

    // 再度いいねと共有を付けておき、削除時の論理削除を確認する
    let _ = call(Method::POST, format!("/posts/{post_id}/like"), tok2.clone(), None).await;
    let _ = call(Method::POST, format!("/posts/{post_id}/share"), tok2.clone(), None).await;
    let (st, v1) = call(
        Method::POST,
        format!("/posts/{post_id}/poll/vote"),
        tok2.clone(),
        Some(json!({ "sort_order": 2 })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(v1["already_voted"], false);
    assert_eq!(v1["poll"]["my_vote"], 2);
    assert_eq!(v1["poll"]["total_votes"], 1);

    let (st, v2) = call(
        Method::POST,
        format!("/posts/{post_id}/poll/vote"),
        tok2.clone(),
        Some(json!({ "sort_order": 1 })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(v2["already_voted"], true);
    assert_eq!(v2["poll"]["my_vote"], 2);

    // 4. 更新日時が入ると「編集済み」(is_edited = true)として返る(product-specs/投稿とDM.md)
    sqlx::query("UPDATE posts SET updated_at = $2 WHERE post_id = $1")
        .bind(post_id)
        .bind(now + TimeDelta::minutes(10))
        .execute(&pool)
        .await
        .expect("mark edited");
    let (st, detail) = call(Method::GET, format!("/posts/{post_id}"), tok2.clone(), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(detail["post"]["is_edited"], true);

    // 5. コメントを 1 件追加してから管理者による論理削除(sd41)を実行
    let (st, _) = call(
        Method::POST,
        format!("/posts/{post_id}/comments"),
        tok2.clone(),
        Some(json!({ "body": "コメント" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);

    let (st, del) = call(Method::DELETE, format!("/posts/{post_id}"), tok_adm.clone(), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(del["status"], "deleted");

    // 投稿・コメント・いいね・共有が論理削除され、件数は 0 になり、管理者操作ログ(種別 10)が残る
    let (p_del, p_likes, p_shares): (bool, i32, i32) =
        sqlx::query_as("SELECT is_deleted, like_count, share_count FROM posts WHERE post_id = $1")
            .bind(post_id)
            .fetch_one(&pool)
            .await
            .expect("post row");
    assert_eq!((p_del, p_likes, p_shares), (true, 0, 0));

    let (active_comments,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM posts WHERE reply_to_id = $1 AND is_deleted = false")
            .bind(post_id)
            .fetch_one(&pool)
            .await
            .expect("cmt");
    assert_eq!(active_comments, 0);

    let (active_likes,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM post_likes WHERE post_id = $1 AND is_deleted = false")
            .bind(post_id)
            .fetch_one(&pool)
            .await
            .expect("likes");
    assert_eq!(active_likes, 0);

    let (active_shares,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM post_shares WHERE post_id = $1 AND is_deleted = false",
    )
    .bind(post_id)
    .fetch_one(&pool)
    .await
    .expect("shares");
    assert_eq!(active_shares, 0);

    let admin_log: (i32, i64) = sqlx::query_as(
        "SELECT operation, target_id FROM admin_operation_logs ORDER BY log_id DESC LIMIT 1",
    )
    .fetch_one(&pool)
    .await
    .expect("admin log");
    assert_eq!(admin_log, (10, post_id));
}

/// 自分以外で行ロック待ちになっている接続が `n` 本になるまで待つ(同時実行の順番をテストで固定するため)。
async fn wait_for_lock_waiters(pool: &PgPool, n: i64) {
    for _ in 0..500 {
        let (waiting,): (i64,) = sqlx::query_as(
            "SELECT count(*) FROM pg_stat_activity
              WHERE datname = current_database() AND wait_event_type = 'Lock'",
        )
        .fetch_one(pool)
        .await
        .expect("pg_stat_activity");
        if waiting >= n {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    panic!("ロック待ちが {n} 本にならなかった");
}

#[tokio::test]
#[ignore = "要 PostgreSQL(make test-db で実行)"]
async fn pg_posts_同じ人のいいねと共有が同時に2回来ても件数は1だけ増える() {
    use kamatta_backend::domain::post::{PostId, PostRepo};
    use kamatta_backend::infra::pg_posts::PgPostRepo;

    let pool = connect_test_db().await;
    reset_all_user_tables(&pool).await;
    let now = fixed_time();

    sqlx::query(
        "INSERT INTO google_accounts (google_sub, google_email)
         VALUES ('ga-r1', 'a024c0020@g.neec.ac.jp'), ('ga-r2', 'a024c0021@g.neec.ac.jp')",
    )
    .execute(&pool)
    .await
    .expect("ga");
    let (author,): (i64,) = sqlx::query_as(
        "INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at)
         VALUES ((SELECT google_account_id FROM google_accounts WHERE google_sub = 'ga-r1'), 1, 1, 'a024c0020', true, $1) RETURNING user_id",
    )
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("author");
    let (reactor,): (i64,) = sqlx::query_as(
        "INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at)
         VALUES ((SELECT google_account_id FROM google_accounts WHERE google_sub = 'ga-r2'), 1, 1, 'a024c0021', true, $1) RETURNING user_id",
    )
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("reactor");
    let (post_id,): (i64,) = sqlx::query_as(
        "INSERT INTO posts (author_id, post_body, posted_at, visibility, is_draft, is_pinned)
         VALUES ($1, '連打される投稿', $2, 1, false, false) RETURNING post_id",
    )
    .bind(author)
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("post");

    let repo = Arc::new(PgPostRepo::new(pool.clone()));
    for kind in ["like", "share"] {
        // 投稿の行をロックしておき、1 本目を「行を入れた後・件数を足す前」で止める。
        // 2 本目はまだ見えない 1 本目の行を DELETE できず(0 行)、INSERT の衝突で 1 本目を待つ
        let mut blocker = pool.begin().await.expect("begin");
        sqlx::query("SELECT 1 FROM posts WHERE post_id = $1 FOR UPDATE")
            .bind(post_id)
            .execute(&mut *blocker)
            .await
            .expect("lock post");

        let spawn_toggle = |repo: Arc<PgPostRepo>| {
            tokio::spawn(async move {
                if kind == "like" {
                    repo.toggle_like(UserId(reactor), PostId(post_id), now)
                        .await
                        .map(|o| (o.liked, o.like_count))
                } else {
                    repo.toggle_share(UserId(reactor), PostId(post_id), now)
                        .await
                        .map(|o| (o.shared, o.share_count))
                }
            })
        };
        let first = spawn_toggle(repo.clone());
        wait_for_lock_waiters(&pool, 1).await;
        let second = spawn_toggle(repo.clone());
        wait_for_lock_waiters(&pool, 2).await;
        blocker.rollback().await.expect("unlock");

        let r1 = first.await.expect("join 1").expect("toggle 1");
        let r2 = second.await.expect("join 2").expect("toggle 2");
        assert_eq!((r1, r2), ((true, 1), (true, 1)), "{kind}: 2 回目は件数を足さない");

        let (like_count, share_count): (i32, i32) =
            sqlx::query_as("SELECT like_count, share_count FROM posts WHERE post_id = $1")
                .bind(post_id)
                .fetch_one(&pool)
                .await
                .expect("counts");
        let rows: (i64,) = sqlx::query_as(if kind == "like" {
            "SELECT count(*) FROM post_likes WHERE post_id = $1 AND is_deleted = false"
        } else {
            "SELECT count(*) FROM post_shares WHERE post_id = $1 AND is_deleted = false"
        })
        .bind(post_id)
        .fetch_one(&pool)
        .await
        .expect("rows");
        assert_eq!(rows.0, 1);
        if kind == "like" {
            assert_eq!((like_count, share_count), (1, 0));
        } else {
            assert_eq!((like_count, share_count), (1, 1));
        }
    }
}

async fn reset_facility_tables(pool: &PgPool) {
    sqlx::query(
        "TRUNCATE TABLE congestion_statuses, facility_use_plans, event_visibility_targets, events,
                        facilities, floors, buildings, profiles, departments,
                        admin_operation_logs, user_operation_logs, auto_login_tokens,
                        admins, users, google_accounts
         RESTART IDENTITY CASCADE",
    )
    .execute(pool)
    .await
    .expect("truncate facilities");
}

#[tokio::test]
#[ignore = "要 PostgreSQL(make test-db で実行)"]
async fn pg_facilities_系リポジトリが混雑度15分集計と選び直しとイベント公開範囲を正しく扱う() {
    let pool = connect_test_db().await;
    reset_facility_tables(&pool).await;
    let now = Utc.with_ymd_and_hms(2026, 12, 17, 3, 0, 0).single().expect("valid"); // JST 12:00

    // 所属学科とユーザー 2 名
    let (dept_it,): (i64,) = sqlx::query_as(
        "INSERT INTO departments (college, department_name) VALUES ('ITカレッジ', 'ITスペシャリスト科') RETURNING department_id",
    )
    .fetch_one(&pool)
    .await
    .expect("dept_it");
    let (dept_design,): (i64,) = sqlx::query_as(
        "INSERT INTO departments (college, department_name) VALUES ('デザインカレッジ', 'デザイン科') RETURNING department_id",
    )
    .fetch_one(&pool)
    .await
    .expect("dept_design");

    sqlx::query(
        "INSERT INTO google_accounts (google_sub, google_email, user_status)
         VALUES ('sub-f1', 'a024c0001@g.neec.ac.jp', 1),
                ('sub-f2', 'a024c0002@g.neec.ac.jp', 1)",
    )
    .execute(&pool)
    .await
    .expect("gacc");
    let (u1,): (i64,) = sqlx::query_as(
        "INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at)
         VALUES ((SELECT google_account_id FROM google_accounts WHERE google_sub = 'sub-f1'), 1, 1, 'a024c0001', true, $1) RETURNING user_id",
    )
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("u1");
    let (u2,): (i64,) = sqlx::query_as(
        "INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at)
         VALUES ((SELECT google_account_id FROM google_accounts WHERE google_sub = 'sub-f2'), 1, 1, 'a024c0002', true, $1) RETURNING user_id",
    )
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("u2");
    sqlx::query(
        "INSERT INTO profiles (user_id, department_id, display_name)
         VALUES ($1, $2, 'IT学生'), ($3, $4, 'デザイン学生')",
    )
    .bind(u1)
    .bind(dept_it)
    .bind(u2)
    .bind(dept_design)
    .execute(&pool)
    .await
    .expect("profiles");

    // 建物・階・施設(共有施設・部屋・屋外)
    let (b1,): (i64,) = sqlx::query_as(
        "INSERT INTO buildings (building_name, map_position) VALUES ('3号館', 'x:65,y:55') RETURNING building_id",
    )
    .fetch_one(&pool)
    .await
    .expect("b1");
    sqlx::query("INSERT INTO floors (building_id, floor_number) VALUES ($1, 3), ($1, 4)")
        .bind(b1)
        .execute(&pool)
        .await
        .expect("floors");
    let (f_shared,): (i64,) = sqlx::query_as(
        "INSERT INTO facilities (building_id, floor_number, facility_name, facility_kind)
         VALUES ($1, 4, '図書館', 2) RETURNING facility_id",
    )
    .bind(b1)
    .fetch_one(&pool)
    .await
    .expect("f_shared");
    let (f_room,): (i64,) = sqlx::query_as(
        "INSERT INTO facilities (building_id, floor_number, facility_name, facility_kind)
         VALUES ($1, 3, '305', 1) RETURNING facility_id",
    )
    .bind(b1)
    .fetch_one(&pool)
    .await
    .expect("f_room");
    let (f_outdoor,): (i64,) = sqlx::query_as(
        "INSERT INTO facilities (building_id, floor_number, facility_name, facility_kind)
         VALUES (NULL, NULL, '中央広場', 1) RETURNING facility_id",
    )
    .fetch_one(&pool)
    .await
    .expect("f_outdoor");

    let fac_repo = PgFacilityRepo::new(pool.clone());
    assert_eq!(fac_repo.list_buildings().await.expect("b").len(), 1);
    assert_eq!(fac_repo.list_floors(BuildingId(b1)).await.expect("fl"), vec![3, 4]);
    assert_eq!(fac_repo.list_shared_facilities(BuildingId(b1)).await.expect("sh").len(), 1);
    assert_eq!(
        fac_repo.list_floor_use_plan_facilities(BuildingId(b1), 3).await.expect("rm").len(),
        1
    );
    assert_eq!(fac_repo.list_outdoor_facilities().await.expect("out").len(), 1);

    // 混雑度: upsert → 15分集計 → soft_delete → ADR-0043 選び直しで削除フラグ解除
    let cong_repo = PgCongestionStatusRepo::new(pool.clone());
    cong_repo
        .upsert(
            FacilityId(f_shared),
            UserId(u1),
            CongestionLevel::Crowded,
            now - TimeDelta::minutes(5),
        )
        .await
        .expect("upsert u1");
    cong_repo
        .upsert(
            FacilityId(f_shared),
            UserId(u2),
            CongestionLevel::Empty,
            now - TimeDelta::minutes(20),
        )
        .await
        .expect("upsert u2 old");

    let agg = cong_repo
        .aggregate_recent(&[FacilityId(f_shared)], Some(UserId(u1)), now - TimeDelta::minutes(15))
        .await
        .expect("agg");
    assert_eq!(agg[0].current_level, Some(3));
    assert_eq!(agg[0].total_votes, 1);
    assert_eq!(agg[0].my_level, Some(3));

    assert!(
        cong_repo.soft_delete(FacilityId(f_shared), UserId(u1), now).await.expect("soft_delete")
    );
    let agg_after_del = cong_repo
        .aggregate_recent(&[FacilityId(f_shared)], Some(UserId(u1)), now - TimeDelta::minutes(15))
        .await
        .expect("agg after del");
    assert_eq!(agg_after_del[0].current_level, None);
    assert_eq!(agg_after_del[0].my_level, None);

    // 本人が選び直すと削除フラグが外れて復活(ADR-0043)
    cong_repo
        .upsert(FacilityId(f_shared), UserId(u1), CongestionLevel::Empty, now)
        .await
        .expect("re-select");
    let agg_reselected = cong_repo
        .aggregate_recent(&[FacilityId(f_shared)], Some(UserId(u1)), now - TimeDelta::minutes(15))
        .await
        .expect("agg reselected");
    assert_eq!(agg_reselected[0].current_level, Some(1));
    assert_eq!(agg_reselected[0].my_level, Some(1));
    assert_eq!(
        cong_repo
            .list_recent_by_building(BuildingId(b1), now - TimeDelta::minutes(15))
            .await
            .expect("list")
            .len(),
        1
    );

    // 施設利用予定: 屋内(直近1h内・2h前)・屋外
    let plan_repo = PgFacilityUsePlanRepo::new(pool.clone());
    let p_new = NewFacilityUsePlan::new(
        UserId(u1),
        FacilityId(f_room),
        now + TimeDelta::hours(1),
        now + TimeDelta::hours(2),
        "勉強会",
    )
    .expect("plan");
    let created = plan_repo.create(&p_new, now - TimeDelta::minutes(10)).await.expect("create");
    let p_old = NewFacilityUsePlan::new(
        UserId(u2),
        FacilityId(f_room),
        now + TimeDelta::hours(3),
        now + TimeDelta::hours(4),
        "2時間前の投稿",
    )
    .expect("plan old");
    let _ = plan_repo.create(&p_old, now - TimeDelta::hours(2)).await.expect("create old");
    let p_out = NewFacilityUsePlan::new(
        UserId(u1),
        FacilityId(f_outdoor),
        now + TimeDelta::hours(1),
        now + TimeDelta::hours(2),
        "広場ミーティング",
    )
    .expect("plan out");
    let _ = plan_repo.create(&p_out, now).await.expect("create out");

    assert_eq!(
        plan_repo.list_by_floor(BuildingId(b1), 3, UserId(u1)).await.expect("floor").len(),
        2
    );
    assert_eq!(plan_repo.list_outdoor(UserId(u1)).await.expect("outdoor").len(), 1);
    assert_eq!(
        plan_repo
            .count_recent_by_building(BuildingId(b1), now - TimeDelta::hours(1))
            .await
            .expect("count"),
        1
    );
    assert!(plan_repo.soft_delete(created.use_plan_id, now).await.expect("soft_delete plan"));
    assert_eq!(
        plan_repo
            .count_recent_by_building(BuildingId(b1), now - TimeDelta::hours(1))
            .await
            .expect("count after del"),
        0
    );
    assert!(
        plan_repo
            .find_active(FacilityUsePlanId(created.use_plan_id.0))
            .await
            .expect("find")
            .is_none()
    );

    // イベント読み取り: 公開範囲・学外除外・中止イベントの当日/翌日境界
    // 1. 学内・全体公開・開催予定(見える)
    sqlx::query(
        "INSERT INTO events (organizer_id, facility_id, event_title, organizer_display_name, starts_at, ends_at, venue_type, visibility, has_capacity, event_status, posted_at)
         VALUES ($1, $2, '全体イベント', 'IT学生', $3, $4, 1, 1, false, 1, $5)",
    )
    .bind(u1)
    .bind(f_room)
    .bind(now + TimeDelta::hours(1))
    .bind(now + TimeDelta::hours(2))
    .bind(now)
    .execute(&pool)
    .await
    .expect("ev public");

    // 2. 学内・IT学科限定・開催予定(u1 には見える、u2 には見えない)
    let (ev_dept,): (i64,) = sqlx::query_as(
        "INSERT INTO events (organizer_id, facility_id, event_title, organizer_display_name, starts_at, ends_at, venue_type, visibility, has_capacity, event_status, posted_at)
         VALUES ($1, $2, 'IT科限定イベント', 'IT学生', $3, $4, 1, 2, false, 1, $5) RETURNING event_id",
    )
    .bind(u1)
    .bind(f_room)
    .bind(now + TimeDelta::hours(2))
    .bind(now + TimeDelta::hours(3))
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("ev dept");
    sqlx::query("INSERT INTO event_visibility_targets (event_id, department_id) VALUES ($1, $2)")
        .bind(ev_dept)
        .bind(dept_it)
        .execute(&pool)
        .await
        .expect("evt target");

    // 3. 中止・当日開催(見える) と 中止・昨日開催(見えない)
    sqlx::query(
        "INSERT INTO events (organizer_id, facility_id, event_title, organizer_display_name, starts_at, ends_at, venue_type, visibility, has_capacity, event_status, cancel_reason, canceled_at, posted_at)
         VALUES ($1, $2, '当日中止イベント', 'IT学生', $3, $4, 1, 1, false, 2, '雨天', $5, $5),
                ($1, $2, '昨日中止イベント', 'IT学生', $6, $7, 1, 1, false, 2, '雨天', $5, $5)",
    )
    .bind(u1)
    .bind(f_room)
    .bind(now + TimeDelta::hours(4))
    .bind(now + TimeDelta::hours(5))
    .bind(now)
    .bind(now - TimeDelta::days(1))
    .bind(now - TimeDelta::days(1) + TimeDelta::hours(1))
    .execute(&pool)
    .await
    .expect("ev canceled");

    // 4. 屋外イベント(屋外一覧に見える)
    sqlx::query(
        "INSERT INTO events (organizer_id, facility_id, event_title, organizer_display_name, starts_at, ends_at, venue_type, visibility, has_capacity, event_status, posted_at)
         VALUES ($1, $2, '屋外イベント', 'IT学生', $3, $4, 1, 1, false, 1, $5)",
    )
    .bind(u1)
    .bind(f_outdoor)
    .bind(now + TimeDelta::hours(1))
    .bind(now + TimeDelta::hours(2))
    .bind(now)
    .execute(&pool)
    .await
    .expect("ev outdoor");

    let ev_repo = PgEventRepo::new(pool.clone());
    let u1_events =
        ev_repo.list_visible_by_floor(BuildingId(b1), 3, UserId(u1), now).await.expect("u1 events");
    assert_eq!(u1_events.len(), 3); // 全体 + IT科限定 + 当日中止 (昨日中止は除外)
    assert!(u1_events.iter().all(|e| e.is_mine));

    let u2_events =
        ev_repo.list_visible_by_floor(BuildingId(b1), 3, UserId(u2), now).await.expect("u2 events");
    assert_eq!(u2_events.len(), 2); // 全体 + 当日中止 (IT科限定と昨日中止は除外)
    assert!(u2_events.iter().all(|e| !e.is_mine));

    let outdoor_events = ev_repo.list_visible_outdoor(UserId(u2), now).await.expect("outdoor ev");
    assert_eq!(outdoor_events.len(), 1);
    assert_eq!(outdoor_events[0].event_title, "屋外イベント");
}

#[tokio::test]
#[ignore = "要 PostgreSQL(make test-db で実行)"]
async fn 実db経由でsd13_sd14_sd37のルータが一貫して動く() {
    let pool = connect_test_db().await;
    reset_facility_tables(&pool).await;
    let now = fixed_time();

    // ユーザー・管理者・トークンと建物/施設を投入
    sqlx::query(
        "INSERT INTO google_accounts (google_sub, google_email, user_status)
         VALUES ('sub-e2e-u', 'a024c0100@g.neec.ac.jp', 1),
                ('sub-e2e-a', 'dev-admin@g.neec.ac.jp', 1)",
    )
    .execute(&pool)
    .await
    .expect("gacc");
    let (uid,): (i64,) = sqlx::query_as(
        "INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at)
         VALUES ((SELECT google_account_id FROM google_accounts WHERE google_sub = 'sub-e2e-u'), 1, 1, 'a024c0100', true, $1) RETURNING user_id",
    )
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("uid");
    sqlx::query("INSERT INTO profiles (user_id, display_name) VALUES ($1, '学生E2E')")
        .bind(uid)
        .execute(&pool)
        .await
        .expect("profile");
    let (aid,): (i64,) = sqlx::query_as(
        "INSERT INTO admins (google_account_id, admin_email, admin_name, admin_status, created_at)
         VALUES ((SELECT google_account_id FROM google_accounts WHERE google_sub = 'sub-e2e-a'), 'dev-admin@g.neec.ac.jp', '管理者E2E', 1, $1) RETURNING admin_id",
    )
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("aid");

    let hasher = Sha256TokenHasher;
    let token_repo = PgAutoLoginTokenRepo::new(pool.clone());
    let u_tok = "1".repeat(64);
    let a_tok = "2".repeat(64);
    token_repo
        .insert(&AutoLoginToken::issue(hasher.hash(&u_tok), Principal::User(UserId(uid)), now))
        .await
        .expect("u_tok");
    token_repo
        .insert(&AutoLoginToken::issue(hasher.hash(&a_tok), Principal::Admin(AdminId(aid)), now))
        .await
        .expect("a_tok");

    let (bid,): (i64,) = sqlx::query_as(
        "INSERT INTO buildings (building_name, map_position) VALUES ('3号館', 'x:65,y:55') RETURNING building_id",
    )
    .fetch_one(&pool)
    .await
    .expect("bid");
    sqlx::query("INSERT INTO floors (building_id, floor_number) VALUES ($1, 3), ($1, 4)")
        .bind(bid)
        .execute(&pool)
        .await
        .expect("floors");
    let (shared_id,): (i64,) = sqlx::query_as(
        "INSERT INTO facilities (building_id, floor_number, facility_name, facility_kind)
         VALUES ($1, 4, '図書館', 2) RETURNING facility_id",
    )
    .bind(bid)
    .fetch_one(&pool)
    .await
    .expect("shared");
    let (room_id,): (i64,) = sqlx::query_as(
        "INSERT INTO facilities (building_id, floor_number, facility_name, facility_kind)
         VALUES ($1, 3, '305', 1) RETURNING facility_id",
    )
    .bind(bid)
    .fetch_one(&pool)
    .await
    .expect("room");

    let verifier = Arc::new(StubVerifier(IdentityClaims {
        sub: "unused".into(),
        email: "unused@g.neec.ac.jp".into(),
        email_verified: true,
        hd: Some("g.neec.ac.jp".into()),
        name: None,
    }));
    let state = build_app_state(pool.clone(), verifier, Arc::new(FixedClock(now)), "g.neec.ac.jp");
    let app = app_router(state);

    // 1. 学生: 混雑度選択 → 200
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PUT)
                .uri(format!("/facilities/{shared_id}/congestion"))
                .header(header::AUTHORIZATION, format!("Bearer {u_tok}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(json!({ "level": 3 }).to_string()))
                .expect("req"),
        )
        .await
        .expect("res");
    assert_eq!(res.status(), StatusCode::OK);

    // 2. 学生: 施設利用予定投稿 → 201
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/facilities/use-plans")
                .header(header::AUTHORIZATION, format!("Bearer {u_tok}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "facility_id": room_id,
                        "starts_at": "2026-12-17T11:00:00Z",
                        "ends_at": "2026-12-17T13:00:00Z",
                        "comment": "実DB勉強会"
                    })
                    .to_string(),
                ))
                .expect("req"),
        )
        .await
        .expect("res");
    assert_eq!(res.status(), StatusCode::CREATED);
    let created: Value =
        serde_json::from_slice(&res.into_body().collect().await.expect("body").to_bytes())
            .expect("json");
    let plan_id = created["use_plan_id"].as_i64().expect("plan_id");

    // 3. 管理者: 建物状況取得 → 混雑投稿1件・利用予定1件
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/admin/facilities/buildings/{bid}/status"))
                .header(header::AUTHORIZATION, format!("Bearer {a_tok}"))
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("res");
    assert_eq!(res.status(), StatusCode::OK);
    let status: Value =
        serde_json::from_slice(&res.into_body().collect().await.expect("body").to_bytes())
            .expect("json");
    assert_eq!(status["congestion_posts"].as_array().expect("arr").len(), 1);
    assert_eq!(status["use_plans"].as_array().expect("arr").len(), 1);
    assert_eq!(status["recent_use_plan_count_1h"], 1);

    // 4. 管理者: 混雑度削除 & 施設利用予定削除 → 操作ログ(13・12)確認
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::DELETE)
                .uri(format!("/admin/facilities/{shared_id}/congestion/{uid}"))
                .header(header::AUTHORIZATION, format!("Bearer {a_tok}"))
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("res");
    assert_eq!(res.status(), StatusCode::OK);

    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::DELETE)
                .uri(format!("/admin/facilities/use-plans/{plan_id}"))
                .header(header::AUTHORIZATION, format!("Bearer {a_tok}"))
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("res");
    assert_eq!(res.status(), StatusCode::OK);

    let (admin_log_count,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM admin_operation_logs WHERE operation IN (12, 13)")
            .fetch_one(&pool)
            .await
            .expect("admin logs");
    assert_eq!(admin_log_count, 2);

    let (user_log_count,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM user_operation_logs WHERE operation IN (7, 8)")
            .fetch_one(&pool)
            .await
            .expect("user logs");
    assert_eq!(user_log_count, 2);
}

#[tokio::test]
#[ignore = "make test-db が KAMATTA_TEST_DATABASE_URL を渡して実行する"]
async fn pg_search_公開範囲と退会者の除外と履歴上書きと次の予定が実dbで正しく動く() {
    let pool = connect_test_db().await;
    reset_all_user_tables(&pool).await;

    // 2026-12-17 12:00 JST = 2026-12-17 03:00 UTC
    let now = Utc.with_ymd_and_hms(2026, 12, 17, 3, 0, 0).single().expect("now");

    let (dept1,): (i64,) = sqlx::query_as(
        "INSERT INTO departments (college, department_name) VALUES ('IT', '情報処理科') RETURNING department_id",
    )
    .fetch_one(&pool)
    .await
    .expect("dept1");
    let (dept2,): (i64,) = sqlx::query_as(
        "INSERT INTO departments (college, department_name) VALUES ('デザイン', 'デザイン科') RETURNING department_id",
    )
    .fetch_one(&pool)
    .await
    .expect("dept2");

    // ユーザー 5 名: 学生1(dept1)・学生2(dept2)・教職員・退会済み・停止済み
    sqlx::query(
        "INSERT INTO google_accounts (google_sub, google_email, user_status, suspend_reason, suspended_at)
         VALUES
           ('ga-s1', 'a024c0101@g.neec.ac.jp', 1, NULL, NULL),
           ('ga-s2', 'a024c0102@g.neec.ac.jp', 1, NULL, NULL),
           ('ga-st', 'staff@g.neec.ac.jp', 1, NULL, NULL),
           ('ga-dl', 'a024c0103@g.neec.ac.jp', 1, NULL, NULL),
           ('ga-sp', 'a024c0104@g.neec.ac.jp', 2, '規約違反', $1)",
    )
    .bind(now)
    .execute(&pool)
    .await
    .expect("ga");

    let insert_user = |ga: &'static str, utype: i32, num: Option<&'static str>, deleted: bool| {
        let pool = pool.clone();
        async move {
            let (uid,): (i64,) = sqlx::query_as(
                "INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at, is_deleted, deleted_at)
                 VALUES ((SELECT google_account_id FROM google_accounts WHERE google_sub = $1), 1, $2, $3, true, $4, $5, $6) RETURNING user_id",
            )
            .bind(ga)
            .bind(utype)
            .bind(num)
            .bind(now)
            .bind(deleted)
            .bind(if deleted { Some(now) } else { None })
            .fetch_one(&pool)
            .await
            .expect("user");
            uid
        }
    };
    let u_s1 = insert_user("ga-s1", 1, Some("a024c0101"), false).await;
    let u_s2 = insert_user("ga-s2", 1, Some("a024c0102"), false).await;
    let u_staff = insert_user("ga-st", 2, None, false).await;
    let u_del = insert_user("ga-dl", 1, Some("a024c0103"), true).await;
    let u_susp = insert_user("ga-sp", 1, Some("a024c0104"), false).await;

    sqlx::query(
        "INSERT INTO profiles (user_id, department_id, grade, display_name, bio)
         VALUES
           ($1, $6, 2, '図書館 太郎', 'IT学生'),
           ($2, $7, 2, '図書館 花子', 'デザイン学生'),
           ($3, NULL, NULL, '教職員 一郎', '図書館担当'),
           ($4, $6, 2, '図書館 退会者', '退会'),
           ($5, $6, 2, '図書館 停止者', '停止')",
    )
    .bind(u_s1)
    .bind(u_s2)
    .bind(u_staff)
    .bind(u_del)
    .bind(u_susp)
    .bind(dept1)
    .bind(dept2)
    .execute(&pool)
    .await
    .expect("profiles");

    // 建物・施設(共有施設 + 混雑投票: 直近15分内と期限切れ)
    let (bid,): (i64,) = sqlx::query_as(
        "INSERT INTO buildings (building_name, map_position) VALUES ('1号館', '10,20') RETURNING building_id",
    )
    .fetch_one(&pool)
    .await
    .expect("building");
    sqlx::query("INSERT INTO floors (building_id, floor_number) VALUES ($1, 3)")
        .bind(bid)
        .execute(&pool)
        .await
        .expect("floor");
    let (fid,): (i64,) = sqlx::query_as(
        "INSERT INTO facilities (building_id, floor_number, facility_name, facility_kind)
         VALUES ($1, 3, '中央図書館', 2) RETURNING facility_id",
    )
    .bind(bid)
    .fetch_one(&pool)
    .await
    .expect("facility");
    sqlx::query(
        "INSERT INTO congestion_statuses (facility_id, user_id, level, selected_at)
         VALUES ($1, $2, 1, $3), ($1, $4, 3, $5)",
    )
    .bind(fid)
    .bind(u_s1)
    .bind(now - TimeDelta::minutes(5))
    .bind(u_s2)
    .bind(now - TimeDelta::minutes(30))
    .execute(&pool)
    .await
    .expect("congestion");

    // 投稿: 全体(1)・dept2限定(2)・下書き(3)・削除済み(4)・停止ユーザーの投稿(5)・退会ユーザーの投稿(6)・%記号付き(7)
    let (p_whole,): (i64,) = sqlx::query_as(
        "INSERT INTO posts (author_id, post_body, posted_at, visibility, is_draft, is_pinned, like_count)
         VALUES ($1, '図書館 3階は空いてます', $2, 1, false, false, 3) RETURNING post_id",
    )
    .bind(u_s2)
    .bind(now - TimeDelta::minutes(10))
    .fetch_one(&pool)
    .await
    .expect("p_whole");
    let (p_dept2,): (i64,) = sqlx::query_as(
        "INSERT INTO posts (author_id, post_body, posted_at, visibility, is_draft, is_pinned, like_count)
         VALUES ($1, '図書館 秘密ワード デザイン限定', $2, 2, false, false, 99) RETURNING post_id",
    )
    .bind(u_s2)
    .bind(now - TimeDelta::minutes(5))
    .fetch_one(&pool)
    .await
    .expect("p_dept2");
    sqlx::query("INSERT INTO post_visibility_targets (post_id, department_id) VALUES ($1, $2)")
        .bind(p_dept2)
        .bind(dept2)
        .execute(&pool)
        .await
        .expect("pvt");
    sqlx::query(
        "INSERT INTO posts (author_id, post_body, posted_at, visibility, is_draft, is_pinned)
         VALUES
           ($1, '図書館 下書き', $4, 1, true, false),
           ($2, '図書館 停止ユーザー投稿', $4, 1, false, false),
           ($3, '図書館 退会ユーザー投稿', $4, 1, false, false),
           ($1, '割引100%キャンペーン', $4, 1, false, false)",
    )
    .bind(u_s1)
    .bind(u_susp)
    .bind(u_del)
    .bind(now - TimeDelta::minutes(1))
    .execute(&pool)
    .await
    .expect("other posts");

    // 予定とイベント: 今日の終日予定・今日の未来の参加イベント(開催予定)・今日の中止イベント・dept2限定イベント
    sqlx::query(
        "INSERT INTO user_schedules (user_id, schedule_title, category, starts_at, ends_at, all_day)
         VALUES ($1, '今日の終日タスク', 2, $2, $2, true)",
    )
    .bind(u_s1)
    .bind(Utc.with_ymd_and_hms(2026, 12, 16, 15, 0, 0).single().expect("jst today 00:00"))
    .execute(&pool)
    .await
    .expect("schedule");

    let (ev_canceled,): (i64,) = sqlx::query_as(
        "INSERT INTO events
             (organizer_id, facility_id, event_title, organizer_display_name, starts_at, ends_at,
              visibility, has_capacity, event_status, cancel_reason, canceled_at, posted_at, venue_type)
         VALUES ($1, $2, '図書館 中止イベント', '花子', $3, $4, 1, false, 2, '雨天', $5, $5, 1)
         RETURNING event_id",
    )
    .bind(u_s2)
    .bind(fid)
    .bind(now + TimeDelta::hours(1))
    .bind(now + TimeDelta::hours(2))
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("ev_canceled");
    sqlx::query(
        "INSERT INTO event_participations (user_id, event_id, participation_status, applied_at)
         VALUES ($1, $2, 1, $3)",
    )
    .bind(u_s1)
    .bind(ev_canceled)
    .bind(now)
    .execute(&pool)
    .await
    .expect("ep_canceled");

    let (ev_active,): (i64,) = sqlx::query_as(
        "INSERT INTO events
             (organizer_id, facility_id, event_title, organizer_display_name, starts_at, ends_at,
              visibility, has_capacity, event_status, posted_at, venue_type)
         VALUES ($1, $2, '図書館 LT会', '花子', $3, $4, 1, false, 1, $5, 1)
         RETURNING event_id",
    )
    .bind(u_s2)
    .bind(fid)
    .bind(now + TimeDelta::hours(3))
    .bind(now + TimeDelta::hours(4))
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("ev_active");
    sqlx::query(
        "INSERT INTO event_participations (user_id, event_id, participation_status, applied_at)
         VALUES ($1, $2, 1, $3)",
    )
    .bind(u_s1)
    .bind(ev_active)
    .bind(now)
    .execute(&pool)
    .await
    .expect("ep_active");

    let (ev_dept2,): (i64,) = sqlx::query_as(
        "INSERT INTO events
             (organizer_id, facility_id, event_title, organizer_display_name, starts_at, ends_at,
              visibility, has_capacity, event_status, posted_at, venue_type)
         VALUES ($1, $2, '図書館 デザイン科限定会', '花子', $3, $4, 2, false, 1, $5, 1)
         RETURNING event_id",
    )
    .bind(u_s2)
    .bind(fid)
    .bind(now + TimeDelta::hours(2))
    .bind(now + TimeDelta::hours(3))
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("ev_dept2");
    sqlx::query("INSERT INTO event_visibility_targets (event_id, department_id) VALUES ($1, $2)")
        .bind(ev_dept2)
        .bind(dept2)
        .execute(&pool)
        .await
        .expect("evt");

    let token_repo = PgAutoLoginTokenRepo::new(pool.clone());
    let hasher = Sha256TokenHasher;
    let tok_s1 = "1".repeat(64);
    let tok_staff = "2".repeat(64);
    token_repo
        .insert(&AutoLoginToken::issue(hasher.hash(&tok_s1), Principal::User(UserId(u_s1)), now))
        .await
        .expect("tok_s1");
    token_repo
        .insert(&AutoLoginToken::issue(
            hasher.hash(&tok_staff),
            Principal::User(UserId(u_staff)),
            now,
        ))
        .await
        .expect("tok_staff");

    let verifier = Arc::new(StubVerifier(IdentityClaims {
        sub: "unused".into(),
        email: "unused@g.neec.ac.jp".into(),
        email_verified: true,
        hd: Some("g.neec.ac.jp".into()),
        name: None,
    }));
    let app = app_router(build_app_state(
        pool.clone(),
        verifier,
        Arc::new(FixedClock(now)),
        "g.neec.ac.jp",
    ));

    let get_json = |uri: String, tok: String| {
        let app = app.clone();
        async move {
            let res = app
                .oneshot(
                    Request::builder()
                        .method(Method::GET)
                        .uri(&uri)
                        .header(header::AUTHORIZATION, format!("Bearer {tok}"))
                        .body(Body::empty())
                        .expect("req"),
                )
                .await
                .expect("res");
            let status = res.status();
            let bytes = res.into_body().collect().await.expect("body").to_bytes();
            (status, serde_json::from_slice::<Value>(&bytes).expect("json"))
        }
    };

    // 1. 検索前情報: 次の予定は中止イベントを除外し、今日の終日より今日の時刻ありイベント(ev_active)を優先
    let (st, disc) = get_json("/search/discover".into(), tok_s1.clone()).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(disc["next_schedule"]["kind"], "event");
    assert_eq!(disc["next_schedule"]["id"], ev_active);
    // 話題キーワードに dept2 限定の「秘密ワード」が漏れない
    let trending_str = disc["trending"].to_string();
    assert!(!trending_str.contains("秘密ワード"));

    // 2. 学生1が「　図書館 」で 2 回検索 → 履歴は 1 件のまま(ADR-0044)、範囲外・退会・下書きは除外
    //    利用停止中の人の投稿はタイムラインと同じく隠さない(扱いは #149)
    let (st, res1) = get_json(
        "/search?q=%E3%80%80%E5%9B%B3%E6%9B%B8%E9%A4%A8%20&tab=popular".into(),
        tok_s1.clone(),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(res1["keyword"], "図書館");
    let bodies1: Vec<&str> = res1["posts"]
        .as_array()
        .expect("posts")
        .iter()
        .filter_map(|p| p["body"].as_str())
        .collect();
    assert_eq!(bodies1.len(), 2, "{bodies1:?}");
    assert_eq!(res1["posts"][0]["post_id"], p_whole);
    assert!(bodies1.contains(&"図書館 停止ユーザー投稿"));
    assert!(
        !bodies1.iter().any(|b| b.contains("退会") || b.contains("下書き") || b.contains("秘密"))
    );
    assert_eq!(res1["facilities"][0]["facility_name"], "中央図書館");
    assert_eq!(res1["facilities"][0]["congestion"]["current_level"], 1);
    assert_eq!(res1["facilities"][0]["today_event_count"], 1);

    let (st, _) =
        get_json("/search?q=%E5%9B%B3%E6%9B%B8%E9%A4%A8&tab=popular".into(), tok_s1.clone()).await;
    assert_eq!(st, StatusCode::OK);
    let (hist_count,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM search_histories WHERE user_id = $1")
            .bind(u_s1)
            .fetch_one(&pool)
            .await
            .expect("hist count");
    assert_eq!(hist_count, 1);

    // 3. 教職員は dept2 限定投稿も閲覧できる
    let (st, res_staff) =
        get_json("/search?q=%E5%9B%B3%E6%9B%B8%E9%A4%A8&tab=popular".into(), tok_staff.clone())
            .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(res_staff["posts"].as_array().expect("staff posts").len(), 3);
    assert_eq!(res_staff["posts"][0]["post_id"], p_dept2);

    // 4. ユーザー検索: 退会済みユーザーは出ない(利用停止中はタイムラインと同じく隠さない: #149)
    let (st, ures) = get_json(
        "/search?q=%E5%9B%B3%E6%9B%B8%E9%A4%A8&tab=users&record_history=false".into(),
        tok_s1.clone(),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let names: Vec<&str> = ures["users"]
        .as_array()
        .expect("users")
        .iter()
        .filter_map(|u| u["display_name"].as_str())
        .collect();
    assert_eq!(names.len(), 4, "{names:?}");
    assert!(!names.contains(&"図書館 退会者"));
    assert!(names.contains(&"図書館 停止者"));

    // 5. イベント検索: 学生1は dept2 限定イベントが見えない
    let (st, eres) = get_json(
        "/search?q=%E5%9B%B3%E6%9B%B8%E9%A4%A8&tab=events&record_history=false".into(),
        tok_s1.clone(),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let ev_ids: Vec<i64> = eres["events"]
        .as_array()
        .expect("events")
        .iter()
        .filter_map(|e| e["event_id"].as_i64())
        .collect();
    assert!(ev_ids.contains(&ev_active));
    assert!(!ev_ids.contains(&ev_dept2));

    // 6. ILIKE エスケープ(ADR-0091): 「%」単独で他の投稿にマッチせず「100%」を含む 1 件だけ返る
    let (st, pct) =
        get_json("/search?q=%25&tab=latest&record_history=false".into(), tok_s1.clone()).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(pct["posts"].as_array().expect("pct").len(), 1);
    assert!(pct["posts"][0]["body"].as_str().expect("body").contains("100%"));
}

#[tokio::test]
#[ignore = "make test-db が KAMATTA_TEST_DATABASE_URL を渡して実行する"]
async fn pg_dm_ルーム作成とメンバー外404と既読未読と添付送信と停止相手が実dbで正しく動く() {
    let pool = connect_test_db().await;
    reset_all_user_tables(&pool).await;

    let now = Utc.with_ymd_and_hms(2026, 12, 17, 4, 0, 0).single().expect("now");

    sqlx::query(
        "INSERT INTO google_accounts (google_sub, google_email, user_status, suspend_reason, suspended_at)
         VALUES
           ('ga-d1', 'a024c0201@g.neec.ac.jp', 1, NULL, NULL),
           ('ga-d2', 'a024c0202@g.neec.ac.jp', 1, NULL, NULL),
           ('ga-d3', 'a024c0203@g.neec.ac.jp', 1, NULL, NULL),
           ('ga-d4', 'a024c0204@g.neec.ac.jp', 2, '停止', $1)",
    )
    .bind(now)
    .execute(&pool)
    .await
    .expect("ga");

    let mut uids = Vec::new();
    for (ga, num, name) in [
        ("ga-d1", "a024c0201", "送信者1"),
        ("ga-d2", "a024c0202", "相手2"),
        ("ga-d3", "a024c0203", "部外者3"),
        ("ga-d4", "a024c0204", "停止4"),
    ] {
        let (uid,): (i64,) = sqlx::query_as(
            "INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at)
             VALUES ((SELECT google_account_id FROM google_accounts WHERE google_sub = $1), 1, 1, $2, true, $3) RETURNING user_id",
        )
        .bind(ga)
        .bind(num)
        .bind(now)
        .fetch_one(&pool)
        .await
        .expect("user");
        sqlx::query("INSERT INTO profiles (user_id, display_name) VALUES ($1, $2)")
            .bind(uid)
            .bind(name)
            .execute(&pool)
            .await
            .expect("profile");
        uids.push(uid);
    }
    let (u1, u2, u3, u4) = (uids[0], uids[1], uids[2], uids[3]);

    let token_repo = PgAutoLoginTokenRepo::new(pool.clone());
    let hasher = Sha256TokenHasher;
    let tok1 = "a".repeat(64);
    let tok2 = "b".repeat(64);
    let tok3 = "c".repeat(64);
    for (raw, uid) in [(&tok1, u1), (&tok2, u2), (&tok3, u3)] {
        token_repo
            .insert(&AutoLoginToken::issue(hasher.hash(raw), Principal::User(UserId(uid)), now))
            .await
            .expect("tok");
    }

    let verifier = Arc::new(StubVerifier(IdentityClaims {
        sub: "unused".into(),
        email: "unused@g.neec.ac.jp".into(),
        email_verified: true,
        hd: Some("g.neec.ac.jp".into()),
        name: None,
    }));
    let app = app_router(build_app_state(
        pool.clone(),
        verifier,
        Arc::new(FixedClock(now)),
        "g.neec.ac.jp",
    ));

    let call = |m: Method, uri: String, tok: String, body: Option<Value>| {
        let app = app.clone();
        async move {
            let mut b = Request::builder()
                .method(m)
                .uri(&uri)
                .header(header::AUTHORIZATION, format!("Bearer {tok}"));
            let req = if let Some(v) = body {
                b = b.header(header::CONTENT_TYPE, "application/json");
                b.body(Body::from(v.to_string())).expect("req")
            } else {
                b.body(Body::empty()).expect("req")
            };
            let res = app.oneshot(req).await.expect("res");
            let status = res.status();
            let bytes = res.into_body().collect().await.expect("body").to_bytes();
            (status, serde_json::from_slice::<Value>(&bytes).unwrap_or(Value::Null))
        }
    };

    // 1. 停止済み相手との新規ルーム作成は 404
    let (st, _) =
        call(Method::POST, "/dm/rooms".into(), tok1.clone(), Some(json!({"partner_user_id": u4})))
            .await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    // 2. u1 <-> u2 のルーム作成(201)、再呼び出しは既存(200)
    let (st, room) =
        call(Method::POST, "/dm/rooms".into(), tok1.clone(), Some(json!({"partner_user_id": u2})))
            .await;
    assert_eq!(st, StatusCode::CREATED);
    let room_id = room["room_id"].as_i64().expect("room_id");
    let (st, same) =
        call(Method::POST, "/dm/rooms".into(), tok2.clone(), Some(json!({"partner_user_id": u1})))
            .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(same["room_id"], room_id);

    // 2b. まだメッセージが無い部屋は、どちらの DM 一覧にも出ない(product-specs/投稿とDM.md)
    for tok in [tok1.clone(), tok2.clone()] {
        let (st, list) = call(Method::GET, "/dm/rooms".into(), tok, None).await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(list["rooms"].as_array().expect("rooms").len(), 0, "{list}");
    }

    // 3. 部外者 u3 は 404
    let (st, _) =
        call(Method::GET, format!("/dm/rooms/{room_id}/messages"), tok3.clone(), None).await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    let (st, _) = call(
        Method::POST,
        format!("/dm/rooms/{room_id}/messages"),
        tok3.clone(),
        Some(json!({"body": "NG"})),
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    // 4. 写真アップロード + メッセージ送信(201) -> 操作ログ 45、notifications は 0 件(ADR-0018)
    let (st, issued) = call(
        Method::POST,
        "/dm/media/upload-urls".into(),
        tok1.clone(),
        Some(json!({"file_kind": "photo", "files": [{"content_type": "image/png", "size_bytes": 8}]})),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let upload_url = issued["uploads"][0]["upload_url"].as_str().expect("upload_url").to_string();
    let storage_path =
        issued["uploads"][0]["storage_path"].as_str().expect("storage_path").to_string();
    let put_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PUT)
                .uri(&upload_url)
                .header(header::CONTENT_TYPE, "image/png")
                .body(Body::from(b"pngbytes".to_vec()))
                .expect("put"),
        )
        .await
        .expect("put res");
    assert_eq!(put_res.status(), StatusCode::OK);

    let (st, m1) = call(
        Method::POST,
        format!("/dm/rooms/{room_id}/messages"),
        tok1.clone(),
        Some(json!({
            "body": "1通目",
            "media": {"file_kind": "photo", "storage_paths": [storage_path]}
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let m1_id = m1["message_id"].as_i64().expect("m1_id");
    assert_eq!(m1["media"].as_array().expect("media").len(), 1);

    let (log45,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM user_operation_logs WHERE operation = 45")
            .fetch_one(&pool)
            .await
            .expect("log45");
    assert_eq!(log45, 1);
    let (notif_cnt,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM notifications").fetch_one(&pool).await.expect("notif");
    assert_eq!(notif_cnt, 0);

    // 5. u2 の DM 一覧は未読 1 -> 取得で既読化 -> 未読 0
    let (st, list1) = call(Method::GET, "/dm/rooms".into(), tok2.clone(), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(list1["has_unread_dm"], true);
    assert_eq!(list1["rooms"][0]["unread_count"], 1);

    let (st, msgs1) =
        call(Method::GET, format!("/dm/rooms/{room_id}/messages"), tok2.clone(), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(msgs1["messages"].as_array().expect("arr").len(), 1);
    assert_eq!(msgs1["messages"][0]["is_read"], true);

    let (st, list2) = call(Method::GET, "/dm/rooms".into(), tok2.clone(), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(list2["has_unread_dm"], false);
    assert_eq!(list2["rooms"][0]["unread_count"], 0);

    // 6. 2 通目送信後、after_id ポーリングで 2 通目だけ返る(ADR-0092)
    let (st, m2) = call(
        Method::POST,
        format!("/dm/rooms/{room_id}/messages"),
        tok1.clone(),
        Some(json!({"body": "2通目"})),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let m2_id = m2["message_id"].as_i64().expect("m2_id");

    let (st, polled) = call(
        Method::GET,
        format!("/dm/rooms/{room_id}/messages?after_id={m1_id}"),
        tok2.clone(),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(polled["messages"].as_array().expect("polled").len(), 1);
    assert_eq!(polled["messages"][0]["message_id"], m2_id);

    // 7. u2 が停止された後、u1 は過去履歴は読める(200)が新規送信は断られる(400)
    sqlx::query(
        "UPDATE google_accounts SET user_status = 2, suspend_reason = '停止', suspended_at = $1
          WHERE google_sub = 'ga-d2'",
    )
    .bind(now)
    .execute(&pool)
    .await
    .expect("suspend u2");

    let (st, hist) =
        call(Method::GET, format!("/dm/rooms/{room_id}/messages"), tok1.clone(), None).await;
    assert_eq!(st, StatusCode::OK);
    // 停止中であることは見せず、送信できない相手であることだけを返す(product-specs/投稿とDM.md)
    assert_eq!(hist["partner"]["can_send"], false);
    assert!(hist["partner"].get("is_suspended").is_none());

    let (st, _) = call(
        Method::POST,
        format!("/dm/rooms/{room_id}/messages"),
        tok1.clone(),
        Some(json!({"body": "停止相手へ送信"})),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
}

async fn reset_admin_reports_tables(pool: &PgPool) {
    sqlx::query(
        "TRUNCATE TABLE
            post_reports,
            event_reports,
            user_reports,
            question_reports,
            direct_message_reports,
            reports,
            direct_messages,
            direct_message_rooms,
            event_questions,
            event_announcements,
            event_participations,
            event_visibility_targets,
            events,
            post_media_files,
            poll_votes,
            poll_options,
            post_likes,
            post_shares,
            post_visibility_targets,
            posts,
            facility_use_plans,
            congestion_statuses,
            facilities,
            floors,
            buildings,
            request_approvals,
            admin_operation_permission_requests,
            admin_operation_logs,
            user_operation_logs,
            auto_login_tokens,
            profiles,
            departments,
            admins,
            users,
            google_accounts
         RESTART IDENTITY CASCADE",
    )
    .execute(pool)
    .await
    .expect("truncate admin reports tables");
}

#[tokio::test]
#[ignore = "要 PostgreSQL(make test-db で実行)"]
async fn 実db経由でsd25_sd26の5種別通報と閉じる・投稿削除再利用・停止とトークン失効が動く() {
    let pool = connect_test_db().await;
    reset_admin_reports_tables(&pool).await;
    let now = fixed_time();

    // Googleアカウント・ユーザー(対象ユーザーは2世代あり、同じGoogleアカウントで管理者でもある: ADR-0050)
    sqlx::query(
        "INSERT INTO google_accounts (google_sub, google_email, user_status)
         VALUES ('sub-rep', 'a024c0001@g.neec.ac.jp', 1),
                ('sub-bad', 'a024c0002@g.neec.ac.jp', 1),
                ('sub-adm', 'dev-admin@g.neec.ac.jp', 1)",
    )
    .execute(&pool)
    .await
    .expect("gacc");

    let (dept_id,): (i64,) = sqlx::query_as(
        "INSERT INTO departments (college, department_name)
         VALUES ('ITカレッジ', '情報処理科') RETURNING department_id",
    )
    .fetch_one(&pool)
    .await
    .expect("dept");

    let (reporter_id,): (i64,) = sqlx::query_as(
        "INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at)
         VALUES ((SELECT google_account_id FROM google_accounts WHERE google_sub = 'sub-rep'), 1, 1, 'a024c0001', true, $1) RETURNING user_id",
    )
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("rep");
    sqlx::query("INSERT INTO profiles (user_id, department_id, grade, display_name) VALUES ($1, $2, 2, '通報太郎')")
        .bind(reporter_id)
        .bind(dept_id)
        .execute(&pool)
        .await
        .expect("rep prof");

    // sub-bad: 世代1(削除済み) + 世代2(利用中)
    let (bad_gen1,): (i64,) = sqlx::query_as(
        "INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at, is_deleted, deleted_at)
         VALUES ((SELECT google_account_id FROM google_accounts WHERE google_sub = 'sub-bad'), 1, 1, 'a024c0002', true, $1, true, $1) RETURNING user_id",
    )
    .bind(now - TimeDelta::days(5))
    .fetch_one(&pool)
    .await
    .expect("bad gen1");
    let (bad_gen2,): (i64,) = sqlx::query_as(
        "INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at)
         VALUES ((SELECT google_account_id FROM google_accounts WHERE google_sub = 'sub-bad'), 2, 1, 'a024c0002', true, $1) RETURNING user_id",
    )
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("bad gen2");
    sqlx::query("INSERT INTO profiles (user_id, department_id, grade, display_name) VALUES ($1, $2, 2, '問題花子')")
        .bind(bad_gen2)
        .bind(dept_id)
        .execute(&pool)
        .await
        .expect("bad prof");

    // 管理者(操作する管理者 + sub-bad に紐づく管理者: ユーザー停止でも管理者トークンは残る確認用)
    let (admin_id,): (i64,) = sqlx::query_as(
        "INSERT INTO admins (google_account_id, admin_email, admin_name, admin_status, created_at)
         VALUES ((SELECT google_account_id FROM google_accounts WHERE google_sub = 'sub-adm'), 'dev-admin@g.neec.ac.jp', '管理者A', 1, $1) RETURNING admin_id",
    )
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("admin");
    let (bad_admin_id,): (i64,) = sqlx::query_as(
        "INSERT INTO admins (google_account_id, admin_email, admin_name, admin_status, created_at)
         VALUES ((SELECT google_account_id FROM google_accounts WHERE google_sub = 'sub-bad'), 'a024c0002@g.neec.ac.jp', '兼任管理者', 1, $1) RETURNING admin_id",
    )
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("bad admin");

    // 承認待ち権限申請を 1 件投入(sd25 の件数確認用)
    sqlx::query(
        "INSERT INTO admin_operation_permission_requests
            (requester_id, target_admin_id, requested_operation, target_detail, request_reason, requested_at, request_status)
         VALUES ($1, NULL, 1, '{\"admin_name\":\"新任\",\"admin_email\":\"new@g.neec.ac.jp\"}', '増員', $2, 1)",
    )
    .bind(admin_id)
    .bind(now)
    .execute(&pool)
    .await
    .expect("perm req");

    // トークン(管理者A・bad_gen1・bad_gen2・bad_admin)
    let hasher = Sha256TokenHasher;
    let token_repo = PgAutoLoginTokenRepo::new(pool.clone());
    let admin_tok = "a".repeat(64);
    let bad_u1_tok = "b".repeat(64);
    let bad_u2_tok = "c".repeat(64);
    let bad_adm_tok = "d".repeat(64);
    for (raw, principal) in [
        (&admin_tok, Principal::Admin(AdminId(admin_id))),
        (&bad_u1_tok, Principal::User(UserId(bad_gen1))),
        (&bad_u2_tok, Principal::User(UserId(bad_gen2))),
        (&bad_adm_tok, Principal::Admin(AdminId(bad_admin_id))),
    ] {
        token_repo
            .insert(&AutoLoginToken::issue(hasher.hash(raw), principal, now))
            .await
            .expect("insert tok");
    }

    // 5 種別の対象データ(投稿・イベント・質問・DM・ユーザー)を作成し、通報を直接 SQL で投入
    let (post_id,): (i64,) = sqlx::query_as(
        "INSERT INTO posts (author_id, post_body, posted_at, visibility, is_draft, is_pinned)
         VALUES ($1, '問題のある学科限定投稿', $2, 2, false, false) RETURNING post_id",
    )
    .bind(bad_gen2)
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("post");
    sqlx::query("INSERT INTO post_visibility_targets (post_id, department_id) VALUES ($1, $2)")
        .bind(post_id)
        .bind(dept_id)
        .execute(&pool)
        .await
        .expect("pvt");

    let (event_id,): (i64,) = sqlx::query_as(
        "INSERT INTO events
            (organizer_id, event_title, organizer_display_name, starts_at, ends_at, visibility,
             has_capacity, event_status, posted_at, venue_type, event_place)
         VALUES ($1, '問題のイベント', '問題花子', $2, $3, 1, false, 1, $4, 3, 'https://meet.example')
         RETURNING event_id",
    )
    .bind(bad_gen2)
    .bind(now + TimeDelta::hours(2))
    .bind(now + TimeDelta::hours(4))
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("event");

    let (question_id,): (i64,) = sqlx::query_as(
        "INSERT INTO event_questions (event_id, author_id, question_body, posted_at)
         VALUES ($1, $2, '不適切な質問', $3) RETURNING question_id",
    )
    .bind(event_id)
    .bind(bad_gen2)
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("question");

    let (m1, m2) =
        if reporter_id < bad_gen2 { (reporter_id, bad_gen2) } else { (bad_gen2, reporter_id) };
    let (room_id,): (i64,) = sqlx::query_as(
        "INSERT INTO direct_message_rooms (member1_id, member2_id, created_at)
         VALUES ($1, $2, $3) RETURNING direct_message_room_id",
    )
    .bind(m1)
    .bind(m2)
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("room");
    let (dm_id,): (i64,) = sqlx::query_as(
        "INSERT INTO direct_messages (direct_message_room_id, sender_id, message_body, sent_at)
         VALUES ($1, $2, '迷惑DM本文', $3) RETURNING direct_message_id",
    )
    .bind(room_id)
    .bind(bad_gen2)
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("dm");

    // 5 件の未対応通報 + 1 件の対応済み通報を投入
    let insert_report = |reason: i32,
                         detail: Option<&str>,
                         at: DateTime<Utc>,
                         status: i32,
                         action: Option<&str>| {
        let pool = pool.clone();
        let detail = detail.map(String::from);
        let action = action.map(String::from);
        async move {
            let (rid,): (i64,) = sqlx::query_as(
                "INSERT INTO reports (reporter_id, report_reason, report_detail, reported_at, report_status, action_detail)
                 VALUES ($1, $2, $3, $4, $5, $6) RETURNING report_id",
            )
            .bind(reporter_id)
            .bind(reason)
            .bind(detail)
            .bind(at)
            .bind(status)
            .bind(action)
            .fetch_one(&pool)
            .await
            .expect("report");
            rid
        }
    };

    let r_post = insert_report(1, Some("誹謗中傷"), now - TimeDelta::minutes(5), 1, None).await;
    sqlx::query("INSERT INTO post_reports (report_id, post_id) VALUES ($1, $2)")
        .bind(r_post)
        .bind(post_id)
        .execute(&pool)
        .await
        .expect("pr");

    let r_event = insert_report(6, None, now - TimeDelta::minutes(4), 1, None).await;
    sqlx::query("INSERT INTO event_reports (report_id, event_id) VALUES ($1, $2)")
        .bind(r_event)
        .bind(event_id)
        .execute(&pool)
        .await
        .expect("er");

    let r_user =
        insert_report(7, Some("繰り返しの迷惑行為"), now - TimeDelta::minutes(3), 1, None).await;
    sqlx::query("INSERT INTO user_reports (report_id, reported_user_id) VALUES ($1, $2)")
        .bind(r_user)
        .bind(bad_gen2)
        .execute(&pool)
        .await
        .expect("ur");

    let r_question = insert_report(3, None, now - TimeDelta::minutes(2), 1, None).await;
    sqlx::query("INSERT INTO question_reports (report_id, question_id) VALUES ($1, $2)")
        .bind(r_question)
        .bind(question_id)
        .execute(&pool)
        .await
        .expect("qr");

    let r_dm = insert_report(6, None, now - TimeDelta::minutes(1), 1, None).await;
    sqlx::query(
        "INSERT INTO direct_message_reports (report_id, direct_message_id) VALUES ($1, $2)",
    )
    .bind(r_dm)
    .bind(dm_id)
    .execute(&pool)
    .await
    .expect("dmr");

    let r_done = insert_report(6, None, now, 2, Some("問題なし")).await;
    sqlx::query("INSERT INTO post_reports (report_id, post_id) VALUES ($1, $2)")
        .bind(r_done)
        .bind(post_id)
        .execute(&pool)
        .await
        .expect("pr done");

    let verifier = Arc::new(StubVerifier(IdentityClaims {
        sub: "unused".into(),
        email: "unused@g.neec.ac.jp".into(),
        email_verified: true,
        hd: Some("g.neec.ac.jp".into()),
        name: None,
    }));
    let state = build_app_state(pool.clone(), verifier, Arc::new(FixedClock(now)), "g.neec.ac.jp");
    let app = app_router(state);

    let call = |method: Method, uri: String, body: Option<Value>| {
        let app = app.clone();
        let tok = admin_tok.clone();
        async move {
            let mut b = Request::builder()
                .method(method)
                .uri(uri)
                .header(header::AUTHORIZATION, format!("Bearer {tok}"));
            let req = if let Some(v) = body {
                b = b.header(header::CONTENT_TYPE, "application/json");
                b.body(Body::from(v.to_string())).expect("req")
            } else {
                b.body(Body::empty()).expect("req")
            };
            let res = app.oneshot(req).await.expect("res");
            let st = res.status();
            let bytes = res.into_body().collect().await.expect("body").to_bytes();
            let val: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
            (st, val)
        }
    };

    // 1. sd25: 既定(図どおり)は未対応 5 件だけ。件数も一致
    let (st, list) = call(Method::GET, "/admin/reports".into(), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(list["counts"]["pending_reports"], 5);
    assert_eq!(list["counts"]["suspended_users"], 0);
    assert_eq!(list["counts"]["pending_permission_requests"], 1);
    let pending = list["reports"].as_array().expect("reports");
    assert_eq!(pending.len(), 5);
    assert!(pending.iter().all(|r| r["status"] == "pending"));

    // status=all なら未対応 5 件が先頭、対応済み 1 件が末尾
    let (st, list) = call(Method::GET, "/admin/reports?status=all".into(), None).await;
    assert_eq!(st, StatusCode::OK);
    let items = list["reports"].as_array().expect("reports");
    assert_eq!(items.len(), 6);
    assert_eq!(items[0]["status"], "pending");
    assert_eq!(items[5]["report_id"], r_done);
    assert_eq!(items[5]["status"], "resolved");

    // 2. sd26: 5 種別すべての詳細取得
    for (rid, expected_kind) in [
        (r_post, "post"),
        (r_event, "event"),
        (r_user, "user"),
        (r_question, "question"),
        (r_dm, "direct_message"),
    ] {
        let (st, detail) = call(Method::GET, format!("/admin/reports/{rid}"), None).await;
        assert_eq!(st, StatusCode::OK, "rid={rid}");
        assert_eq!(detail["target"]["kind"], expected_kind);
    }

    // 3. sd26: 問題なしとして閉じる(DM通報) → 1 Tx で status=2 & 種別9ログ
    let (st, closed) = call(Method::POST, format!("/admin/reports/{r_dm}/close"), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(closed["action_detail"], "問題なし");
    let (st_dup, _) = call(Method::POST, format!("/admin/reports/{r_dm}/close"), None).await;
    assert_eq!(st_dup, StatusCode::CONFLICT);

    // 4. sd26: 投稿削除は sd41(DELETE /posts/{id}) を再利用し、その後に resolve
    let (st_pre, _) = call(
        Method::POST,
        format!("/admin/reports/{r_post}/resolve"),
        Some(json!({ "action": "post_deleted" })),
    )
    .await;
    assert_eq!(st_pre, StatusCode::CONFLICT);

    let (st_del, _) = call(Method::DELETE, format!("/posts/{post_id}"), None).await;
    assert_eq!(st_del, StatusCode::OK);

    let (st_res, resolved) = call(
        Method::POST,
        format!("/admin/reports/{r_post}/resolve"),
        Some(json!({ "action": "post_deleted" })),
    )
    .await;
    assert_eq!(st_res, StatusCode::OK);
    assert_eq!(resolved["action_detail"], "投稿を削除");

    // 5. sd26: ユーザー利用停止 → google_accounts.user_status=2、全世代のユーザートークン失効(管理者トークンは維持)、種別7ログ
    let (st_susp, susp) = call(
        Method::POST,
        format!("/admin/reports/{r_user}/suspend-user"),
        Some(json!({ "reason": "繰り返しの迷惑行為" })),
    )
    .await;
    assert_eq!(st_susp, StatusCode::OK);
    assert_eq!(susp["suspended_user_id"], bad_gen2);

    // すでに停止中の人への別通報からの停止は 409
    let (st_already, _) = call(
        Method::POST,
        format!("/admin/reports/{r_question}/suspend-user"),
        Some(json!({ "reason": "別件" })),
    )
    .await;
    assert_eq!(st_already, StatusCode::CONFLICT);

    // 全世代のユーザートークンが消え、管理者トークンは残っている(ADR-0050)
    assert!(token_repo.find_by_hash(&hasher.hash(&bad_u1_tok)).await.expect("find").is_none());
    assert!(token_repo.find_by_hash(&hasher.hash(&bad_u2_tok)).await.expect("find").is_none());
    assert!(token_repo.find_by_hash(&hasher.hash(&bad_adm_tok)).await.expect("find").is_some());

    // 管理者操作ログ: 7(SuspendUser), 9(CloseReport), 10(DeletePost) が各 1 件
    let logs: Vec<(i32, i64)> =
        sqlx::query_as("SELECT operation, target_id FROM admin_operation_logs ORDER BY log_id ASC")
            .fetch_all(&pool)
            .await
            .expect("logs");
    assert_eq!(logs, vec![(9, r_dm), (10, post_id), (7, bad_gen2)]);

    // sd25 の停止済みアカウント件数が 1(Googleアカウント単位)になっている
    let (st, list_after) = call(Method::GET, "/admin/reports?status=pending".into(), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(list_after["counts"]["suspended_users"], 1);
    assert_eq!(list_after["counts"]["pending_reports"], 2); // r_event と r_question
    assert_eq!(list_after["reports"].as_array().expect("arr").len(), 2);
}

#[tokio::test]
#[ignore = "要 PostgreSQL(make test-db で実行)"]
async fn 実db経由でsd27_sd28_sd36_sd38の管理者検索とタイムラインとイベント読み取りが動く() {
    let pool = connect_test_db().await;
    reset_admin_reports_tables(&pool).await;
    // 2026-12-17T10:00:00Z (= 2026-12-17T19:00:00 JST)
    let now = fixed_time();

    sqlx::query(
        "INSERT INTO google_accounts (google_sub, google_email, user_status, suspend_reason, suspended_at)
         VALUES ('sub-u1', 'a024c0010@g.neec.ac.jp', 1, NULL, NULL),
                ('sub-u2', 'a024c0020@g.neec.ac.jp', 2, '規約違反', $1),
                ('sub-u3', 'a024c0030@g.neec.ac.jp', 1, NULL, NULL),
                ('sub-a1', 'dev-admin@g.neec.ac.jp', 1, NULL, NULL)",
    )
    .bind(now)
    .execute(&pool)
    .await
    .expect("gacc");

    let (dept_id,): (i64,) = sqlx::query_as(
        "INSERT INTO departments (college, department_name)
         VALUES ('ITカレッジ', '情報処理科') RETURNING department_id",
    )
    .fetch_one(&pool)
    .await
    .expect("dept");

    let (u1,): (i64,) = sqlx::query_as(
        "INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at)
         VALUES ((SELECT google_account_id FROM google_accounts WHERE google_sub = 'sub-u1'), 1, 1, 'a024c0010', true, $1) RETURNING user_id",
    )
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("u1");
    let (u2,): (i64,) = sqlx::query_as(
        "INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at)
         VALUES ((SELECT google_account_id FROM google_accounts WHERE google_sub = 'sub-u2'), 1, 1, 'a024c0020', true, $1) RETURNING user_id",
    )
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("u2");
    // 削除済みユーザー(sd27 検索に出ない)
    let (u3_del,): (i64,) = sqlx::query_as(
        "INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at, is_deleted, deleted_at)
         VALUES ((SELECT google_account_id FROM google_accounts WHERE google_sub = 'sub-u3'), 1, 1, 'a024c0030', true, $1, true, $1) RETURNING user_id",
    )
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("u3");
    for (uid, name) in [(u1, "山田100%太郎"), (u2, "停止山田"), (u3_del, "削除山田")] {
        sqlx::query("INSERT INTO profiles (user_id, department_id, grade, display_name) VALUES ($1, $2, 2, $3)")
            .bind(uid).bind(dept_id).bind(name).execute(&pool).await.expect("prof");
    }

    let (admin_id,): (i64,) = sqlx::query_as(
        "INSERT INTO admins (google_account_id, admin_email, admin_name, admin_status, created_at)
         VALUES ((SELECT google_account_id FROM google_accounts WHERE google_sub = 'sub-a1'), 'dev-admin@g.neec.ac.jp', '管理者A', 1, $1) RETURNING admin_id",
    )
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("admin");
    let hasher = Sha256TokenHasher;
    let admin_tok = "e".repeat(64);
    PgAutoLoginTokenRepo::new(pool.clone())
        .insert(&AutoLoginToken::issue(
            hasher.hash(&admin_tok),
            Principal::Admin(AdminId(admin_id)),
            now,
        ))
        .await
        .expect("tok");

    // 投稿: 全体公開 + 学科限定 + 削除済み + 下書き
    let (p_public,): (i64,) = sqlx::query_as(
        "INSERT INTO posts (author_id, post_body, posted_at, visibility, is_draft, is_pinned)
         VALUES ($1, '全体のキーワード投稿', $2, 1, false, false) RETURNING post_id",
    )
    .bind(u1)
    .bind(now - TimeDelta::minutes(10))
    .fetch_one(&pool)
    .await
    .expect("p_pub");

    let (p_restricted,): (i64,) = sqlx::query_as(
        "INSERT INTO posts (author_id, post_body, posted_at, visibility, is_draft, is_pinned)
         VALUES ($1, '学科限定のキーワード投稿', $2, 2, false, false) RETURNING post_id",
    )
    .bind(u1)
    .bind(now - TimeDelta::minutes(5))
    .fetch_one(&pool)
    .await
    .expect("p_res");
    sqlx::query("INSERT INTO post_visibility_targets (post_id, department_id) VALUES ($1, $2)")
        .bind(p_restricted)
        .bind(dept_id)
        .execute(&pool)
        .await
        .expect("pvt");

    // 削除済み・下書きは検索にもタイムラインにも出ない
    sqlx::query(
        "INSERT INTO posts (author_id, post_body, posted_at, visibility, is_draft, is_pinned, is_deleted, deleted_at)
         VALUES ($1, '削除済みキーワード投稿', $2, 1, false, false, true, $2)",
    )
    .bind(u1).bind(now).execute(&pool).await.expect("p_del");
    sqlx::query(
        "INSERT INTO posts (author_id, post_body, posted_at, visibility, is_draft, is_pinned)
         VALUES ($1, '下書きキーワード投稿', $2, 1, true, false)",
    )
    .bind(u1)
    .bind(now)
    .execute(&pool)
    .await
    .expect("p_draft");

    // 建物・施設とイベント(開催前/通報あり、中止、終了、翌月JST境界、削除済み)
    let (bid,): (i64,) = sqlx::query_as(
        "INSERT INTO buildings (building_name, map_position) VALUES ('3号館', 'x:1,y:1') RETURNING building_id",
    )
    .fetch_one(&pool).await.expect("bid");
    sqlx::query("INSERT INTO floors (building_id, floor_number) VALUES ($1, 1)")
        .bind(bid)
        .execute(&pool)
        .await
        .expect("floor");
    let (fid,): (i64,) = sqlx::query_as(
        "INSERT INTO facilities (building_id, floor_number, facility_name, facility_kind)
         VALUES ($1, 1, '大ホール', 1) RETURNING facility_id",
    )
    .bind(bid)
    .fetch_one(&pool)
    .await
    .expect("fid");

    // 1. 開催前 & 学科限定 & 参加者1名(取消1名除外) & 通報1件
    let (ev_up,): (i64,) = sqlx::query_as(
        "INSERT INTO events
            (organizer_id, facility_id, event_title, organizer_display_name, starts_at, ends_at,
             visibility, has_capacity, capacity, event_status, posted_at, venue_type)
         VALUES ($1, $2, '12月LT大会', 'ITサークル', '2026-12-20T05:00:00Z', '2026-12-20T07:00:00Z',
                 2, true, 50, 1, $3, 1) RETURNING event_id",
    )
    .bind(u1)
    .bind(fid)
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("ev_up");
    sqlx::query("INSERT INTO event_visibility_targets (event_id, department_id) VALUES ($1, $2)")
        .bind(ev_up)
        .bind(dept_id)
        .execute(&pool)
        .await
        .expect("evt");
    sqlx::query(
        "INSERT INTO event_participations (user_id, event_id, participation_status, applied_at)
         VALUES ($1, $3, 1, $4), ($2, $3, 2, $4)",
    )
    .bind(u1)
    .bind(u2)
    .bind(ev_up)
    .bind(now)
    .execute(&pool)
    .await
    .expect("ep");
    let (rep_ev,): (i64,) = sqlx::query_as(
        "INSERT INTO reports (reporter_id, report_reason, reported_at, report_status)
         VALUES ($1, 6, $2, 1) RETURNING report_id",
    )
    .bind(u1)
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("rep_ev");
    sqlx::query("INSERT INTO event_reports (report_id, event_id) VALUES ($1, $2)")
        .bind(rep_ev)
        .bind(ev_up)
        .execute(&pool)
        .await
        .expect("er");

    // 2. 中止(学外・2026-11-30T15:30:00Z = 2026-12-01T00:30 JST なので 12月カレンダーに入る)
    let (ev_cancel,): (i64,) = sqlx::query_as(
        "INSERT INTO events
            (organizer_id, event_title, organizer_display_name, starts_at, ends_at,
             visibility, has_capacity, event_status, cancel_reason, canceled_at, posted_at, venue_type, event_place)
         VALUES ($1, '中止イベント', '実行委', '2026-11-30T15:30:00Z', '2026-11-30T17:00:00Z',
                 1, false, 2, '悪天候', $2, $2, 2, '蒲田駅前') RETURNING event_id",
    )
    .bind(u1).bind(now).fetch_one(&pool).await.expect("ev_cancel");

    // 3. 終了済み(オンライン・12月)
    let (_ev_ended,): (i64,) = sqlx::query_as(
        "INSERT INTO events
            (organizer_id, event_title, organizer_display_name, starts_at, ends_at,
             visibility, has_capacity, event_status, posted_at, venue_type, event_place)
         VALUES ($1, '終了イベント', 'ゼミ', '2026-12-05T01:00:00Z', '2026-12-05T03:00:00Z',
                 1, false, 1, $2, 3, 'https://zoom.example') RETURNING event_id",
    )
    .bind(u1)
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("ev_ended");

    // 4. 2026-12-31T15:30:00Z = 2027-01-01T00:30 JST (12月カレンダーには入らない、1月に入る)
    let (_ev_jan,): (i64,) = sqlx::query_as(
        "INSERT INTO events
            (organizer_id, event_title, organizer_display_name, starts_at, ends_at,
             visibility, has_capacity, event_status, posted_at, venue_type, event_place)
         VALUES ($1, '元旦イベント', '実行委', '2026-12-31T15:30:00Z', '2026-12-31T17:00:00Z',
                 1, false, 1, $2, 3, 'https://zoom.example/newyear') RETURNING event_id",
    )
    .bind(u1)
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("ev_jan");

    // 5. 削除済みイベント(一覧にもカレンダーにも出ない)
    sqlx::query(
        "INSERT INTO events
            (organizer_id, event_title, organizer_display_name, starts_at, ends_at,
             visibility, has_capacity, event_status, posted_at, venue_type, event_place, is_deleted, deleted_at)
         VALUES ($1, '削除イベント', '実行委', '2026-12-18T01:00:00Z', '2026-12-18T02:00:00Z',
                 1, false, 1, $2, 2, 'どこか', true, $2)",
    )
    .bind(u1).bind(now).execute(&pool).await.expect("ev_del");

    let verifier = Arc::new(StubVerifier(IdentityClaims {
        sub: "unused".into(),
        email: "unused@g.neec.ac.jp".into(),
        email_verified: true,
        hd: Some("g.neec.ac.jp".into()),
        name: None,
    }));
    let state = build_app_state(pool.clone(), verifier, Arc::new(FixedClock(now)), "g.neec.ac.jp");
    let app = app_router(state);

    let get_json = |uri: String| {
        let app = app.clone();
        let tok = admin_tok.clone();
        async move {
            let res = app
                .oneshot(
                    Request::builder()
                        .method(Method::GET)
                        .uri(uri)
                        .header(header::AUTHORIZATION, format!("Bearer {tok}"))
                        .body(Body::empty())
                        .expect("req"),
                )
                .await
                .expect("res");
            let st = res.status();
            let bytes = res.into_body().collect().await.expect("body").to_bytes();
            let val: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
            (st, val)
        }
    };

    // sd27: ユーザー検索(利用中+停止中が出て削除済みは出ない。% エスケープも効く)
    let (st, u_res) = get_json("/admin/search/users?q=%E5%B1%B1%E7%94%B0".into()).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(u_res["users"].as_array().expect("u").len(), 2);

    let (st, u_pct) = get_json("/admin/search/users?q=100%25".into()).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(u_pct["users"].as_array().expect("u").len(), 1);
    assert_eq!(u_pct["users"][0]["user_id"], u1);

    // sd27: 投稿検索(全体+学科限定が出て、削除済み・下書きは出ない)
    let (st, p_res) =
        get_json("/admin/search/posts?q=%E3%82%AD%E3%83%BC%E3%83%AF%E3%83%BC%E3%83%89".into())
            .await;
    assert_eq!(st, StatusCode::OK);
    let p_arr = p_res["posts"].as_array().expect("p");
    assert_eq!(p_arr.len(), 2);
    assert_eq!(p_arr[0]["post_id"], p_restricted);
    assert_eq!(p_arr[1]["post_id"], p_public);

    // sd28: タイムライン(新しい順・ページング)
    let (st, tl1) = get_json("/admin/posts?limit=1&offset=0".into()).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(tl1["total_count"], 2);
    assert_eq!(tl1["posts"][0]["post_id"], p_restricted);

    let (st, tl2) = get_json("/admin/posts?limit=1&offset=1".into()).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(tl2["posts"][0]["post_id"], p_public);

    // sd36: イベント一覧・状態フィルタ・詳細
    let (st, ev_all) = get_json("/admin/events".into()).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(ev_all["events"].as_array().expect("evs").len(), 4); // 削除済み以外

    let (st, ev_rep) = get_json("/admin/events?status=reported".into()).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(ev_rep["events"].as_array().expect("rep").len(), 1);
    assert_eq!(ev_rep["events"][0]["event_id"], ev_up);
    assert_eq!(ev_rep["events"][0]["participant_count"], 1);
    assert_eq!(ev_rep["events"][0]["pending_report_count"], 1);

    let (st, ev_can) = get_json("/admin/events?status=canceled".into()).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(ev_can["events"].as_array().expect("can").len(), 1);
    assert_eq!(ev_can["events"][0]["event_id"], ev_cancel);

    let (st, ev_end) = get_json("/admin/events?status=ended".into()).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(ev_end["events"].as_array().expect("end").len(), 1);

    let (st, ev_det) = get_json(format!("/admin/events/{ev_up}")).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(ev_det["place_display"], "3号館 1F 大ホール");
    assert_eq!(ev_det["visibility_department_names"], json!(["情報処理科"]));

    // sd38 の月の境目: 2026-12-01 00:00 JST(= 2026-11-30T15:00:00Z)ちょうどに終わるイベントは
    // [開始, 終了) なので 11 月にだけ入り、12 月には入らない(sd36 の一覧の確認の後に入れる)
    sqlx::query(
        "INSERT INTO events
            (organizer_id, event_title, organizer_display_name, starts_at, ends_at,
             visibility, has_capacity, event_status, posted_at, venue_type, event_place)
         VALUES ($1, '月末の夜イベント', '実行委', '2026-11-30T14:00:00Z', '2026-11-30T15:00:00Z',
                 1, false, 1, $2, 2, '蒲田駅前')",
    )
    .bind(u1)
    .bind(now)
    .execute(&pool)
    .await
    .expect("ev_boundary");
    let (st, cal_nov) = get_json("/admin/events/calendar?year=2026&month=11".into()).await;
    assert_eq!(st, StatusCode::OK);
    let nov_titles: Vec<&str> = cal_nov["events"]
        .as_array()
        .expect("nov")
        .iter()
        .filter_map(|e| e["event_title"].as_str())
        .collect();
    assert!(nov_titles.contains(&"月末の夜イベント"), "{nov_titles:?}");

    // sd38: カレンダー(2026-12 JST は 3 件(境目のイベントは入らない)、2027-01 JST は元旦の 1 件)
    let (st, cal_dec) = get_json("/admin/events/calendar?year=2026&month=12".into()).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(cal_dec["events"].as_array().expect("dec").len(), 3);
    // 参加人数は一覧(sd36)と同じ数え方(参加中だけ。取消は数えない)。定員も返す
    let lt = cal_dec["events"]
        .as_array()
        .expect("dec")
        .iter()
        .find(|e| e["event_id"] == ev_up)
        .expect("12月LT大会");
    assert_eq!(lt["participant_count"], 1);
    assert_eq!(lt["has_capacity"], true);
    assert_eq!(lt["capacity"], 50);

    let (st, cal_jan) = get_json("/admin/events/calendar?year=2027&month=1".into()).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(cal_jan["events"].as_array().expect("jan").len(), 1);
    assert_eq!(cal_jan["events"][0]["event_title"], "元旦イベント");
}

// === カレンダー・予定(sd11・sd12)の PostgreSQL テスト ==================================

async fn reset_calendar_tables(pool: &PgPool) {
    sqlx::query(
        "TRUNCATE TABLE user_schedules, event_participations, event_visibility_targets, events,
                        facilities, floors, buildings, profiles, departments,
                        user_operation_logs, auto_login_tokens, users, google_accounts
         RESTART IDENTITY CASCADE",
    )
    .execute(pool)
    .await
    .expect("truncate calendar tables");
}

#[tokio::test]
#[ignore = "要 PostgreSQL(make test-db で実行)"]
async fn pg_user_schedules_の作成更新削除と期間境界と終日予定と削除済み除外が正しく動く() {
    let pool = connect_test_db().await;
    reset_calendar_tables(&pool).await;
    let now = Utc.with_ymd_and_hms(2026, 12, 17, 1, 0, 0).single().expect("valid");

    sqlx::query(
        "INSERT INTO google_accounts (google_sub, google_email, user_status)
         VALUES ('cal-u1', 'a024c1001@g.neec.ac.jp', 1),
                ('cal-u2', 'a024c1002@g.neec.ac.jp', 1)",
    )
    .execute(&pool)
    .await
    .expect("insert accounts");
    let (u1,): (i64,) = sqlx::query_as(
        "INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at)
         VALUES ((SELECT google_account_id FROM google_accounts WHERE google_sub = 'cal-u1'), 1, 1, 'a024c1001', true, $1) RETURNING user_id",
    )
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("u1");
    let (u2,): (i64,) = sqlx::query_as(
        "INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at)
         VALUES ((SELECT google_account_id FROM google_accounts WHERE google_sub = 'cal-u2'), 1, 1, 'a024c1002', true, $1) RETURNING user_id",
    )
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("u2");

    let repo = PgUserScheduleRepo::new(pool.clone());
    // 2026年12月(JST): 2026-11-30T15:00:00Z 〜 2026-12-31T15:00:00Z
    let dec_from = Utc.with_ymd_and_hms(2026, 11, 30, 15, 0, 0).single().expect("t");
    let dec_to = Utc.with_ymd_and_hms(2026, 12, 31, 15, 0, 0).single().expect("t");
    let dec = CalendarPeriod::new(dec_from, dec_to).expect("period");

    // 1. 月初ちょうど(dec_from)の 1 日終日予定(starts_at == ends_at == dec_from)
    let all_day_start = ValidatedScheduleInput::new(
        "月初終日",
        6,
        dec_from,
        dec_from,
        true,
        None,
        Some("境界テスト"),
    )
    .expect("valid");
    let s1 = repo.create(UserId(u1), &all_day_start, now).await.expect("create s1");

    // 2. 前月末 23:00 〜 月初 00:00(ends_at == dec_from の時刻付き予定 → 12 月には入らない)
    let prev_end = ValidatedScheduleInput::new(
        "前月末終了",
        4,
        dec_from - TimeDelta::hours(1),
        dec_from,
        false,
        None,
        None,
    )
    .expect("valid");
    let _s_prev = repo.create(UserId(u1), &prev_end, now).await.expect("create prev");

    // 3. 他人の予定(u1 の一覧には出ない)
    let other_input = ValidatedScheduleInput::new(
        "他人の予定",
        5,
        dec_from + TimeDelta::days(5),
        dec_from + TimeDelta::days(5) + TimeDelta::hours(2),
        false,
        Some("渋谷"),
        None,
    )
    .expect("valid");
    let s_other = repo.create(UserId(u2), &other_input, now).await.expect("create other");

    // 4. 論理削除済みの予定(アカウント削除由来の行は一覧・取得・更新・削除の対象外)
    let (s_soft_del_id,): (i64,) = sqlx::query_as(
        "INSERT INTO user_schedules (user_id, schedule_title, category, starts_at, ends_at, all_day, is_deleted, deleted_at)
         VALUES ($1, '論理削除済み', 1, $2, $3, false, true, $4) RETURNING schedule_id",
    )
    .bind(u1)
    .bind(dec_from + TimeDelta::days(2))
    .bind(dec_from + TimeDelta::days(2) + TimeDelta::hours(1))
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("insert soft deleted");

    let list = repo.list_by_period(UserId(u1), dec).await.expect("list");
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].schedule_id, s1.schedule_id);

    // find_owned: 本人のみ取得でき、他人・論理削除済みは None
    assert!(repo.find_owned(UserId(u1), s1.schedule_id).await.expect("find").is_some());
    assert!(repo.find_owned(UserId(u1), s_other.schedule_id).await.expect("other").is_none());
    assert!(repo.find_owned(UserId(u1), ScheduleId(s_soft_del_id)).await.expect("soft").is_none());

    // update: 本人の予定を更新でき、他人の予定は None
    let upd_input = ValidatedScheduleInput::new(
        "更新後タイトル",
        2,
        dec_from + TimeDelta::days(3),
        dec_from + TimeDelta::days(3) + TimeDelta::hours(1),
        false,
        Some("Teams"),
        Some("締切"),
    )
    .expect("valid");
    let updated =
        repo.update(UserId(u1), s1.schedule_id, &upd_input, now).await.expect("upd").expect("some");
    assert_eq!(updated.title, "更新後タイトル");
    assert_eq!(updated.category, 2);
    assert_eq!(updated.place.as_deref(), Some("Teams"));
    assert!(
        repo.update(UserId(u1), s_other.schedule_id, &upd_input, now).await.expect("o").is_none()
    );

    // delete: 他人・論理削除済みは false、本人は true(物理削除)
    assert!(!repo.delete(UserId(u1), s_other.schedule_id, now).await.expect("del other"));
    assert!(!repo.delete(UserId(u1), ScheduleId(s_soft_del_id), now).await.expect("del soft"));
    assert!(repo.delete(UserId(u1), s1.schedule_id, now).await.expect("del own"));
    assert!(!repo.delete(UserId(u1), s1.schedule_id, now).await.expect("del again"));

    // 操作ログ: 書き込めた操作だけが同じトランザクションで残る(追加 3 件・編集 1 件・削除 1 件)。
    // 他人・削除済みへの更新と削除はログを書かない
    let ops: Vec<(i64, i32, Option<String>)> = sqlx::query_as(
        "SELECT user_id, operation, operation_detail FROM user_operation_logs ORDER BY log_id",
    )
    .fetch_all(&pool)
    .await
    .expect("logs");
    let codes: Vec<i32> = ops.iter().map(|(_, op, _)| *op).collect();
    assert_eq!(codes, vec![35, 35, 35, 36, 37]);
    assert_eq!(ops[3], (u1, 36, Some(format!("schedule_id={}", s1.schedule_id.0))));
    assert_eq!(ops[4], (u1, 37, Some(format!("schedule_id={}", s1.schedule_id.0))));
}

/// 予定の書き込みと操作ログの記録は 1 つのトランザクション(ADR-0086 の形 1)。
/// 操作ログの INSERT を失敗させ、予定の追加・編集・削除がどれも残らない(元に戻る)ことを見る。
#[tokio::test]
#[ignore = "要 PostgreSQL(make test-db で実行)"]
async fn pg_user_schedules_は操作ログの記録に失敗したら予定の追加と編集と削除を残さない() {
    let pool = connect_test_db().await;
    reset_calendar_tables(&pool).await;
    let now = Utc.with_ymd_and_hms(2026, 12, 17, 1, 0, 0).single().expect("valid");
    sqlx::query(
        "INSERT INTO google_accounts (google_sub, google_email, user_status)
         VALUES ('cal-tx', 'a024c1101@g.neec.ac.jp', 1)",
    )
    .execute(&pool)
    .await
    .expect("account");
    let (uid,): (i64,) = sqlx::query_as(
        "INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at)
         VALUES ((SELECT google_account_id FROM google_accounts WHERE google_sub = 'cal-tx'), 1, 1, 'a024c1101', true, $1) RETURNING user_id",
    )
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("user");
    let repo = PgUserScheduleRepo::new(pool.clone());
    let input =
        ValidatedScheduleInput::new("ゼミ", 1, now, now + TimeDelta::hours(1), false, None, None)
            .expect("valid");
    // 失敗させる前に 1 件作っておく(編集・削除の対象)
    let existing = repo.create(UserId(uid), &input, now).await.expect("create existing");

    // 操作ログの INSERT だけを失敗させるトリガー(このテストの中だけ。infra テストは 1 本ずつ回る)
    sqlx::query(
        "CREATE OR REPLACE FUNCTION kamatta_test_fail_user_log() RETURNS trigger AS $$
         BEGIN RAISE EXCEPTION 'test: user_operation_logs insert fails'; END;
         $$ LANGUAGE plpgsql",
    )
    .execute(&pool)
    .await
    .expect("fn");
    sqlx::query("DROP TRIGGER IF EXISTS kamatta_test_fail_user_log ON user_operation_logs")
        .execute(&pool)
        .await
        .expect("drop old trigger");
    sqlx::query(
        "CREATE TRIGGER kamatta_test_fail_user_log BEFORE INSERT ON user_operation_logs
         FOR EACH ROW EXECUTE FUNCTION kamatta_test_fail_user_log()",
    )
    .execute(&pool)
    .await
    .expect("trigger");

    let edited =
        ValidatedScheduleInput::new("編集後", 2, now, now + TimeDelta::hours(2), false, None, None)
            .expect("valid");
    let create_res = repo.create(UserId(uid), &input, now).await;
    let update_res = repo.update(UserId(uid), existing.schedule_id, &edited, now).await;
    let delete_res = repo.delete(UserId(uid), existing.schedule_id, now).await;

    // 後片付けを先にする(assert で落ちても次のテストに残さない)
    sqlx::query("DROP TRIGGER kamatta_test_fail_user_log ON user_operation_logs")
        .execute(&pool)
        .await
        .expect("drop trigger");
    sqlx::query("DROP FUNCTION kamatta_test_fail_user_log()")
        .execute(&pool)
        .await
        .expect("drop fn");

    assert!(create_res.is_err(), "ログが書けなければ追加はエラー: {create_res:?}");
    assert!(update_res.is_err(), "ログが書けなければ編集はエラー: {update_res:?}");
    assert!(delete_res.is_err(), "ログが書けなければ削除はエラー: {delete_res:?}");

    // 予定は失敗させる前の 1 件だけで、中身も元のまま(追加・編集・削除のどれも残っていない)
    let rows: Vec<(i64, String)> = sqlx::query_as(
        "SELECT schedule_id, schedule_title FROM user_schedules WHERE user_id = $1 ORDER BY schedule_id",
    )
    .bind(uid)
    .fetch_all(&pool)
    .await
    .expect("rows");
    assert_eq!(rows, vec![(existing.schedule_id.0, "ゼミ".to_string())]);
    let (logs,): (i64,) = sqlx::query_as("SELECT count(*) FROM user_operation_logs")
        .fetch_one(&pool)
        .await
        .expect("logs");
    assert_eq!(logs, 1, "失敗させる前の追加 1 件の記録だけが残る");
}

#[tokio::test]
#[ignore = "要 PostgreSQL(make test-db で実行)"]
async fn pg_calendar_events_は公開範囲外と削除済みと期限切れ中止イベントを出さず教職員と参加中を正しく扱う()
 {
    let pool = connect_test_db().await;
    reset_calendar_tables(&pool).await;
    // JST 2026-12-17 23:59:59 = UTC 2026-12-17T14:59:59Z
    let jst_today_end = Utc.with_ymd_and_hms(2026, 12, 17, 14, 59, 59).single().expect("t");
    // JST 2026-12-18 00:00:00 = UTC 2026-12-17T15:00:00Z
    let jst_next_day = Utc.with_ymd_and_hms(2026, 12, 17, 15, 0, 0).single().expect("t");

    // 学科 2 つ
    let (dept_a,): (i64,) = sqlx::query_as(
        "INSERT INTO departments (college, department_name) VALUES ('ITカレッジ', '情報処理科') RETURNING department_id",
    )
    .fetch_one(&pool)
    .await
    .expect("dept_a");
    let (dept_b,): (i64,) = sqlx::query_as(
        "INSERT INTO departments (college, department_name) VALUES ('デザインカレッジ', 'グラフィック科') RETURNING department_id",
    )
    .fetch_one(&pool)
    .await
    .expect("dept_b");

    // ユーザー 4 名: 主催者(dept_b)・学生A(dept_a)・学生B(dept_b)・教職員(user_type=2, dept NULL)
    sqlx::query(
        "INSERT INTO google_accounts (google_sub, google_email, user_status)
         VALUES ('ev-org', 'a024c2001@g.neec.ac.jp', 1),
                ('ev-sa',  'a024c2002@g.neec.ac.jp', 1),
                ('ev-sb',  'a024c2003@g.neec.ac.jp', 1),
                ('ev-stf', 'teacher@g.neec.ac.jp',   1)",
    )
    .execute(&pool)
    .await
    .expect("accounts");
    let (u_org,): (i64,) = sqlx::query_as(
        "INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at)
         VALUES ((SELECT google_account_id FROM google_accounts WHERE google_sub = 'ev-org'), 1, 1, 'a024c2001', true, $1) RETURNING user_id",
    )
    .bind(jst_today_end)
    .fetch_one(&pool)
    .await
    .expect("org");
    let (u_a,): (i64,) = sqlx::query_as(
        "INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at)
         VALUES ((SELECT google_account_id FROM google_accounts WHERE google_sub = 'ev-sa'), 1, 1, 'a024c2002', true, $1) RETURNING user_id",
    )
    .bind(jst_today_end)
    .fetch_one(&pool)
    .await
    .expect("sa");
    let (u_b,): (i64,) = sqlx::query_as(
        "INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at)
         VALUES ((SELECT google_account_id FROM google_accounts WHERE google_sub = 'ev-sb'), 1, 1, 'a024c2003', true, $1) RETURNING user_id",
    )
    .bind(jst_today_end)
    .fetch_one(&pool)
    .await
    .expect("sb");
    let (u_staff,): (i64,) = sqlx::query_as(
        "INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at)
         VALUES ((SELECT google_account_id FROM google_accounts WHERE google_sub = 'ev-stf'), 1, 2, NULL, true, $1) RETURNING user_id",
    )
    .bind(jst_today_end)
    .fetch_one(&pool)
    .await
    .expect("staff");

    sqlx::query(
        "INSERT INTO profiles (user_id, department_id, display_name)
         VALUES ($1, $5, '主催者'), ($2, $4, '学生A'), ($3, $5, '学生B'), ($6, NULL, '教職員')",
    )
    .bind(u_org)
    .bind(u_a)
    .bind(u_b)
    .bind(dept_a)
    .bind(dept_b)
    .bind(u_staff)
    .execute(&pool)
    .await
    .expect("profiles");

    // 施設(3号館 3F 305)
    let (bid,): (i64,) = sqlx::query_as(
        "INSERT INTO buildings (building_name, map_position) VALUES ('3号館', 'x:50,y:50') RETURNING building_id",
    )
    .fetch_one(&pool)
    .await
    .expect("building");
    sqlx::query("INSERT INTO floors (building_id, floor_number) VALUES ($1, 3)")
        .bind(bid)
        .execute(&pool)
        .await
        .expect("floor");
    let (fid,): (i64,) = sqlx::query_as(
        "INSERT INTO facilities (building_id, floor_number, facility_name, facility_kind)
         VALUES ($1, 3, '305', 1) RETURNING facility_id",
    )
    .bind(bid)
    .fetch_one(&pool)
    .await
    .expect("facility");

    // 1. 学内全体イベント(学内施設)
    let ev1_start = Utc.with_ymd_and_hms(2026, 12, 17, 2, 0, 0).single().expect("t");
    let (ev_public,): (i64,) = sqlx::query_as(
        "INSERT INTO events (organizer_id, facility_id, event_title, organizer_display_name, starts_at, ends_at, visibility, venue_type, has_capacity, event_status, posted_at)
         VALUES ($1, $2, '学内全体トーク会', '主催者', $3, $4, 1, 1, false, 1, $3) RETURNING event_id",
    )
    .bind(u_org)
    .bind(fid)
    .bind(ev1_start)
    .bind(ev1_start + TimeDelta::hours(1))
    .fetch_one(&pool)
    .await
    .expect("ev_public");

    // 2. dept_a 限定イベント(オンライン)
    let (ev_dept_a,): (i64,) = sqlx::query_as(
        "INSERT INTO events (organizer_id, event_place, event_title, organizer_display_name, starts_at, ends_at, visibility, venue_type, has_capacity, event_status, posted_at)
         VALUES ($1, 'https://meet.example.com/it', 'IT科限定勉強会', '主催者', $2, $3, 2, 3, false, 1, $2) RETURNING event_id",
    )
    .bind(u_org)
    .bind(ev1_start + TimeDelta::hours(2))
    .bind(ev1_start + TimeDelta::hours(3))
    .fetch_one(&pool)
    .await
    .expect("ev_dept_a");
    sqlx::query("INSERT INTO event_visibility_targets (event_id, department_id) VALUES ($1, $2)")
        .bind(ev_dept_a)
        .bind(dept_a)
        .execute(&pool)
        .await
        .expect("target");

    // 3. 中止イベント(開催日 JST 2026-12-17、学外)
    let (ev_canceled_today,): (i64,) = sqlx::query_as(
        "INSERT INTO events (organizer_id, event_place, event_title, organizer_display_name, starts_at, ends_at, visibility, venue_type, has_capacity, event_status, cancel_reason, canceled_at, posted_at)
         VALUES ($1, '蒲田駅前ホール', '中止イベント', '主催者', $2, $3, 1, 2, false, 2, '雨天中止', $2, $2) RETURNING event_id",
    )
    .bind(u_org)
    .bind(ev1_start + TimeDelta::hours(4))
    .bind(ev1_start + TimeDelta::hours(5))
    .fetch_one(&pool)
    .await
    .expect("ev_canceled_today");

    // 4. 論理削除済みイベント(どこにも出ない)
    let (ev_deleted,): (i64,) = sqlx::query_as(
        "INSERT INTO events (organizer_id, event_place, event_title, organizer_display_name, starts_at, ends_at, visibility, venue_type, has_capacity, event_status, posted_at, is_deleted, deleted_at)
         VALUES ($1, 'オンライン', '削除済みイベント', '主催者', $2, $3, 1, 3, false, 1, $2, true, $2) RETURNING event_id",
    )
    .bind(u_org)
    .bind(ev1_start)
    .bind(ev1_start + TimeDelta::hours(1))
    .fetch_one(&pool)
    .await
    .expect("ev_deleted");

    // 参加登録: 学生A は ev_public・ev_dept_a・ev_canceled_today(後で中止になった)・ev_deleted に参加
    // 学生B は ev_dept_a(範囲外!) に参加行があっても個人カレンダーに出てはならない。ev_public は取消(status=2)
    sqlx::query(
        "INSERT INTO event_participations (user_id, event_id, participation_status, applied_at)
         VALUES ($1, $3, 1, $7), ($1, $4, 1, $7), ($1, $5, 1, $7), ($1, $6, 1, $7),
                ($2, $4, 1, $7), ($2, $3, 2, $7)",
    )
    .bind(u_a)
    .bind(u_b)
    .bind(ev_public)
    .bind(ev_dept_a)
    .bind(ev_canceled_today)
    .bind(ev_deleted)
    .bind(ev1_start)
    .execute(&pool)
    .await
    .expect("participations");

    let repo = PgEventRepo::new(pool.clone());
    let period = CalendarPeriod::new(
        Utc.with_ymd_and_hms(2026, 11, 30, 15, 0, 0).single().expect("t"),
        Utc.with_ymd_and_hms(2026, 12, 31, 15, 0, 0).single().expect("t"),
    )
    .expect("period");

    // 学生A(dept_a): 全体カレンダーで ev_public, ev_dept_a, ev_canceled_today の 3 件が見える(削除済みは除外)
    let all_a = repo
        .list_calendar_visible_in_period(UserId(u_a), period, jst_today_end)
        .await
        .expect("all_a");
    let all_a_ids: Vec<i64> = all_a.iter().map(|e| e.event_id).collect();
    assert_eq!(all_a_ids, vec![ev_public, ev_dept_a, ev_canceled_today]);
    assert_eq!(all_a[0].place, "3号館 3F 305");
    assert!(all_a[0].is_participating);
    assert_eq!(all_a[1].place, "https://meet.example.com/it");
    assert_eq!(all_a[2].place, "蒲田駅前ホール");
    assert_eq!(all_a[2].event_status, 2);

    // 翌日(JST 12/18 00:00)になると中止イベントは非表示になる
    let all_a_next = repo
        .list_calendar_visible_in_period(UserId(u_a), period, jst_next_day)
        .await
        .expect("next");
    let all_a_next_ids: Vec<i64> = all_a_next.iter().map(|e| e.event_id).collect();
    assert_eq!(all_a_next_ids, vec![ev_public, ev_dept_a]);

    // 学生B(dept_b): 範囲外の ev_dept_a は全体カレンダーにも個人カレンダーにも決して出ない
    let all_b = repo
        .list_calendar_visible_in_period(UserId(u_b), period, jst_today_end)
        .await
        .expect("all_b");
    let all_b_ids: Vec<i64> = all_b.iter().map(|e| e.event_id).collect();
    assert_eq!(all_b_ids, vec![ev_public, ev_canceled_today]);
    assert!(!all_b_ids.contains(&ev_dept_a));

    let b_part_ids = repo.list_participating_event_ids(UserId(u_b)).await.expect("b_part");
    assert_eq!(b_part_ids, vec![ev_dept_a]);
    let b_personal = repo
        .list_calendar_visible_by_ids_in_period(&b_part_ids, UserId(u_b), period, jst_today_end)
        .await
        .expect("b_personal");
    assert!(b_personal.is_empty(), "公開範囲外のイベントは参加行があっても個人カレンダーに出ない");

    // 教職員(user_type=2)と主催者本人(dept_b)は dept_a 限定イベントも見られる
    let all_staff = repo
        .list_calendar_visible_in_period(UserId(u_staff), period, jst_today_end)
        .await
        .expect("staff");
    assert!(all_staff.iter().any(|e| e.event_id == ev_dept_a));
    let all_org = repo
        .list_calendar_visible_in_period(UserId(u_org), period, jst_today_end)
        .await
        .expect("org");
    assert!(all_org.iter().any(|e| e.event_id == ev_dept_a));

    // 学生A の個人カレンダー参加イベント: 開催日(JST 12/17)の終わりまでは、参加中の中止イベントも
    // 中止の状態のまま出る(product-specs/イベント.md「参加者の個人カレンダーに…残す」)。削除済みの ev_deleted は出ない
    let a_part_ids = repo.list_participating_event_ids(UserId(u_a)).await.expect("a_part");
    assert!(a_part_ids.contains(&ev_canceled_today));
    let a_personal = repo
        .list_calendar_visible_by_ids_in_period(&a_part_ids, UserId(u_a), period, jst_today_end)
        .await
        .expect("a_personal");
    let a_personal_ids: Vec<i64> = a_personal.iter().map(|e| e.event_id).collect();
    assert_eq!(a_personal_ids, vec![ev_public, ev_dept_a, ev_canceled_today]);
    assert_eq!(a_personal[2].event_status, 2);
    assert_eq!(a_personal[2].cancel_reason.as_deref(), Some("雨天中止"));
    assert!(a_personal[2].is_participating);

    // 翌日(JST 12/18 00:00)になると、参加中でも中止イベントは個人カレンダーから消える
    let a_personal_next = repo
        .list_calendar_visible_by_ids_in_period(&a_part_ids, UserId(u_a), period, jst_next_day)
        .await
        .expect("a_personal_next");
    let a_personal_next_ids: Vec<i64> = a_personal_next.iter().map(|e| e.event_id).collect();
    assert_eq!(a_personal_next_ids, vec![ev_public, ev_dept_a]);

    // 取消(status=2)の参加は「参加しているイベント」に入らない(学生B の ev_public)
    assert!(!b_part_ids.contains(&ev_public));
}

#[tokio::test]
#[ignore = "要 PostgreSQL(make test-db で実行)"]
async fn カレンダーのエンドポイントが実dbで作成更新削除と個人全体切替と操作ログ35_36_37まで一貫して動く()
 {
    let pool = connect_test_db().await;
    reset_calendar_tables(&pool).await;
    let now = Utc.with_ymd_and_hms(2026, 12, 17, 2, 0, 0).single().expect("t");

    sqlx::query(
        "INSERT INTO google_accounts (google_sub, google_email, user_status)
         VALUES ('cal-e2e', 'a024c3001@g.neec.ac.jp', 1)",
    )
    .execute(&pool)
    .await
    .expect("acc");
    let (uid,): (i64,) = sqlx::query_as(
        "INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at)
         VALUES ((SELECT google_account_id FROM google_accounts WHERE google_sub = 'cal-e2e'), 1, 1, 'a024c3001', true, $1) RETURNING user_id",
    )
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("uid");

    let tok_raw = "e2e-cal-token";
    let tok_hash = Sha256TokenHasher.hash(tok_raw);
    let token_repo = PgAutoLoginTokenRepo::new(pool.clone());
    token_repo
        .insert(&AutoLoginToken::issue(tok_hash, Principal::User(UserId(uid)), now))
        .await
        .expect("tok");

    let state = build_app_state(
        pool.clone(),
        Arc::new(StubVerifier(IdentityClaims {
            sub: "cal-e2e".into(),
            email: "a024c3001@g.neec.ac.jp".into(),
            email_verified: true,
            hd: Some("g.neec.ac.jp".into()),
            name: Some("学生".into()),
        })),
        Arc::new(FixedClock(now)),
        "g.neec.ac.jp",
    );
    let app = app_router(state);

    // 1. 予定追加(POST /calendar/schedules)
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/calendar/schedules")
                .header(header::AUTHORIZATION, format!("Bearer {tok_raw}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "title": "英語プレゼン準備",
                        "category": 2,
                        "all_day": false,
                        "starts_at": "2026-12-17T04:00:00Z",
                        "ends_at": "2026-12-17T06:00:00Z",
                        "place": "図書館",
                        "memo": "スライド作成"
                    })
                    .to_string(),
                ))
                .expect("req"),
        )
        .await
        .expect("res");
    assert_eq!(res.status(), StatusCode::CREATED);
    let created: Value =
        serde_json::from_slice(&res.into_body().collect().await.expect("b").to_bytes())
            .expect("json");
    let sid = created["schedule_id"].as_i64().expect("sid");

    // 2. 個人カレンダー取得(GET /calendar/personal)
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/calendar/personal?from=2026-11-30T15:00:00Z&to=2026-12-31T15:00:00Z")
                .header(header::AUTHORIZATION, format!("Bearer {tok_raw}"))
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("res");
    assert_eq!(res.status(), StatusCode::OK);
    let personal: Value =
        serde_json::from_slice(&res.into_body().collect().await.expect("b").to_bytes())
            .expect("json");
    assert_eq!(personal["schedules"].as_array().expect("s").len(), 1);

    // 3. 予定更新(PUT /calendar/schedules/{sid})
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PUT)
                .uri(format!("/calendar/schedules/{sid}"))
                .header(header::AUTHORIZATION, format!("Bearer {tok_raw}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "title": "英語プレゼン本番",
                        "category": 1,
                        "all_day": true,
                        "starts_at": "2026-12-16T15:00:00Z",
                        "ends_at": "2026-12-16T15:00:00Z",
                        "place": "3号館 201",
                        "memo": null
                    })
                    .to_string(),
                ))
                .expect("req"),
        )
        .await
        .expect("res");
    assert_eq!(res.status(), StatusCode::OK);

    // 4. 予定削除(DELETE /calendar/schedules/{sid})
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::DELETE)
                .uri(format!("/calendar/schedules/{sid}"))
                .header(header::AUTHORIZATION, format!("Bearer {tok_raw}"))
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("res");
    assert_eq!(res.status(), StatusCode::OK);

    // 操作ログ 35・36・37 が DB に記録されている
    let ops: Vec<(i32,)> = sqlx::query_as(
        "SELECT operation FROM user_operation_logs WHERE user_id = $1 ORDER BY log_id ASC",
    )
    .bind(uid)
    .fetch_all(&pool)
    .await
    .expect("ops");
    assert_eq!(ops, vec![(35,), (36,), (37,)]);
}

#[tokio::test]
#[ignore = "要 PostgreSQL(make test-db で実行)"]
async fn pg_events_公開範囲と中止当日残存と再参加と編集とsd40削除が本物のdbで動く() {
    use kamatta_backend::domain::department::DepartmentId;
    use kamatta_backend::domain::event::{
        CreateEventData, EventFilter, EventNotificationRepo, EventParticipationStatus, EventRepo,
        EventSort, EventStatus, EventVenueType, EventVisibility, NOTIFICATION_KIND_EVENT_CANCELED,
        NOTIFICATION_KIND_EVENT_DELETED_BY_ADMIN,
        NOTIFICATION_KIND_EVENT_SCHEDULE_OR_VENUE_CHANGED, UpdateEventData,
    };
    use kamatta_backend::domain::facility::FacilityId;
    use kamatta_backend::infra::pg_events::PgEventRepo;

    let pool = connect_test_db().await;
    sqlx::query(
        "TRUNCATE TABLE notifications, event_shares, event_likes, event_questions,
                        event_announcements, event_participations, event_visibility_targets,
                        events, facilities, floors, buildings, notification_type_settings,
                        user_notification_settings, profiles, departments, user_operation_logs,
                        admin_operation_logs, auto_login_tokens, admins, users, google_accounts
         RESTART IDENTITY CASCADE",
    )
    .execute(&pool)
    .await
    .expect("truncate");

    let now = Utc.with_ymd_and_hms(2026, 12, 17, 6, 0, 0).single().expect("now");
    let (dept_it,): (i64,) = sqlx::query_as(
        "INSERT INTO departments (college, department_name) VALUES ('ITカレッジ', 'IT科') RETURNING department_id",
    )
    .fetch_one(&pool)
    .await
    .expect("dept_it");
    let (dept_des,): (i64,) = sqlx::query_as(
        "INSERT INTO departments (college, department_name) VALUES ('デザイン', 'デザイン科') RETURNING department_id",
    )
    .fetch_one(&pool)
    .await
    .expect("dept_des");

    let (bid,): (i64,) = sqlx::query_as(
        "INSERT INTO buildings (building_name, map_position) VALUES ('1号館', 'x:0,y:0') RETURNING building_id",
    )
    .fetch_one(&pool)
    .await
    .expect("b");
    sqlx::query("INSERT INTO floors (building_id, floor_number) VALUES ($1, 3)")
        .bind(bid)
        .execute(&pool)
        .await
        .expect("f");
    let (fac_id,): (i64,) = sqlx::query_as(
        "INSERT INTO facilities (building_id, floor_number, facility_name, facility_kind)
         VALUES ($1, 3, '305教室', 1) RETURNING facility_id",
    )
    .bind(bid)
    .fetch_one(&pool)
    .await
    .expect("fac");

    // ユーザー 4 人: u1(IT主催), u2(IT参加・全体通知OFF), u3(デザイン・範囲外), u4(教職員)
    for (sub, email) in [
        ("ev-u1", "a024c1001@g.neec.ac.jp"),
        ("ev-u2", "a024c1002@g.neec.ac.jp"),
        ("ev-u3", "a024c1003@g.neec.ac.jp"),
        ("ev-u4", "teacher@g.neec.ac.jp"),
    ] {
        sqlx::query(
            "INSERT INTO google_accounts (google_sub, google_email, user_status)
             VALUES ($1, $2, 1)",
        )
        .bind(sub)
        .bind(email)
        .execute(&pool)
        .await
        .expect("ga");
    }
    let (u1,): (i64,) = sqlx::query_as(
        "INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at)
         VALUES ((SELECT google_account_id FROM google_accounts WHERE google_sub = 'ev-u1'), 1, 1, 'a024c1001', true, $1) RETURNING user_id",
    )
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("u1");
    let (u2,): (i64,) = sqlx::query_as(
        "INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at)
         VALUES ((SELECT google_account_id FROM google_accounts WHERE google_sub = 'ev-u2'), 1, 1, 'a024c1002', false, $1) RETURNING user_id",
    )
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("u2");
    let (u3,): (i64,) = sqlx::query_as(
        "INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at)
         VALUES ((SELECT google_account_id FROM google_accounts WHERE google_sub = 'ev-u3'), 1, 1, 'a024c1003', true, $1) RETURNING user_id",
    )
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("u3");
    let (u4,): (i64,) = sqlx::query_as(
        "INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at)
         VALUES ((SELECT google_account_id FROM google_accounts WHERE google_sub = 'ev-u4'), 1, 2, NULL, true, $1) RETURNING user_id",
    )
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("u4");

    for (uid, did, name) in [
        (u1, Some(dept_it), "主催太郎"),
        (u2, Some(dept_it), "参加花子"),
        (u3, Some(dept_des), "他科次郎"),
        (u4, None, "教職員先生"),
    ] {
        sqlx::query(
            "INSERT INTO profiles (user_id, department_id, display_name) VALUES ($1, $2, $3)",
        )
        .bind(uid)
        .bind(did)
        .bind(name)
        .execute(&pool)
        .await
        .expect("prof");
    }

    let repo = PgEventRepo::new(pool.clone());
    let v1 = repo.find_viewer(UserId(u1)).await.expect("v1").expect("some");
    let v2 = repo.find_viewer(UserId(u2)).await.expect("v2").expect("some");
    let v3 = repo.find_viewer(UserId(u3)).await.expect("v3").expect("some");
    let v4 = repo.find_viewer(UserId(u4)).await.expect("v4").expect("some");

    // 1. 学科限定イベント作成
    let start = now + TimeDelta::days(1);
    let eid = repo
        .create_event(
            UserId(u1),
            &CreateEventData {
                title: "IT限定イベント".into(),
                organizer_display_name: "主催太郎".into(),
                cover_image_path: None,
                starts_at: start,
                ends_at: start + TimeDelta::hours(2),
                doors_open_at: Some(start - TimeDelta::minutes(30)),
                venue_type: EventVenueType::OnCampus,
                facility_id: Some(FacilityId(fac_id)),
                place: None,
                visibility: EventVisibility::SelectedDepartments,
                department_ids: vec![DepartmentId(dept_it)],
                has_capacity: true,
                capacity: Some(2),
                entry_deadline: Some(start - TimeDelta::hours(1)),
                description: Some("説明".into()),
            },
            now,
        )
        .await
        .expect("create");

    // 公開範囲: u2・u4 は見え、u3 は一覧にも詳細にも出ない
    assert_eq!(
        repo.list_events(&v2, &EventFilter::default(), EventSort::Soonest, false, now, 20, 0)
            .await
            .expect("l2")
            .len(),
        1
    );
    assert_eq!(
        repo.list_events(&v3, &EventFilter::default(), EventSort::Soonest, false, now, 20, 0)
            .await
            .expect("l3")
            .len(),
        0
    );
    assert!(repo.find_visible_event_detail(eid, &v3).await.expect("d3").is_none());
    assert!(repo.find_visible_event_detail(eid, &v4).await.expect("d4").is_some());

    // 2. 参加 → 取消 → 再参加(参加申請日時が新しくなり削除フラグは false)
    let t1 = now + TimeDelta::minutes(1);
    let mut jtx = repo.begin_join().await.expect("jtx");
    assert!(jtx.upsert_participation(eid, UserId(u2), t1).await.expect("join 1"));
    jtx.commit().await.expect("commit");

    let (canceled, cnt) = repo.cancel_participation(eid, UserId(u2)).await.expect("cancel");
    assert!(canceled && cnt == 0);

    let t2 = now + TimeDelta::minutes(5);
    let mut jtx2 = repo.begin_join().await.expect("jtx2");
    assert!(jtx2.upsert_participation(eid, UserId(u2), t2).await.expect("rejoin"));
    jtx2.commit().await.expect("commit2");
    let (applied_at, status, is_del): (DateTime<Utc>, i32, bool) = sqlx::query_as(
        "SELECT applied_at, participation_status, is_deleted
           FROM event_participations WHERE user_id = $1 AND event_id = $2",
    )
    .bind(u2)
    .bind(eid.0)
    .fetch_one(&pool)
    .await
    .expect("part row");
    assert_eq!(applied_at, t2);
    assert_eq!(status, EventParticipationStatus::Participating.code());
    assert!(!is_del);

    // 3. いいね・共有トグルと常にオン通知(u2 は notify_on = false だが kind=11 は届く)
    let l = repo.toggle_like(UserId(u2), eid, now).await.expect("like");
    assert!(l.liked && l.like_count == 1);
    let s = repo.toggle_share(UserId(u2), eid, now).await.expect("share");
    assert!(s.shared && s.share_count == 1);

    let mut etx = repo.begin_edit().await.expect("etx");
    let _locked = etx.lock_event_for_edit(eid).await.expect("lock").expect("some");
    assert!(
        etx.update_event(
            eid,
            UserId(u1),
            &UpdateEventData {
                title: "IT限定イベント改".into(),
                organizer_display_name: "主催太郎".into(),
                cover_image_path: None,
                starts_at: start + TimeDelta::hours(1),
                ends_at: start + TimeDelta::hours(3),
                doors_open_at: None,
                venue_type: EventVenueType::Online,
                facility_id: None,
                place: Some("https://meet.example/room".into()),
                visibility: EventVisibility::SelectedDepartments,
                department_ids: vec![DepartmentId(dept_it)],
                capacity: Some(5),
                entry_deadline: None,
                description: None,
            },
        )
        .await
        .expect("upd")
    );
    etx.commit().await.expect("commit edit");

    let n11 = repo
        .notify_users_always(
            &[UserId(u2)],
            Some(UserId(u1)),
            eid,
            NOTIFICATION_KIND_EVENT_SCHEDULE_OR_VENUE_CHANGED,
            "日時変更",
            now,
        )
        .await
        .expect("n11");
    assert_eq!(n11, 1);

    // 質問・回答は中止前に足す(中止後は本物の create_question が断るため。レビュー対応で移動)
    let q = repo.create_question(eid, UserId(u2), None, "質問", now).await.expect("q");
    let _r =
        repo.create_question(eid, UserId(u1), Some(q.question_id), "回答", now).await.expect("r");

    // 4. 中止 → 当日(JST)は一覧に残り、翌日(JST)は一覧から消える
    assert!(repo.cancel_event(eid, UserId(u1), "悪天候", now).await.expect("cancel ev"));
    let detail_canceled = repo.find_visible_event_detail(eid, &v1).await.expect("d").expect("some");
    assert_eq!(detail_canceled.event.event_status, EventStatus::Canceled);
    assert_eq!(
        repo.list_events(&v2, &EventFilter::default(), EventSort::Soonest, false, start, 20, 0)
            .await
            .expect("same day")
            .len(),
        1
    );
    let next_day = start + TimeDelta::days(1);
    assert_eq!(
        repo.list_events(&v2, &EventFilter::default(), EventSort::Soonest, false, next_day, 20, 0)
            .await
            .expect("next day")
            .len(),
        0
    );

    // 5. お知らせを足し(質問・回答は中止前に追加済み)、sd40 一括論理削除
    let _ann = repo.create_announcement(eid, UserId(u1), "連絡", now).await.expect("ann");
    let parts = repo.soft_delete_event(eid, now).await.expect("del").expect("some");
    assert_eq!(parts, vec![UserId(u2)]);

    let (alive_events,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM events WHERE event_id = $1 AND is_deleted = false")
            .bind(eid.0)
            .fetch_one(&pool)
            .await
            .expect("cnt");
    assert_eq!(alive_events, 0);
    let (alive_parts,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM event_participations WHERE event_id = $1 AND is_deleted = false",
    )
    .bind(eid.0)
    .fetch_one(&pool)
    .await
    .expect("cnt");
    assert_eq!(alive_parts, 0);
    let (alive_qs,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM event_questions WHERE event_id = $1 AND is_deleted = false",
    )
    .bind(eid.0)
    .fetch_one(&pool)
    .await
    .expect("cnt");
    assert_eq!(alive_qs, 0);

    // 種別 10・12 の常にオン通知も DB に登録できる
    assert_eq!(
        repo.notify_users_always(
            &[UserId(u2)],
            None,
            eid,
            NOTIFICATION_KIND_EVENT_CANCELED,
            "中止",
            now
        )
        .await
        .expect("n10"),
        1
    );
    assert_eq!(
        repo.notify_users_always(
            &[UserId(u1)],
            None,
            eid,
            NOTIFICATION_KIND_EVENT_DELETED_BY_ADMIN,
            "管理者削除",
            now,
        )
        .await
        .expect("n12"),
        1
    );
}

#[tokio::test]
#[ignore = "要 PostgreSQL(make test-db で実行)"]
async fn pg_events_範囲外の参照と主催者以外の編集と中止後の返信を本物のdbで断る() {
    use kamatta_backend::domain::department::DepartmentId;
    use kamatta_backend::domain::event::{
        CreateEventData, EventFilter, EventRepo, EventSort, EventVenueType, EventVisibility,
        UpdateEventData,
    };
    use kamatta_backend::infra::pg_events::PgEventRepo;

    fn err_of<T>(res: DomainResult<T>) -> String {
        match res {
            Ok(_) => panic!("エラーになるはずが成功した"),
            Err(e) => format!("{e:?}"),
        }
    }

    let pool = connect_test_db().await;
    sqlx::query(
        "TRUNCATE TABLE notifications, event_shares, event_likes, event_questions,
                        event_announcements, event_participations, event_visibility_targets,
                        events, profiles, departments, users, google_accounts
         RESTART IDENTITY CASCADE",
    )
    .execute(&pool)
    .await
    .expect("truncate");

    let now = Utc.with_ymd_and_hms(2026, 12, 17, 6, 0, 0).single().expect("now");
    let mut depts = Vec::new();
    for name in ["IT科", "デザイン科"] {
        let (id,): (i64,) = sqlx::query_as(
            "INSERT INTO departments (college, department_name) VALUES ('カレッジ', $1) RETURNING department_id",
        )
        .bind(name)
        .fetch_one(&pool)
        .await
        .expect("dept");
        depts.push(id);
    }
    // u1 = IT 主催、u2 = IT(範囲内・主催者以外)、u3 = デザイン(範囲外)
    let mut uids = Vec::new();
    for (i, dept) in [(1, depts[0]), (2, depts[0]), (3, depts[1])] {
        let sub = format!("guard-u{i}");
        sqlx::query(
            "INSERT INTO google_accounts (google_sub, google_email, user_status) VALUES ($1, $2, 1)",
        )
        .bind(&sub)
        .bind(format!("a024c400{i}@g.neec.ac.jp"))
        .execute(&pool)
        .await
        .expect("ga");
        let (uid,): (i64,) = sqlx::query_as(
            "INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at)
             VALUES ((SELECT google_account_id FROM google_accounts WHERE google_sub = $1), 1, 1, $2, true, $3) RETURNING user_id",
        )
        .bind(&sub)
        .bind(format!("a024c400{i}"))
        .bind(now)
        .fetch_one(&pool)
        .await
        .expect("u");
        sqlx::query(
            "INSERT INTO profiles (user_id, department_id, display_name) VALUES ($1, $2, $3)",
        )
        .bind(uid)
        .bind(dept)
        .bind(format!("学生{i}"))
        .execute(&pool)
        .await
        .expect("p");
        uids.push(UserId(uid));
    }

    let repo = PgEventRepo::new(pool.clone());
    let v2 = repo.find_viewer(uids[1]).await.expect("v2").expect("some");
    let v3 = repo.find_viewer(uids[2]).await.expect("v3").expect("some");
    let start = now + TimeDelta::days(1);
    let data = |title: &str, visibility, department_ids: Vec<DepartmentId>| CreateEventData {
        title: title.into(),
        organizer_display_name: "学生1".into(),
        cover_image_path: None,
        starts_at: start,
        ends_at: start + TimeDelta::hours(2),
        doors_open_at: None,
        venue_type: EventVenueType::Online,
        facility_id: None,
        place: Some("https://meet.example/g".into()),
        visibility,
        department_ids,
        has_capacity: true,
        capacity: Some(5),
        entry_deadline: None,
        description: None,
    };
    let eid_it = repo
        .create_event(
            uids[0],
            &data("IT限定", EventVisibility::SelectedDepartments, vec![DepartmentId(depts[0])]),
            now,
        )
        .await
        .expect("e it");
    let eid_all = repo
        .create_event(uids[0], &data("学内全体", EventVisibility::WholeCampus, vec![]), now)
        .await
        .expect("e all");
    // IT 限定に u2 が参加 → 人気順では IT 限定が先頭になる
    let mut jtx = repo.begin_join().await.expect("jtx");
    assert!(jtx.upsert_participation(eid_it, uids[1], now).await.expect("join"));
    jtx.commit().await.expect("commit");

    // 1. 公開範囲(定数 1 つにまとめた述語)を 3 つの入口で確かめる
    assert!(repo.find_visible_event_meta(eid_it, &v3).await.expect("meta v3").is_none());
    assert!(repo.find_visible_event_meta(eid_it, &v2).await.expect("meta v2").is_some());
    let mut ltx = repo.begin_join().await.expect("ltx");
    assert!(ltx.lock_visible_event(eid_it, &v3).await.expect("lock v3").is_none());
    assert!(ltx.lock_visible_event(eid_it, &v2).await.expect("lock v2").is_some());
    drop(ltx);
    let popular = |v| {
        let repo = &repo;
        async move {
            repo.list_events(v, &EventFilter::default(), EventSort::Popular, false, now, 20, 0)
                .await
                .expect("popular")
                .into_iter()
                .map(|e| e.event_id)
                .collect::<Vec<_>>()
        }
    };
    assert_eq!(popular(&v3).await, vec![eid_all]);
    assert_eq!(popular(&v2).await, vec![eid_it, eid_all]);

    // 2. 範囲内の主催者以外(u2)による UPDATE は何も変えない
    let update = UpdateEventData {
        title: "乗っ取り".into(),
        organizer_display_name: "学生2".into(),
        cover_image_path: None,
        starts_at: start,
        ends_at: start + TimeDelta::hours(2),
        doors_open_at: None,
        venue_type: EventVenueType::Online,
        facility_id: None,
        place: Some("https://meet.example/g".into()),
        visibility: EventVisibility::WholeCampus,
        department_ids: vec![],
        capacity: Some(5),
        entry_deadline: None,
        description: None,
    };
    let mut etx = repo.begin_edit().await.expect("etx");
    etx.lock_event_for_edit(eid_it).await.expect("lock").expect("some");
    assert!(!etx.update_event(eid_it, uids[1], &update).await.expect("upd non-organizer"));
    etx.commit().await.expect("commit");
    let (title, vis): (String, i32) =
        sqlx::query_as("SELECT event_title, visibility FROM events WHERE event_id = $1")
            .bind(eid_it.0)
            .fetch_one(&pool)
            .await
            .expect("row");
    assert_eq!((title.as_str(), vis), ("IT限定", 2));
    let (targets,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM event_visibility_targets WHERE event_id = $1")
            .bind(eid_it.0)
            .fetch_one(&pool)
            .await
            .expect("targets");
    assert_eq!(targets, 1);

    // 3. 中止後: 主催者の UPDATE も、返信・質問の INSERT も書かない
    let q = repo.create_question(eid_it, uids[1], None, "持ち物は？", now).await.expect("q");
    assert!(repo.cancel_event(eid_it, uids[0], "台風", now).await.expect("cancel"));
    let mut etx2 = repo.begin_edit().await.expect("etx2");
    etx2.lock_event_for_edit(eid_it).await.expect("lock").expect("some");
    assert!(!etx2.update_event(eid_it, uids[0], &update).await.expect("upd canceled"));
    etx2.commit().await.expect("commit");
    assert_eq!(
        err_of(repo.create_question(eid_it, uids[0], Some(q.question_id), "不要です", now).await),
        r#"Conflict("中止したイベントには返信できません")"#
    );
    assert_eq!(
        err_of(repo.create_question(eid_it, uids[1], None, "もう一つ", now).await),
        r#"Conflict("中止したイベントには質問できません")"#
    );
    let (qcount,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM event_questions WHERE event_id = $1")
            .bind(eid_it.0)
            .fetch_one(&pool)
            .await
            .expect("qcount");
    assert_eq!(qcount, 1);
}

#[tokio::test]
#[ignore = "要 PostgreSQL(make test-db で実行)"]
async fn pg_events_定員1名のイベントへの同時参加で排他ロックが定員超過を防ぐ() {
    use kamatta_backend::app::events::{EventsDeps, join_event};
    use kamatta_backend::domain::error::DomainError;
    use kamatta_backend::domain::event::{
        CreateEventData, EventRepo, EventVenueType, EventVisibility,
    };
    use kamatta_backend::infra::crypto::CsprngTokenGenerator;
    use kamatta_backend::infra::local_storage::LocalDiskMediaStorage;
    use kamatta_backend::infra::pg_admin_operation_logs::PgAdminOperationLogRepo;
    use kamatta_backend::infra::pg_departments::PgDepartmentRepo;
    use kamatta_backend::infra::pg_events::PgEventRepo;
    use kamatta_backend::infra::pg_facilities::PgFacilityRepo;

    let pool = connect_test_db().await;
    sqlx::query(
        "TRUNCATE TABLE notifications, event_participations, event_visibility_targets, events,
                        profiles, user_operation_logs, users, google_accounts
         RESTART IDENTITY CASCADE",
    )
    .execute(&pool)
    .await
    .expect("truncate");

    let now = Utc.with_ymd_and_hms(2026, 12, 17, 6, 0, 0).single().expect("now");
    let mut uids = Vec::new();
    for i in 1..=3 {
        let sub = format!("conc-u{i}");
        let email = format!("a024c200{i}@g.neec.ac.jp");
        sqlx::query(
            "INSERT INTO google_accounts (google_sub, google_email, user_status) VALUES ($1, $2, 1)",
        )
        .bind(&sub)
        .bind(&email)
        .execute(&pool)
        .await
        .expect("ga");
        let (uid,): (i64,) = sqlx::query_as(
            "INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at)
             VALUES ((SELECT google_account_id FROM google_accounts WHERE google_sub = $1), 1, 1, $2, true, $3) RETURNING user_id",
        )
        .bind(&sub)
        .bind(format!("a024c200{i}"))
        .bind(now)
        .fetch_one(&pool)
        .await
        .expect("u");
        sqlx::query("INSERT INTO profiles (user_id, display_name) VALUES ($1, $2)")
            .bind(uid)
            .bind(format!("学生{i}"))
            .execute(&pool)
            .await
            .expect("p");
        uids.push(UserId(uid));
    }

    let pg_events = Arc::new(PgEventRepo::new(pool.clone()));
    let eid = pg_events
        .create_event(
            uids[0],
            &CreateEventData {
                title: "定員1名レース".into(),
                organizer_display_name: "学生1".into(),
                cover_image_path: None,
                starts_at: now + TimeDelta::days(1),
                ends_at: now + TimeDelta::days(1) + TimeDelta::hours(2),
                doors_open_at: None,
                venue_type: EventVenueType::Online,
                facility_id: None,
                place: Some("https://meet.example/race".into()),
                visibility: EventVisibility::WholeCampus,
                department_ids: vec![],
                has_capacity: true,
                capacity: Some(1),
                entry_deadline: None,
                description: None,
            },
            now,
        )
        .await
        .expect("create");

    let clock = Arc::new(FixedClock(now));
    let token_gen = Arc::new(CsprngTokenGenerator);
    let media = Arc::new(LocalDiskMediaStorage::new(
        LocalDiskMediaStorage::default_temp_dir(),
        token_gen.clone(),
        clock.clone(),
    ));
    let deps = EventsDeps {
        events: pg_events.clone(),
        facilities: Arc::new(PgFacilityRepo::new(pool.clone())),
        departments: Arc::new(PgDepartmentRepo::new(pool.clone())),
        notifications: pg_events,
        media_storage: media,
        token_generator: token_gen,
        user_operation_logs: Arc::new(PgUserOperationLogRepo::new(pool.clone())),
        admin_operation_logs: Arc::new(PgAdminOperationLogRepo::new(pool.clone())),
        clock,
        scheduler_secret: None,
    };

    // 2 人同時に参加登録を実行しても、SELECT FOR UPDATE により 1 人だけ成功・もう 1 人は 409 Conflict
    let d1 = deps.clone();
    let d2 = deps;
    let u2 = uids[1];
    let u3 = uids[2];
    let (r1, r2) = tokio::join!(
        tokio::spawn(async move { join_event(&d1, u2, eid).await }),
        tokio::spawn(async move { join_event(&d2, u3, eid).await }),
    );
    let r1 = r1.expect("join task 1");
    let r2 = r2.expect("join task 2");
    let ok_count = usize::from(r1.is_ok()) + usize::from(r2.is_ok());
    let conflict_count = usize::from(matches!(r1, Err(DomainError::Conflict(_))))
        + usize::from(matches!(r2, Err(DomainError::Conflict(_))));
    assert_eq!(ok_count, 1, "r1={r1:?}, r2={r2:?}");
    assert_eq!(conflict_count, 1, "r1={r1:?}, r2={r2:?}");

    let (db_cnt,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM event_participations
          WHERE event_id = $1 AND participation_status = 1 AND is_deleted = false",
    )
    .bind(eid.0)
    .fetch_one(&pool)
    .await
    .expect("cnt");
    assert_eq!(db_cnt, 1);
}

#[tokio::test]
#[ignore = "要 PostgreSQL(make test-db で実行)"]
async fn pg_events_sd42_前日のお知らせはjst翌日開催のみ通知設定を尊重し冪等に送る() {
    use kamatta_backend::domain::event::{
        CreateEventData, EventRepo, EventVenueType, EventVisibility,
    };
    use kamatta_backend::infra::pg_events::PgEventRepo;

    let pool = connect_test_db().await;
    sqlx::query(
        "TRUNCATE TABLE notifications, notification_type_settings, event_participations,
                        event_visibility_targets, events, profiles, users, google_accounts
         RESTART IDENTITY CASCADE",
    )
    .execute(&pool)
    .await
    .expect("truncate");

    // 2026-12-17 16:00 UTC = 2026-12-18 01:00 JST → JST 翌日は 2026-12-19
    let now = Utc.with_ymd_and_hms(2026, 12, 17, 16, 0, 0).single().expect("now");
    let mut uids = Vec::new();
    for (i, notify_on) in [(1, true), (2, true), (3, false), (4, true)] {
        let sub = format!("sd42-u{i}");
        sqlx::query(
            "INSERT INTO google_accounts (google_sub, google_email, user_status) VALUES ($1, $2, 1)",
        )
        .bind(&sub)
        .bind(format!("a024c300{i}@g.neec.ac.jp"))
        .execute(&pool)
        .await
        .expect("ga");
        let (uid,): (i64,) = sqlx::query_as(
            "INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at)
             VALUES ((SELECT google_account_id FROM google_accounts WHERE google_sub = $1), 1, 1, $2, $3, $4) RETURNING user_id",
        )
        .bind(&sub)
        .bind(format!("a024c300{i}"))
        .bind(notify_on)
        .bind(now)
        .fetch_one(&pool)
        .await
        .expect("u");
        sqlx::query("INSERT INTO profiles (user_id, display_name) VALUES ($1, $2)")
            .bind(uid)
            .bind(format!("学生{i}"))
            .execute(&pool)
            .await
            .expect("p");
        uids.push(UserId(uid));
    }
    // u4 は種別 8(前日のお知らせ)のみオフ
    sqlx::query(
        "INSERT INTO notification_type_settings (user_id, notification_kind) VALUES ($1, 8)",
    )
    .bind(uids[3].0)
    .execute(&pool)
    .await
    .expect("nts");

    let repo = PgEventRepo::new(pool.clone());
    // 翌日 JST(2026-12-19 10:00 JST = 2026-12-19 01:00 UTC) 開催予定
    let tmr_start = Utc.with_ymd_and_hms(2026, 12, 19, 1, 0, 0).single().expect("t");
    let eid_ok = repo
        .create_event(
            uids[0],
            &CreateEventData {
                title: "明日開催".into(),
                organizer_display_name: "学生1".into(),
                cover_image_path: None,
                starts_at: tmr_start,
                ends_at: tmr_start + TimeDelta::hours(2),
                doors_open_at: None,
                venue_type: EventVenueType::Online,
                facility_id: None,
                place: Some("https://meet.example/1".into()),
                visibility: EventVisibility::WholeCampus,
                department_ids: vec![],
                has_capacity: false,
                capacity: None,
                entry_deadline: None,
                description: None,
            },
            now,
        )
        .await
        .expect("e1");
    // 翌日 JST だが中止済み → 対象外
    let eid_canceled = repo
        .create_event(
            uids[0],
            &CreateEventData {
                title: "明日中止".into(),
                organizer_display_name: "学生1".into(),
                cover_image_path: None,
                starts_at: tmr_start,
                ends_at: tmr_start + TimeDelta::hours(2),
                doors_open_at: None,
                venue_type: EventVenueType::Online,
                facility_id: None,
                place: Some("https://meet.example/2".into()),
                visibility: EventVisibility::WholeCampus,
                department_ids: vec![],
                has_capacity: false,
                capacity: None,
                entry_deadline: None,
                description: None,
            },
            now,
        )
        .await
        .expect("e2");
    repo.cancel_event(eid_canceled, uids[0], "都合", now).await.expect("cancel");

    // u2(通知オン), u3(全体オフ), u4(種別8オフ) が参加
    for uid in [uids[1], uids[2], uids[3]] {
        let mut tx = repo.begin_join().await.expect("tx");
        tx.upsert_participation(eid_ok, uid, now).await.expect("join");
        tx.commit().await.expect("commit");
    }

    // 対象外の日付と削除済み(レビュー対応): どれも u2(通知オン)が参加していて、条件が外れれば
    // event_count と notified_count が増える。JST 今日の最後(12-18 23:59)・JST 明後日の最初(12-20 00:00)・
    // JST 翌日だが削除済み。
    let today_last = Utc.with_ymd_and_hms(2026, 12, 18, 14, 59, 0).single().expect("today");
    let day_after_first = Utc.with_ymd_and_hms(2026, 12, 19, 15, 0, 0).single().expect("day after");
    let mut extra = Vec::new();
    for (title, start) in
        [("今日の最後", today_last), ("明後日の最初", day_after_first), ("明日だが削除", tmr_start)]
    {
        let eid = repo
            .create_event(
                uids[0],
                &CreateEventData {
                    title: title.into(),
                    organizer_display_name: "学生1".into(),
                    cover_image_path: None,
                    starts_at: start,
                    ends_at: start + TimeDelta::hours(2),
                    doors_open_at: None,
                    venue_type: EventVenueType::Online,
                    facility_id: None,
                    place: Some("https://meet.example/x".into()),
                    visibility: EventVisibility::WholeCampus,
                    department_ids: vec![],
                    has_capacity: false,
                    capacity: None,
                    entry_deadline: None,
                    description: None,
                },
                now,
            )
            .await
            .expect("extra event");
        let mut tx = repo.begin_join().await.expect("tx");
        tx.upsert_participation(eid, uids[1], now).await.expect("join extra");
        tx.commit().await.expect("commit");
        extra.push(eid);
    }
    repo.soft_delete_event(extra[2], now).await.expect("delete").expect("some");

    let verifier = Arc::new(StubVerifier(IdentityClaims {
        sub: "unused".into(),
        email: "unused@g.neec.ac.jp".into(),
        email_verified: true,
        hd: Some("g.neec.ac.jp".into()),
        name: None,
    }));
    let mut state =
        build_app_state(pool.clone(), verifier, Arc::new(FixedClock(now)), "g.neec.ac.jp");
    state.events.scheduler_secret = Some("real-db-secret".into());
    let app = app_router(state);

    // シークレット無し → 401
    let res_unauth = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/internal/jobs/events/day-before-reminders")
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("res");
    assert_eq!(res_unauth.status(), StatusCode::UNAUTHORIZED);

    // 1 回目実行 → 200, target_date_jst = 2026-12-19, event_count = 1, notified_count = 1 (u2 のみ)
    let res1 = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/internal/jobs/events/day-before-reminders")
                .header("x-scheduler-secret", "real-db-secret")
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("res");
    assert_eq!(res1.status(), StatusCode::OK);
    let b1: Value =
        serde_json::from_slice(&res1.into_body().collect().await.expect("b").to_bytes())
            .expect("json");
    assert_eq!(b1["target_date_jst"], "2026-12-19");
    assert_eq!(b1["event_count"], 1);
    assert_eq!(b1["notified_count"], 1);
    let (extra_kind8,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM notifications WHERE notification_kind = 8 AND event_id = ANY($1)",
    )
    .bind(extra.iter().map(|e| e.0).collect::<Vec<i64>>())
    .fetch_one(&pool)
    .await
    .expect("extra kind8");
    assert_eq!(extra_kind8, 0);

    // 2 回目実行 → 冪等なので notified_count = 0
    let res2 = app
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/internal/jobs/events/day-before-reminders")
                .header("x-scheduler-secret", "real-db-secret")
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("res");
    assert_eq!(res2.status(), StatusCode::OK);
    let b2: Value =
        serde_json::from_slice(&res2.into_body().collect().await.expect("b").to_bytes())
            .expect("json");
    assert_eq!(b2["notified_count"], 0);
}

#[tokio::test]
#[ignore = "要 PostgreSQL(make test-db で実行)"]
async fn pg_social_フォロー一覧と共有一覧と通報対象5種と通知タブと同時フォローを実dbで検証する() {
    use kamatta_backend::domain::department::DepartmentId;
    use kamatta_backend::domain::post::{PostId, PostViewer};
    use kamatta_backend::domain::report::{ReportReason, ReportTargetType};
    use kamatta_backend::domain::social::{
        CreateReportInput, FollowFilter, FollowRepo, FollowTab, NotificationFilter,
        NotificationRepo, ReportRepo, SocialProfileRepo,
    };
    use kamatta_backend::domain::user::UserType;
    use kamatta_backend::infra::pg_social::PgSocialRepo;

    let pool = connect_test_db().await;
    sqlx::query(
        "TRUNCATE TABLE post_reports, user_reports, event_reports, question_reports,
                        direct_message_reports, reports, notifications,
                        user_notification_settings, notification_type_settings,
                        follows, post_shares, post_likes, post_visibility_targets,
                        post_media_files, poll_votes, poll_options, posts,
                        direct_messages, direct_message_rooms,
                        event_questions, event_announcements, event_participations,
                        event_visibility_targets, events,
                        user_operation_logs, auto_login_tokens, profiles,
                        users, google_accounts, departments
         RESTART IDENTITY CASCADE",
    )
    .execute(&pool)
    .await
    .expect("truncate social 2");

    let now = fixed_time();
    let (dept1,): (i64,) = sqlx::query_as(
        "INSERT INTO departments (college, department_name)
         VALUES ('ITカレッジ', 'AIシステム科') RETURNING department_id",
    )
    .fetch_one(&pool)
    .await
    .expect("dept1");
    let (dept2,): (i64,) = sqlx::query_as(
        "INSERT INTO departments (college, department_name)
         VALUES ('デザインカレッジ', 'デザイン科') RETURNING department_id",
    )
    .fetch_one(&pool)
    .await
    .expect("dept2");

    // u1(AI科 2年)・u2(デザイン科 1年)・u3(削除済み)・u4(AI科 3年)・u5(DM の部外者)
    let mut ids = Vec::new();
    for (i, dept, grade, name) in [
        (1, dept1, 2, "田中 太郎"),
        (2, dept2, 1, "山田 花子"),
        (3, dept1, 1, "削除 済子"),
        (4, dept1, 3, "佐藤 健"),
        (5, dept2, 4, "鈴木 美咲"),
    ] {
        let sub = format!("sub-f{i}");
        sqlx::query(
            "INSERT INTO google_accounts (google_sub, google_email, user_status)
             VALUES ($1, $2, 1)",
        )
        .bind(&sub)
        .bind(format!("a024c010{i}@g.neec.ac.jp"))
        .execute(&pool)
        .await
        .expect("gacc");
        let (uid,): (i64,) = sqlx::query_as(
            "INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at)
             VALUES ((SELECT google_account_id FROM google_accounts WHERE google_sub = $1), 1, 1, $2, true, $3) RETURNING user_id",
        )
        .bind(&sub)
        .bind(format!("a024c010{i}"))
        .bind(now)
        .fetch_one(&pool)
        .await
        .expect("user");
        sqlx::query(
            "INSERT INTO profiles (user_id, display_name, department_id, grade) VALUES ($1, $2, $3, $4)",
        )
        .bind(uid)
        .bind(name)
        .bind(dept)
        .bind(grade)
        .execute(&pool)
        .await
        .expect("profile");
        ids.push(uid);
    }
    let (u1, u2, u3, u4, u5) = (ids[0], ids[1], ids[2], ids[3], ids[4]);

    // u2→u1・u3→u1・u1→u2 のフォロー(件数も合わせる)。その後 u3 を削除済みにする
    for (follower, followee) in [(u2, u1), (u3, u1), (u1, u2)] {
        sqlx::query(
            "INSERT INTO follows (followee_id, follower_id, followed_at) VALUES ($1, $2, $3)",
        )
        .bind(followee)
        .bind(follower)
        .bind(now)
        .execute(&pool)
        .await
        .expect("follow");
    }
    sqlx::query("UPDATE profiles SET follower_count = 2, following_count = 1 WHERE user_id = $1")
        .bind(u1)
        .execute(&pool)
        .await
        .expect("u1 counts");
    sqlx::query("UPDATE profiles SET follower_count = 1, following_count = 1 WHERE user_id = $1")
        .bind(u2)
        .execute(&pool)
        .await
        .expect("u2 counts");
    sqlx::query("UPDATE users SET is_deleted = true, deleted_at = $2 WHERE user_id = $1")
        .bind(u3)
        .bind(now)
        .execute(&pool)
        .await
        .expect("delete u3");

    let repo = PgSocialRepo::new(pool.clone());

    // sd21: フォロワー一覧は削除済みの u3 を出さず、u2 は相互フォロー
    let followers = repo
        .list_follows(UserId(u1), UserId(u1), FollowTab::Followers, &FollowFilter::default(), 20, 0)
        .await
        .expect("followers");
    assert_eq!(followers.len(), 1);
    assert_eq!(followers[0].user_id, UserId(u2));
    assert!(followers[0].is_following && followers[0].is_followed_by);
    assert_eq!(followers[0].college.as_deref(), Some("デザインカレッジ"));

    let following = repo
        .list_follows(UserId(u1), UserId(u1), FollowTab::Following, &FollowFilter::default(), 20, 0)
        .await
        .expect("following");
    assert_eq!(following.iter().map(|f| f.user_id).collect::<Vec<_>>(), vec![UserId(u2)]);

    // 名前で探す・所属で絞り込む(LIKE の % はエスケープされて文字として探す)
    let by_name = FollowFilter::normalized(Some("花子"), None, None, None).expect("filter");
    assert_eq!(
        repo.list_follows(UserId(u1), UserId(u1), FollowTab::Followers, &by_name, 20, 0)
            .await
            .expect("by name")
            .len(),
        1
    );
    let percent = FollowFilter::normalized(Some("%"), None, None, None).expect("filter %");
    assert!(
        repo.list_follows(UserId(u1), UserId(u1), FollowTab::Followers, &percent, 20, 0)
            .await
            .expect("percent")
            .is_empty()
    );
    let by_college =
        FollowFilter::normalized(None, Some("ITカレッジ"), None, None).expect("filter college");
    assert!(
        repo.list_follows(UserId(u1), UserId(u1), FollowTab::Followers, &by_college, 20, 0)
            .await
            .expect("college")
            .is_empty()
    );
    let by_dept_grade =
        FollowFilter::normalized(None, None, Some(dept2), Some(1)).expect("filter dept grade");
    assert_eq!(
        repo.list_follows(UserId(u1), UserId(u1), FollowTab::Followers, &by_dept_grade, 20, 0)
            .await
            .expect("dept grade")
            .len(),
        1
    );
    assert_eq!(
        repo.find_relationship(UserId(u1), UserId(u2)).await.expect("relationship"),
        (true, true)
    );
    // 削除済みのユーザーのプロフィールは取れない(404 の元)
    assert!(repo.find_active_profile(UserId(u3)).await.expect("deleted profile").is_none());

    // sd21・sd22: 同じ相手へのフォロー切り替えが同時に 2 回来ても、行と件数が食い違わない
    let (a, b) = tokio::join!(
        repo.toggle_follow(UserId(u1), UserId(u4), now),
        repo.toggle_follow(UserId(u1), UserId(u4), now)
    );
    let a = a.expect("toggle a");
    let b = b.expect("toggle b");
    assert_ne!(a.following, b.following, "片方が登録、もう片方が解除になる");
    let (rows,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM follows WHERE follower_id = $1 AND followee_id = $2")
            .bind(u1)
            .bind(u4)
            .fetch_one(&pool)
            .await
            .expect("rows");
    let (u4_followers, u1_following): (i32, i32) = sqlx::query_as(
        "SELECT (SELECT follower_count FROM profiles WHERE user_id = $1),
                (SELECT following_count FROM profiles WHERE user_id = $2)",
    )
    .bind(u4)
    .bind(u1)
    .fetch_one(&pool)
    .await
    .expect("counts");
    assert_eq!(rows, 0);
    assert_eq!(u4_followers, 0);
    assert_eq!(u1_following, 1);

    // 利用停止中(google_accounts.user_status = 2)の u6 と、あとで削除する u7 を作る。
    // u6 ⇄ u1 は相互フォロー(件数も合わせる)、u7 は利用中のまま始める
    let mut extra = Vec::new();
    for (i, status, name) in [(6, 2, "停止 中子"), (7, 1, "後で 消子")] {
        let sub = format!("sub-f{i}");
        sqlx::query(
            "INSERT INTO google_accounts (google_sub, google_email, user_status, suspend_reason, suspended_at)
             VALUES ($1, $2, $3,
                     CASE WHEN $3 = 2 THEN '迷惑行為' END,
                     CASE WHEN $3 = 2 THEN $4::timestamptz END)",
        )
        .bind(&sub)
        .bind(format!("a024c010{i}@g.neec.ac.jp"))
        .bind(status)
        .bind(now)
        .execute(&pool)
        .await
        .expect("gacc extra");
        let (uid,): (i64,) = sqlx::query_as(
            "INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at)
             VALUES ((SELECT google_account_id FROM google_accounts WHERE google_sub = $1), 1, 1, $2, true, $3) RETURNING user_id",
        )
        .bind(&sub)
        .bind(format!("a024c010{i}"))
        .bind(now)
        .fetch_one(&pool)
        .await
        .expect("user extra");
        sqlx::query(
            "INSERT INTO profiles (user_id, display_name, department_id, grade) VALUES ($1, $2, $3, 2)",
        )
        .bind(uid)
        .bind(name)
        .bind(dept1)
        .execute(&pool)
        .await
        .expect("profile extra");
        extra.push(uid);
    }
    let (u6, u7) = (extra[0], extra[1]);
    for (follower, followee) in [(u6, u1), (u1, u6)] {
        sqlx::query(
            "INSERT INTO follows (followee_id, follower_id, followed_at) VALUES ($1, $2, $3)",
        )
        .bind(followee)
        .bind(follower)
        .bind(now)
        .execute(&pool)
        .await
        .expect("follow u6");
    }
    sqlx::query(
        "UPDATE profiles
            SET follower_count = follower_count + 1, following_count = following_count + 1
          WHERE user_id IN ($1, $2)",
    )
    .bind(u1)
    .bind(u6)
    .execute(&pool)
    .await
    .expect("u1 u6 counts");

    // product-specs/アカウントと設定.md: 利用停止中の人は、プロフィール・一覧・フォロー切り替えに出さない(404)
    assert!(repo.find_active_profile(UserId(u6)).await.expect("suspended profile").is_none());
    let followers_now = repo
        .list_follows(UserId(u1), UserId(u1), FollowTab::Followers, &FollowFilter::default(), 20, 0)
        .await
        .expect("followers with suspended");
    assert_eq!(followers_now.iter().map(|f| f.user_id).collect::<Vec<_>>(), vec![UserId(u2)]);
    let following_now = repo
        .list_follows(UserId(u1), UserId(u1), FollowTab::Following, &FollowFilter::default(), 20, 0)
        .await
        .expect("following with suspended");
    assert_eq!(following_now.iter().map(|f| f.user_id).collect::<Vec<_>>(), vec![UserId(u2)]);

    // 停止中の相手へのフォロー切り替えは NotFound で、行・件数・通知・操作ログのどれも変えない
    let counts_of = |uid: i64| {
        let pool = pool.clone();
        async move {
            sqlx::query_as::<_, (i32, i32)>(
                "SELECT follower_count, following_count FROM profiles WHERE user_id = $1",
            )
            .bind(uid)
            .fetch_one(&pool)
            .await
            .expect("counts of")
        }
    };
    let (u1_before, u6_before) = (counts_of(u1).await, counts_of(u6).await);
    let logs_before: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM user_operation_logs")
        .fetch_one(&pool)
        .await
        .expect("logs before");
    let to_suspended = repo.toggle_follow(UserId(u1), UserId(u6), now).await;
    assert!(
        matches!(to_suspended, Err(kamatta_backend::domain::error::DomainError::NotFound)),
        "停止中の相手へのフォロー切り替えは NotFound: {to_suspended:?}"
    );
    let (u1_u6_rows,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM follows WHERE follower_id = $1 AND followee_id = $2 AND is_deleted = false",
    )
    .bind(u1)
    .bind(u6)
    .fetch_one(&pool)
    .await
    .expect("u1 u6 rows");
    assert_eq!(u1_u6_rows, 1);
    assert_eq!((counts_of(u1).await, counts_of(u6).await), (u1_before, u6_before));
    let (u6_notifs,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM notifications WHERE to_user_id = $1")
            .bind(u6)
            .fetch_one(&pool)
            .await
            .expect("u6 notifs");
    assert_eq!(u6_notifs, 0, "停止中の人にフォロー通知を出さない");

    // レビュー 2: app が find_active_profile で確かめた後に相手が削除された場合。
    // 削除(sd23)で論理削除された follows 行を生き返らせず、件数も増やさずに NotFound を返す
    assert!(repo.find_active_profile(UserId(u7)).await.expect("u7 profile").is_some());
    sqlx::query(
        "INSERT INTO follows (followee_id, follower_id, followed_at, is_deleted, deleted_at)
         VALUES ($1, $2, $3, true, $3)",
    )
    .bind(u7)
    .bind(u1)
    .bind(now)
    .execute(&pool)
    .await
    .expect("deleted follow u1 u7");
    sqlx::query("UPDATE users SET is_deleted = true, deleted_at = $2 WHERE user_id = $1")
        .bind(u7)
        .bind(now)
        .execute(&pool)
        .await
        .expect("delete u7");
    let (u1_before, u7_before) = (counts_of(u1).await, counts_of(u7).await);
    let to_deleted = repo.toggle_follow(UserId(u1), UserId(u7), now).await;
    assert!(
        matches!(to_deleted, Err(kamatta_backend::domain::error::DomainError::NotFound)),
        "削除された相手へのフォロー切り替えは NotFound: {to_deleted:?}"
    );
    let (revived,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM follows WHERE follower_id = $1 AND followee_id = $2 AND is_deleted = false",
    )
    .bind(u1)
    .bind(u7)
    .fetch_one(&pool)
    .await
    .expect("revived");
    assert_eq!(revived, 0, "削除済みの follows 行を生き返らせない");
    assert_eq!((counts_of(u1).await, counts_of(u7).await), (u1_before, u7_before));
    let (u7_notifs,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM notifications WHERE to_user_id = $1")
            .bind(u7)
            .fetch_one(&pool)
            .await
            .expect("u7 notifs");
    assert_eq!(u7_notifs, 0);
    let logs_after: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM user_operation_logs")
        .fetch_one(&pool)
        .await
        .expect("logs after");
    assert_eq!(logs_after, logs_before, "断ったフォロー切り替えは操作ログも書かない");

    // sd19-19〜24: 共有した投稿は、公開範囲内のものだけを共有した人の名前つきで返す
    let (p_public,): (i64,) = sqlx::query_as(
        "INSERT INTO posts (author_id, post_body, posted_at, visibility, is_draft, is_pinned)
         VALUES ($1, '全体の投稿', $2, 1, false, false) RETURNING post_id",
    )
    .bind(u2)
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("p_public");
    let (p_dept2,): (i64,) = sqlx::query_as(
        "INSERT INTO posts (author_id, post_body, posted_at, visibility, is_draft, is_pinned)
         VALUES ($1, 'デザイン科限定', $2, 2, false, false) RETURNING post_id",
    )
    .bind(u2)
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("p_dept2");
    sqlx::query("INSERT INTO post_visibility_targets (post_id, department_id) VALUES ($1, $2)")
        .bind(p_dept2)
        .bind(dept2)
        .execute(&pool)
        .await
        .expect("pvt");
    for p in [p_public, p_dept2] {
        sqlx::query("INSERT INTO post_shares (user_id, post_id, shared_at) VALUES ($1, $2, $3)")
            .bind(u1)
            .bind(p)
            .bind(now)
            .execute(&pool)
            .await
            .expect("share");
    }
    let viewer_u1 = PostViewer {
        user_id: UserId(u1),
        user_type: UserType::Student,
        department_id: Some(DepartmentId(dept1)),
    };
    let shared = repo.list_shared_posts(UserId(u1), &viewer_u1, 20, 0).await.expect("shared");
    assert_eq!(shared.len(), 1);
    assert_eq!(shared[0].post_id, PostId(p_public));
    assert_eq!(shared[0].shared_by_display_name.as_deref(), Some("田中 太郎"));

    // sd06-3〜14: 通報する対象 5 種の取得(範囲外・削除済み・部外者は取れない)
    let (ev_id,): (i64,) = sqlx::query_as(
        "INSERT INTO events (organizer_id, event_title, organizer_display_name, starts_at, ends_at, visibility, has_capacity, event_status, posted_at, venue_type, event_place)
         VALUES ($1, '交流会', '山田 花子', $2, $3, 1, false, 1, $4, 3, 'https://example.com')
         RETURNING event_id",
    )
    .bind(u2)
    .bind(now + TimeDelta::days(5))
    .bind(now + TimeDelta::days(5) + TimeDelta::hours(2))
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("event");
    let (q_id,): (i64,) = sqlx::query_as(
        "INSERT INTO event_questions (event_id, author_id, question_body, posted_at)
         VALUES ($1, $2, '何時からですか', $3) RETURNING question_id",
    )
    .bind(ev_id)
    .bind(u2)
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("question");
    let (room_id,): (i64,) = sqlx::query_as(
        "INSERT INTO direct_message_rooms (member1_id, member2_id, created_at)
         VALUES ($1, $2, $3) RETURNING direct_message_room_id",
    )
    .bind(u1.min(u2))
    .bind(u1.max(u2))
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("room");
    let (dm_id,): (i64,) = sqlx::query_as(
        "INSERT INTO direct_messages (direct_message_room_id, sender_id, message_body, sent_at)
         VALUES ($1, $2, 'こんにちは', $3) RETURNING direct_message_id",
    )
    .bind(room_id)
    .bind(u2)
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("dm");

    let post_prev = repo
        .find_target_preview(&viewer_u1, ReportTargetType::Post, p_public)
        .await
        .expect("post preview")
        .expect("post visible");
    assert_eq!(post_prev.display_name, "山田 花子");
    assert_eq!(post_prev.summary, "全体の投稿");
    assert!(
        repo.find_target_preview(&viewer_u1, ReportTargetType::Post, p_dept2)
            .await
            .expect("scoped")
            .is_none()
    );
    let user_prev = repo
        .find_target_preview(&viewer_u1, ReportTargetType::User, u2)
        .await
        .expect("user preview")
        .expect("user");
    assert_eq!(user_prev.summary, "デザインカレッジ・デザイン科 1年");
    assert!(
        repo.find_target_preview(&viewer_u1, ReportTargetType::User, u3)
            .await
            .expect("deleted user")
            .is_none()
    );
    assert!(
        repo.find_target_preview(&viewer_u1, ReportTargetType::User, u6)
            .await
            .expect("suspended user")
            .is_none(),
        "利用停止中の人は通報の対象として出さない(404 の元)"
    );
    let ev_prev = repo
        .find_target_preview(&viewer_u1, ReportTargetType::Event, ev_id)
        .await
        .expect("event preview")
        .expect("event");
    assert_eq!(ev_prev.summary, "交流会");
    let q_prev = repo
        .find_target_preview(&viewer_u1, ReportTargetType::Question, q_id)
        .await
        .expect("question preview")
        .expect("question");
    assert_eq!(q_prev.summary, "何時からですか");
    let dm_prev = repo
        .find_target_preview(&viewer_u1, ReportTargetType::DirectMessage, dm_id)
        .await
        .expect("dm preview")
        .expect("dm");
    assert_eq!(dm_prev.summary, "こんにちは");
    let viewer_u5 = PostViewer {
        user_id: UserId(u5),
        user_type: UserType::Student,
        department_id: Some(DepartmentId(dept2)),
    };
    assert!(
        repo.find_target_preview(&viewer_u5, ReportTargetType::DirectMessage, dm_id)
            .await
            .expect("outsider dm")
            .is_none(),
        "DM の部外者には見せない"
    );

    // 5 種とも登録でき、登録後は「通報済み」になる
    for (target_type, target_id) in [
        (ReportTargetType::Post, p_public),
        (ReportTargetType::User, u2),
        (ReportTargetType::Event, ev_id),
        (ReportTargetType::Question, q_id),
        (ReportTargetType::DirectMessage, dm_id),
    ] {
        repo.create_report(
            UserId(u1),
            &CreateReportInput { target_type, target_id, reason: ReportReason::Spam, detail: None },
            now,
        )
        .await
        .expect("report");
        let prev = repo
            .find_target_preview(&viewer_u1, target_type, target_id)
            .await
            .expect("preview after")
            .expect("visible");
        assert!(prev.already_reported);
    }
    let (sub_total,): (i64,) = sqlx::query_as(
        "SELECT (SELECT COUNT(*) FROM post_reports) + (SELECT COUNT(*) FROM user_reports)
              + (SELECT COUNT(*) FROM event_reports) + (SELECT COUNT(*) FROM question_reports)
              + (SELECT COUNT(*) FROM direct_message_reports)",
    )
    .fetch_one(&pool)
    .await
    .expect("subtype count");
    assert_eq!(sub_total, 5);

    // sd16: タブの分け方(投稿を指す通知とフォロー → 投稿、イベントを指す通知 → イベント)
    for (kind, post_id, event_id, actor) in [
        (1, Some(p_public), None, Some(u2)),
        (4, None, None, Some(u2)),
        (1, None, Some(ev_id), Some(u2)),
        (10, None, Some(ev_id), None),
    ] {
        sqlx::query(
            "INSERT INTO notifications (to_user_id, actor_user_id, post_id, event_id, notification_kind, notification_detail, created_at)
             VALUES ($1, $2, $3, $4, $5, 'd', $6)",
        )
        .bind(u1)
        .bind(actor)
        .bind(post_id)
        .bind(event_id)
        .bind(kind)
        .bind(now)
        .execute(&pool)
        .await
        .expect("notif");
    }
    let (posts_tab, marked_posts) =
        repo.list_and_mark_read(UserId(u1), NotificationFilter::Posts, 20, 0).await.expect("posts");
    assert_eq!(posts_tab.len(), 2);
    assert_eq!(marked_posts, 2);
    let (events_tab, _) = repo
        .list_and_mark_read(UserId(u1), NotificationFilter::Events, 20, 0)
        .await
        .expect("events");
    assert_eq!(events_tab.len(), 2);
    assert!(events_tab.iter().all(|n| n.event_title.as_deref() == Some("交流会")));
    let (all_tab, marked_all) =
        repo.list_and_mark_read(UserId(u1), NotificationFilter::All, 20, 0).await.expect("all");
    assert_eq!(all_tab.len(), 4);
    assert_eq!(marked_all, 0, "タブごとに開いた時点で既読になっている");
}

/// レビュー対応(ADR-0086 の形 1): フォローの切り替えと通報は、操作ログが書けなければ何も残さない。
/// 操作ログの INSERT だけを失敗させるトリガーを、このテストの中だけ置く(infra テストは 1 本ずつ回る)。
#[tokio::test]
#[ignore = "要 PostgreSQL(make test-db で実行)"]
async fn pg_social_フォロー切り替えと通報は操作ログの記録に失敗したら何も残さない() {
    use kamatta_backend::domain::report::{ReportReason, ReportTargetType};
    use kamatta_backend::domain::social::{CreateReportInput, FollowRepo, ReportRepo};
    use kamatta_backend::infra::pg_social::PgSocialRepo;

    let pool = connect_test_db().await;
    sqlx::query(
        "TRUNCATE TABLE post_reports, user_reports, event_reports, question_reports,
                        direct_message_reports, reports, notifications,
                        user_notification_settings, notification_type_settings,
                        follows, user_operation_logs, auto_login_tokens, profiles,
                        users, google_accounts, departments
         RESTART IDENTITY CASCADE",
    )
    .execute(&pool)
    .await
    .expect("truncate social 3");

    let now = fixed_time();
    let (dept,): (i64,) = sqlx::query_as(
        "INSERT INTO departments (college, department_name)
         VALUES ('ITカレッジ', 'AIシステム科') RETURNING department_id",
    )
    .fetch_one(&pool)
    .await
    .expect("dept");
    let mut ids = Vec::new();
    for i in 1..=2 {
        let sub = format!("sub-tx{i}");
        sqlx::query(
            "INSERT INTO google_accounts (google_sub, google_email, user_status)
             VALUES ($1, $2, 1)",
        )
        .bind(&sub)
        .bind(format!("a024c020{i}@g.neec.ac.jp"))
        .execute(&pool)
        .await
        .expect("gacc");
        let (uid,): (i64,) = sqlx::query_as(
            "INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at)
             VALUES ((SELECT google_account_id FROM google_accounts WHERE google_sub = $1), 1, 1, $2, true, $3) RETURNING user_id",
        )
        .bind(&sub)
        .bind(format!("a024c020{i}"))
        .bind(now)
        .fetch_one(&pool)
        .await
        .expect("user");
        sqlx::query(
            "INSERT INTO profiles (user_id, display_name, department_id, grade) VALUES ($1, $2, $3, 1)",
        )
        .bind(uid)
        .bind(format!("利用者 {i}"))
        .bind(dept)
        .execute(&pool)
        .await
        .expect("profile");
        ids.push(uid);
    }
    let (u1, u2) = (ids[0], ids[1]);
    let repo = PgSocialRepo::new(pool.clone());

    sqlx::query(
        "CREATE OR REPLACE FUNCTION kamatta_test_fail_social_log() RETURNS trigger AS $$
         BEGIN RAISE EXCEPTION 'test: user_operation_logs insert fails'; END;
         $$ LANGUAGE plpgsql",
    )
    .execute(&pool)
    .await
    .expect("fn");
    sqlx::query("DROP TRIGGER IF EXISTS kamatta_test_fail_social_log ON user_operation_logs")
        .execute(&pool)
        .await
        .expect("drop old trigger");
    sqlx::query(
        "CREATE TRIGGER kamatta_test_fail_social_log BEFORE INSERT ON user_operation_logs
         FOR EACH ROW EXECUTE FUNCTION kamatta_test_fail_social_log()",
    )
    .execute(&pool)
    .await
    .expect("trigger");

    let follow = repo.toggle_follow(UserId(u1), UserId(u2), now).await;
    let report = repo
        .create_report(
            UserId(u1),
            &CreateReportInput {
                target_type: ReportTargetType::User,
                target_id: u2,
                reason: ReportReason::Spam,
                detail: None,
            },
            now,
        )
        .await;

    sqlx::query("DROP TRIGGER kamatta_test_fail_social_log ON user_operation_logs")
        .execute(&pool)
        .await
        .expect("drop trigger");
    sqlx::query("DROP FUNCTION kamatta_test_fail_social_log()")
        .execute(&pool)
        .await
        .expect("drop fn");

    assert!(follow.is_err(), "操作ログが書けなければフォローも失敗する: {follow:?}");
    assert!(report.is_err(), "操作ログが書けなければ通報も失敗する: {report:?}");
    let (follows, notifs, reports, user_reports, logs): (i64, i64, i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT COUNT(*) FROM follows), (SELECT COUNT(*) FROM notifications),
                (SELECT COUNT(*) FROM reports), (SELECT COUNT(*) FROM user_reports),
                (SELECT COUNT(*) FROM user_operation_logs)",
    )
    .fetch_one(&pool)
    .await
    .expect("counts");
    assert_eq!((follows, notifs, reports, user_reports, logs), (0, 0, 0, 0, 0));
    let counts: Vec<(i32, i32)> =
        sqlx::query_as("SELECT follower_count, following_count FROM profiles ORDER BY user_id ASC")
            .fetch_all(&pool)
            .await
            .expect("profile counts");
    assert_eq!(counts, vec![(0, 0), (0, 0)], "件数の ±1 も元に戻る");

    // トリガーを外せば、同じ操作がそのまま通る(フォロー・通知・通報・操作ログ 2 件)
    assert!(repo.toggle_follow(UserId(u1), UserId(u2), now).await.expect("follow ok").following);
    repo.create_report(
        UserId(u1),
        &CreateReportInput {
            target_type: ReportTargetType::User,
            target_id: u2,
            reason: ReportReason::Spam,
            detail: None,
        },
        now,
    )
    .await
    .expect("report ok");
    let (follows, notifs, reports, logs): (i64, i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT COUNT(*) FROM follows), (SELECT COUNT(*) FROM notifications),
                (SELECT COUNT(*) FROM reports), (SELECT COUNT(*) FROM user_operation_logs)",
    )
    .fetch_one(&pool)
    .await
    .expect("counts ok");
    assert_eq!((follows, notifs, reports, logs), (1, 1, 1, 2));
}

#[tokio::test]
#[ignore = "要 PostgreSQL(make test-db で実行)"]
async fn pg_social_プロフィール編集とフォロー物理削除と通知既読化と同時重複通報を実dbで検証する() {
    use kamatta_backend::domain::report::{ReportReason, ReportTargetType};
    use kamatta_backend::domain::social::{
        CreateReportInput, FollowRepo, NotificationFilter, NotificationRepo, ReportRepo,
        SocialProfileRepo, UserNotificationSettingRepo,
    };
    use kamatta_backend::infra::pg_social::PgSocialRepo;

    let pool = connect_test_db().await;
    sqlx::query(
        "TRUNCATE TABLE post_reports, user_reports, event_reports, question_reports,
                        direct_message_reports, reports, notifications,
                        user_notification_settings, notification_type_settings,
                        follows, post_shares, post_likes, post_visibility_targets,
                        post_media_files, poll_votes, poll_options, posts,
                        direct_messages, direct_message_rooms,
                        event_questions, event_announcements, event_participations,
                        event_visibility_targets, events,
                        user_operation_logs, auto_login_tokens, profiles,
                        users, google_accounts, departments
         RESTART IDENTITY CASCADE",
    )
    .execute(&pool)
    .await
    .expect("truncate social");

    let now = fixed_time();
    let (dept1,): (i64,) = sqlx::query_as(
        "INSERT INTO departments (college, department_name)
         VALUES ('ITカレッジ', 'AIシステム科') RETURNING department_id",
    )
    .fetch_one(&pool)
    .await
    .expect("dept1");
    let (dept2,): (i64,) = sqlx::query_as(
        "INSERT INTO departments (college, department_name)
         VALUES ('デザインカレッジ', 'デザイン科') RETURNING department_id",
    )
    .fetch_one(&pool)
    .await
    .expect("dept2");

    sqlx::query(
        "INSERT INTO google_accounts (google_sub, google_email, user_status)
         VALUES ('sub-s1', 'a024c0001@g.neec.ac.jp', 1),
                ('sub-s2', 'a024c0002@g.neec.ac.jp', 1)",
    )
    .execute(&pool)
    .await
    .expect("gaccs");

    let (u1,): (i64,) = sqlx::query_as(
        "INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at)
         VALUES ((SELECT google_account_id FROM google_accounts WHERE google_sub = 'sub-s1'), 1, 1, 'a024c0001', true, $1) RETURNING user_id",
    )
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("u1");
    let (u2,): (i64,) = sqlx::query_as(
        "INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at)
         VALUES ((SELECT google_account_id FROM google_accounts WHERE google_sub = 'sub-s2'), 1, 1, 'a024c0002', true, $1) RETURNING user_id",
    )
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("u2");

    sqlx::query(
        "INSERT INTO profiles (user_id, display_name, department_id, grade)
         VALUES ($1, '田中 太郎', $2, 2), ($3, '山田 花子', $4, 1)",
    )
    .bind(u1)
    .bind(dept1)
    .bind(u2)
    .bind(dept2)
    .execute(&pool)
    .await
    .expect("profiles");

    // 公開範囲テスト用の投稿 2 件(学内全体 + dept1 限定)と返信 1 件
    let (p_public,): (i64,) = sqlx::query_as(
        "INSERT INTO posts (author_id, post_body, posted_at, visibility, is_draft, is_pinned)
         VALUES ($1, '全体の投稿', $2, 1, false, false) RETURNING post_id",
    )
    .bind(u1)
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("p_public");
    let (p_scoped,): (i64,) = sqlx::query_as(
        "INSERT INTO posts (author_id, post_body, posted_at, visibility, is_draft, is_pinned)
         VALUES ($1, 'AI科限定の投稿', $2, 2, false, false) RETURNING post_id",
    )
    .bind(u1)
    .bind(now + TimeDelta::seconds(10))
    .fetch_one(&pool)
    .await
    .expect("p_scoped");
    sqlx::query("INSERT INTO post_visibility_targets (post_id, department_id) VALUES ($1, $2)")
        .bind(p_scoped)
        .bind(dept1)
        .execute(&pool)
        .await
        .expect("pvt");

    let (p_reply,): (i64,) = sqlx::query_as(
        "INSERT INTO posts (author_id, reply_to_id, post_body, posted_at, visibility, is_draft, is_pinned)
         VALUES ($1, $2, '返信メッセージです', $3, 1, false, false) RETURNING post_id",
    )
    .bind(u2)
    .bind(p_public)
    .bind(now + TimeDelta::seconds(20))
    .fetch_one(&pool)
    .await
    .expect("p_reply");

    let repo = PgSocialRepo::new(pool.clone());
    let hasher = Sha256TokenHasher;
    let tok1 = "social-db-tok1-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    let tok2 = "social-db-tok2-bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    for (uid, tok) in [(u1, tok1), (u2, tok2)] {
        let hash = hasher.hash(tok);
        sqlx::query(
            "INSERT INTO auto_login_tokens (token_hash, user_id, logged_in_at, expires_at)
             VALUES ($1, $2, $3, $4)",
        )
        .bind(hash.as_str())
        .bind(uid)
        .bind(now)
        .bind(now + TimeDelta::days(30))
        .execute(&pool)
        .await
        .expect("token");
    }

    let app = app_router(build_app_state(
        pool.clone(),
        Arc::new(StubVerifier(IdentityClaims {
            sub: "sub-s1".into(),
            email: "a024c0001@g.neec.ac.jp".into(),
            email_verified: true,
            hd: Some("g.neec.ac.jp".into()),
            name: Some("田中 太郎".into()),
        })),
        Arc::new(FixedClock(now)),
        "g.neec.ac.jp",
    ));

    // 1. 他ユーザー(u2, dept2)から u1 のプロフィールを見ると dept1 限定投稿は見えない
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/users/{u1}/profile"))
                .header(header::AUTHORIZATION, format!("Bearer {tok2}"))
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("res");
    assert_eq!(res.status(), StatusCode::OK);
    let body: Value =
        serde_json::from_slice(&res.into_body().collect().await.expect("b").to_bytes())
            .expect("json");
    assert_eq!(body["profile"]["post_count"], 1);
    assert_eq!(body["posts"].as_array().expect("posts arr").len(), 1);
    assert_eq!(body["posts"][0]["post_id"], p_public);

    // 2. 投稿固定は updated_at を変えず、本文編集は updated_at を入れる
    let pinned =
        repo.toggle_post_pin(kamatta_backend::domain::post::PostId(p_public)).await.expect("pin");
    assert_eq!(pinned, Some(true));
    let (upd_after_pin,): (Option<DateTime<Utc>>,) =
        sqlx::query_as("SELECT updated_at FROM posts WHERE post_id = $1")
            .bind(p_public)
            .fetch_one(&pool)
            .await
            .expect("upd");
    assert!(upd_after_pin.is_none());

    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(format!("/posts/{p_public}"))
                .header(header::AUTHORIZATION, format!("Bearer {tok1}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(json!({ "body": "編集後の全体投稿" }).to_string()))
                .expect("req"),
        )
        .await
        .expect("res");
    assert_eq!(res.status(), StatusCode::OK);
    let edited: Value =
        serde_json::from_slice(&res.into_body().collect().await.expect("b").to_bytes())
            .expect("json");
    assert_eq!(edited["is_edited"], true);

    // 3. プロフィール編集(sd20): 画像に外の URL は渡せない(400。アップロードした保存先だけ)
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri("/profile/me")
                .header(header::AUTHORIZATION, format!("Bearer {tok1}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "display_name": "田中 新太郎",
                        "grade": 3,
                        "bio": "自己紹介を更新",
                        "icon_url": "https://example.com/icon.png",
                        "header_url": null
                    })
                    .to_string(),
                ))
                .expect("req"),
        )
        .await
        .expect("res");
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);

    // カレッジ・学科は変わらず、名前・学年・自己紹介が変わる
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri("/profile/me")
                .header(header::AUTHORIZATION, format!("Bearer {tok1}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "display_name": "田中 新太郎",
                        "grade": 3,
                        "bio": "自己紹介を更新",
                        "icon_url": null,
                        "header_url": null
                    })
                    .to_string(),
                ))
                .expect("req"),
        )
        .await
        .expect("res");
    assert_eq!(res.status(), StatusCode::OK);

    // 4. フォロー登録・解除(物理削除 + 件数 ±1 + フォロー通知)
    let f1 = repo.toggle_follow(UserId(u1), UserId(u2), now).await.expect("follow");
    assert!(f1.following);
    assert_eq!(f1.follower_count, 1);
    let (u1_following, u2_follower): (i32, i32) = sqlx::query_as(
        "SELECT p1.following_count, p2.follower_count
           FROM profiles p1, profiles p2
          WHERE p1.user_id = $1 AND p2.user_id = $2",
    )
    .bind(u1)
    .bind(u2)
    .fetch_one(&pool)
    .await
    .expect("counts");
    assert_eq!((u1_following, u2_follower), (1, 1));

    // 新規フォローの通知(種別 4)と操作ログ(種別 17)も、同じ Tx で書かれている(ADR-0086 の形 1)
    let (follow_notifs,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM notifications
          WHERE to_user_id = $1 AND actor_user_id = $2 AND notification_kind = 4
            AND notification_detail = 'あなたをフォローしました'",
    )
    .bind(u2)
    .bind(u1)
    .fetch_one(&pool)
    .await
    .expect("follow notifs");
    assert_eq!(follow_notifs, 1);
    let follow_logs: Vec<(Option<String>,)> = sqlx::query_as(
        "SELECT operation_detail FROM user_operation_logs WHERE user_id = $1 AND operation = 17",
    )
    .bind(u1)
    .fetch_all(&pool)
    .await
    .expect("follow logs");
    assert_eq!(follow_logs, vec![(Some(format!("follow:user_id={u2}")),)]);

    let f2 = repo.toggle_follow(UserId(u1), UserId(u2), now).await.expect("unfollow");
    assert!(!f2.following);
    assert_eq!(f2.follower_count, 0);
    // 解除では通知を出さず、操作ログだけ書く
    let (follow_notifs_after,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM notifications WHERE to_user_id = $1 AND notification_kind = 4",
    )
    .bind(u2)
    .fetch_one(&pool)
    .await
    .expect("follow notifs after");
    assert_eq!(follow_notifs_after, 1);
    let (unfollow_logs,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM user_operation_logs
          WHERE user_id = $1 AND operation = 17 AND operation_detail = $2",
    )
    .bind(u1)
    .bind(format!("unfollow:user_id={u2}"))
    .fetch_one(&pool)
    .await
    .expect("unfollow logs");
    assert_eq!(unfollow_logs, 1);
    // 物理削除されている(ADR-0009)
    let (follow_rows,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM follows WHERE follower_id = $1 AND followee_id = $2")
            .bind(u1)
            .bind(u2)
            .fetch_one(&pool)
            .await
            .expect("follow rows");
    assert_eq!(follow_rows, 0);

    // 相手別通知設定(ベル)
    assert!(repo.toggle(UserId(u1), UserId(u2), now).await.expect("bell on"));
    assert!(repo.is_enabled(UserId(u1), UserId(u2)).await.expect("bell check"));
    assert!(!repo.toggle(UserId(u1), UserId(u2), now).await.expect("bell off"));

    // 5. 通知一覧と既読化(返信通知で親投稿プレビューと返信本文が取れる)
    sqlx::query(
        "INSERT INTO notifications (to_user_id, actor_user_id, post_id, notification_kind, notification_detail, created_at)
         VALUES ($1, $2, $3, 3, 'コメント: 返信メッセージです', $4)",
    )
    .bind(u1)
    .bind(u2)
    .bind(p_reply)
    .bind(now + TimeDelta::seconds(25))
    .execute(&pool)
    .await
    .expect("reply notif");

    let (items1, marked1) =
        repo.list_and_mark_read(UserId(u1), NotificationFilter::All, 20, 0).await.expect("notifs1");
    assert_eq!(items1.len(), 1);
    assert!(!items1[0].was_read);
    assert_eq!(marked1, 1);
    assert_eq!(items1[0].target_post_id, Some(kamatta_backend::domain::post::PostId(p_public)));
    assert_eq!(items1[0].target_post_preview.as_deref(), Some("編集後の全体投稿"));
    assert_eq!(items1[0].reply_body.as_deref(), Some("返信メッセージです"));

    let (items2, marked2) =
        repo.list_and_mark_read(UserId(u1), NotificationFilter::All, 20, 0).await.expect("notifs2");
    assert!(items2[0].was_read);
    assert_eq!(marked2, 0);

    // 6. 通報の同時二重送信: 行ロック付き 1 Tx で 1 件だけ通り、もう 1 件は Conflict
    let input = CreateReportInput {
        target_type: ReportTargetType::Post,
        target_id: p_public,
        reason: ReportReason::Other,
        detail: Some("同時通報の検証".into()),
    };
    let (r1, r2) = tokio::join!(
        repo.create_report(UserId(u2), &input, now),
        repo.create_report(UserId(u2), &input, now)
    );
    let ok_count = [r1.is_ok(), r2.is_ok()].into_iter().filter(|b| *b).count();
    let conflict_count = [r1, r2]
        .into_iter()
        .filter(|r| matches!(r, Err(kamatta_backend::domain::error::DomainError::Conflict(_))))
        .count();
    assert_eq!(ok_count, 1);
    assert_eq!(conflict_count, 1);

    let (rep_cnt,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM reports").fetch_one(&pool).await.expect("rep count");
    assert_eq!(rep_cnt, 1);
    // 通報の操作ログ(種別 19)も同じ Tx で、通った 1 件の分だけ書かれている(ADR-0086 の形 1)
    let report_logs: Vec<(Option<String>,)> = sqlx::query_as(
        "SELECT operation_detail FROM user_operation_logs WHERE user_id = $1 AND operation = 19",
    )
    .bind(u2)
    .fetch_all(&pool)
    .await
    .expect("report logs");
    let (report_id,): (i64,) =
        sqlx::query_as("SELECT report_id FROM reports").fetch_one(&pool).await.expect("report id");
    assert_eq!(
        report_logs,
        vec![(Some(format!(
            "report_id={report_id},target_type=post,target_id={p_public},reason=7"
        )),)]
    );

    // 対応済み(status = 2)にすれば同じ対象を再通報できる(product-specs/通報.md)
    sqlx::query("UPDATE reports SET report_status = 2").execute(&pool).await.expect("resolve");
    let r3 = repo.create_report(UserId(u2), &input, now + TimeDelta::minutes(5)).await;
    assert!(r3.is_ok());

    // 入口から操作ログ(15・16・17・18・19)まで通す
    let _ = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/users/{u2}/follow"))
                .header(header::AUTHORIZATION, format!("Bearer {tok1}"))
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("res");
    let _ = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/users/{u2}/notification"))
                .header(header::AUTHORIZATION, format!("Bearer {tok1}"))
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("res");
    let res_rep = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/reports")
                .header(header::AUTHORIZATION, format!("Bearer {tok1}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "target_type": "user",
                        "target_id": u2,
                        "reason": 6,
                        "detail": null
                    })
                    .to_string(),
                ))
                .expect("req"),
        )
        .await
        .expect("res");
    assert_eq!(res_rep.status(), StatusCode::CREATED);

    let ops: Vec<(i32,)> = sqlx::query_as(
        "SELECT DISTINCT operation
           FROM user_operation_logs
          WHERE operation BETWEEN 15 AND 19
          ORDER BY operation ASC",
    )
    .fetch_all(&pool)
    .await
    .expect("ops");
    assert_eq!(ops, vec![(15,), (16,), (17,), (18,), (19,)]);
}

#[tokio::test]
#[ignore = "要 PostgreSQL(make test-db で実行)"]
async fn pg_events_sd19_sd22_ユーザー別イベント一覧は公開範囲と中止日と利用中ユーザーを守る() {
    use kamatta_backend::domain::department::DepartmentId;
    use kamatta_backend::domain::event::{
        CreateEventData, EventRepo, EventVenueType, EventVisibility,
    };
    use kamatta_backend::infra::pg_events::PgEventRepo;

    let pool = connect_test_db().await;
    sqlx::query(
        "TRUNCATE TABLE event_shares, event_likes, event_questions, event_announcements,
                        event_participations, event_visibility_targets, events,
                        profiles, users, google_accounts, departments
         RESTART IDENTITY CASCADE",
    )
    .execute(&pool)
    .await
    .expect("truncate");

    let now = Utc.with_ymd_and_hms(2026, 12, 17, 3, 0, 0).single().expect("now");

    let (dept1,): (i64,) = sqlx::query_as(
        "INSERT INTO departments (college, department_name) VALUES ('ITカレッジ', 'AI科') RETURNING department_id",
    )
    .fetch_one(&pool)
    .await
    .expect("dept1");
    let (dept2,): (i64,) = sqlx::query_as(
        "INSERT INTO departments (college, department_name) VALUES ('デザインカレッジ', 'デザイン科') RETURNING department_id",
    )
    .fetch_one(&pool)
    .await
    .expect("dept2");

    // 4 人: u1(学生・dept1), u2(学生・dept2), u3(教職員), u4(停止済み), u5(削除済み)
    let mut uids = Vec::new();
    for (idx, (utype, dept, status, deleted)) in [
        (1, Some(dept1), 1, false),
        (1, Some(dept2), 1, false),
        (2, None, 1, false),
        (1, Some(dept1), 2, false),
        (1, Some(dept1), 1, true),
    ]
    .into_iter()
    .enumerate()
    {
        let i = idx + 1;
        let sub = format!("prof-ev-u{i}");
        let (ga_id,): (i64,) = sqlx::query_as(
            "INSERT INTO google_accounts (google_sub, google_email, user_status, suspend_reason, suspended_at)
             VALUES ($1, $2, $3, CASE WHEN $3 = 2 THEN '規約違反' ELSE NULL END, CASE WHEN $3 = 2 THEN $4 ELSE NULL END)
             RETURNING google_account_id",
        )
        .bind(&sub)
        .bind(format!("a024c400{i}@g.neec.ac.jp"))
        .bind(status)
        .bind(now)
        .fetch_one(&pool)
        .await
        .expect("ga");
        let (uid,): (i64,) = sqlx::query_as(
            "INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, is_deleted, deleted_at, created_at)
             VALUES ($1, 1, $2, $3, true, $4, CASE WHEN $4 THEN $5 ELSE NULL END, $5)
             RETURNING user_id",
        )
        .bind(ga_id)
        .bind(utype)
        .bind(if utype == 1 { Some(format!("a024c400{i}")) } else { None })
        .bind(deleted)
        .bind(now)
        .fetch_one(&pool)
        .await
        .expect("u");
        sqlx::query(
            "INSERT INTO profiles (user_id, display_name, department_id) VALUES ($1, $2, $3)",
        )
        .bind(uid)
        .bind(format!("利用者{i}"))
        .bind(dept)
        .execute(&pool)
        .await
        .expect("p");
        uids.push(UserId(uid));
    }
    let (u1, u2, u3_staff, u4_suspended, u5_deleted) =
        (uids[0], uids[1], uids[2], uids[3], uids[4]);

    let repo = PgEventRepo::new(pool.clone());
    assert!(repo.is_active_user(u1).await.expect("u1 active"));
    assert!(!repo.is_active_user(u4_suspended).await.expect("u4 suspended"));
    assert!(!repo.is_active_user(u5_deleted).await.expect("u5 deleted"));
    assert!(!repo.is_active_user(UserId(99999)).await.expect("missing"));

    let make_data =
        |title: &str, starts: DateTime<Utc>, vis: EventVisibility, depts: Vec<DepartmentId>| {
            CreateEventData {
                title: title.into(),
                organizer_display_name: "主催者".into(),
                cover_image_path: None,
                starts_at: starts,
                ends_at: starts + TimeDelta::hours(2),
                doors_open_at: None,
                venue_type: EventVenueType::Online,
                facility_id: None,
                place: Some("https://meet.example/e".into()),
                visibility: vis,
                department_ids: depts,
                has_capacity: false,
                capacity: None,
                entry_deadline: None,
                description: None,
            }
        };

    // u1 主催: 学科1限定(2日後)
    let e_dept1 = repo
        .create_event(
            u1,
            &make_data(
                "学科1限定",
                now + TimeDelta::days(2),
                EventVisibility::SelectedDepartments,
                vec![DepartmentId(dept1)],
            ),
            now,
        )
        .await
        .expect("e_dept1");
    // u2 主催・全体公開(1日後)に u1 が参加
    let e_joined = repo
        .create_event(
            u2,
            &make_data(
                "参加中全体公開",
                now + TimeDelta::days(1),
                EventVisibility::WholeCampus,
                vec![],
            ),
            now,
        )
        .await
        .expect("e_joined");
    sqlx::query(
        "INSERT INTO event_participations (user_id, event_id, participation_status, applied_at)
         VALUES ($1, $2, 1, $3)",
    )
    .bind(u1.0)
    .bind(e_joined.0)
    .bind(now)
    .execute(&pool)
    .await
    .expect("join");

    // u1 主催・当日中止(残る) & 前日中止(消える) & 削除済み(消える)
    let e_cancel_today = repo
        .create_event(
            u1,
            &make_data("今日中止", now + TimeDelta::hours(2), EventVisibility::WholeCampus, vec![]),
            now,
        )
        .await
        .expect("e_cancel_today");
    repo.cancel_event(e_cancel_today, u1, "雨天", now).await.expect("cancel today");

    let e_cancel_past = repo
        .create_event(
            u1,
            &make_data("昨日中止", now - TimeDelta::days(1), EventVisibility::WholeCampus, vec![]),
            now - TimeDelta::days(2),
        )
        .await
        .expect("e_cancel_past");
    sqlx::query(
        "UPDATE events SET event_status = 2, cancel_reason = '過去中止', canceled_at = $2 WHERE event_id = $1",
    )
    .bind(e_cancel_past.0)
    .bind(now - TimeDelta::days(2))
    .execute(&pool)
    .await
    .expect("cancel past");

    let e_deleted = repo
        .create_event(
            u1,
            &make_data("削除済み", now + TimeDelta::days(3), EventVisibility::WholeCampus, vec![]),
            now,
        )
        .await
        .expect("e_deleted");
    sqlx::query("UPDATE events SET is_deleted = true, deleted_at = $2 WHERE event_id = $1")
        .bind(e_deleted.0)
        .bind(now)
        .execute(&pool)
        .await
        .expect("soft delete");

    // 主催でも参加中でもない 3 パターン(条件を外すと漏れて落ちることを確かめる)
    // 1. u2 主催・全体公開で u1 が参加していない
    let e_u2_unjoined = repo
        .create_event(
            u2,
            &make_data(
                "未参加の他者イベント",
                now + TimeDelta::hours(12),
                EventVisibility::WholeCampus,
                vec![],
            ),
            now,
        )
        .await
        .expect("e_u2_unjoined");

    // 2. u2 主催・全体公開で u1 の参加状態が取消(2)
    let e_u2_canceled_part = repo
        .create_event(
            u2,
            &make_data(
                "参加取消イベント",
                now + TimeDelta::hours(15),
                EventVisibility::WholeCampus,
                vec![],
            ),
            now,
        )
        .await
        .expect("e_u2_canceled_part");
    sqlx::query(
        "INSERT INTO event_participations (user_id, event_id, participation_status, applied_at)
         VALUES ($1, $2, 2, $3)",
    )
    .bind(u1.0)
    .bind(e_u2_canceled_part.0)
    .bind(now)
    .execute(&pool)
    .await
    .expect("canceled participation");

    // 3. u2 主催・全体公開で u1 の参加行が論理削除済み
    let e_u2_deleted_part = repo
        .create_event(
            u2,
            &make_data(
                "参加行削除済みイベント",
                now + TimeDelta::hours(18),
                EventVisibility::WholeCampus,
                vec![],
            ),
            now,
        )
        .await
        .expect("e_u2_deleted_part");
    sqlx::query(
        "INSERT INTO event_participations (user_id, event_id, participation_status, applied_at, is_deleted, deleted_at)
         VALUES ($1, $2, 1, $3, true, $3)",
    )
    .bind(u1.0)
    .bind(e_u2_deleted_part.0)
    .bind(now)
    .execute(&pool)
    .await
    .expect("deleted participation");

    let v1 = repo.find_viewer(u1).await.expect("v1").expect("some");
    let v2 = repo.find_viewer(u2).await.expect("v2").expect("some");
    let v3 = repo.find_viewer(u3_staff).await.expect("v3").expect("some");

    // u1 自身: 今日中止 → 参加中全体公開 → 学科1限定(昨日中止・削除済み・未参加・参加取消・参加行削除は出ない)
    let own = repo.list_user_events(u1, &v1, now, 20, 0).await.expect("own");
    let own_ids: Vec<_> = own.iter().map(|e| e.event_id).collect();
    assert_eq!(own_ids, vec![e_cancel_today, e_joined, e_dept1]);
    assert!(!own_ids.contains(&e_u2_unjoined));
    assert!(!own_ids.contains(&e_u2_canceled_part));
    assert!(!own_ids.contains(&e_u2_deleted_part));

    // limit / offset の 2 ページ目を確認する
    let page1 = repo.list_user_events(u1, &v1, now, 2, 0).await.expect("page1");
    assert_eq!(
        page1.iter().map(|e| e.event_id).collect::<Vec<_>>(),
        vec![e_cancel_today, e_joined]
    );
    let page2 = repo.list_user_events(u1, &v1, now, 2, 2).await.expect("page2");
    assert_eq!(page2.iter().map(|e| e.event_id).collect::<Vec<_>>(), vec![e_dept1]);

    // u2(他学科)から u1 を見る: 学科1限定イベントや u1 が参加していない u2 主催イベントは出ない
    let from_u2 = repo.list_user_events(u1, &v2, now, 20, 0).await.expect("from_u2");
    let from_u2_ids: Vec<_> = from_u2.iter().map(|e| e.event_id).collect();
    assert_eq!(from_u2_ids, vec![e_cancel_today, e_joined]);

    // 教職員(u3)から u1 を見る: 学科1限定も含めて 3 件すべて見える(未参加等の 3 件は出ない)
    let from_staff = repo.list_user_events(u1, &v3, now, 20, 0).await.expect("from_staff");
    let from_staff_ids: Vec<_> = from_staff.iter().map(|e| e.event_id).collect();
    assert_eq!(from_staff_ids, vec![e_cancel_today, e_joined, e_dept1]);
}

#[tokio::test]
#[ignore = "要 PostgreSQL(make test-db で実行)"]
async fn pg_events_sd19_sd22_プロフィールイベントは開催中と未来を昇順で過去を降順で返す() {
    use kamatta_backend::domain::event::{
        CreateEventData, EventRepo, EventVenueType, EventVisibility,
    };
    use kamatta_backend::infra::pg_events::PgEventRepo;

    let pool = connect_test_db().await;
    sqlx::query(
        "TRUNCATE TABLE event_questions, event_announcements, event_shares, event_likes,
                        event_participations, event_visibility_targets, events,
                        profiles, users, google_accounts, departments
         RESTART IDENTITY CASCADE",
    )
    .execute(&pool)
    .await
    .expect("truncate");

    let now = Utc.with_ymd_and_hms(2026, 12, 17, 3, 0, 0).single().expect("now");
    let (dept1,): (i64,) = sqlx::query_as(
        "INSERT INTO departments (college, department_name) VALUES ('ITカレッジ', 'AI科') RETURNING department_id",
    )
    .fetch_one(&pool)
    .await
    .expect("dept1");
    let (ga_id,): (i64,) = sqlx::query_as(
        "INSERT INTO google_accounts (google_sub, google_email, user_status)
         VALUES ('prof-order-u1', 'a024c4101@g.neec.ac.jp', 1)
         RETURNING google_account_id",
    )
    .fetch_one(&pool)
    .await
    .expect("ga");
    let (uid,): (i64,) = sqlx::query_as(
        "INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at)
         VALUES ($1, 1, 1, 'a024c4101', true, $2)
         RETURNING user_id",
    )
    .bind(ga_id)
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("u");
    sqlx::query(
        "INSERT INTO profiles (user_id, display_name, department_id) VALUES ($1, '主催者', $2)",
    )
    .bind(uid)
    .bind(dept1)
    .execute(&pool)
    .await
    .expect("p");
    let u1 = UserId(uid);

    let repo = PgEventRepo::new(pool.clone());
    let make_data = |title: String, starts: DateTime<Utc>, ends: DateTime<Utc>| CreateEventData {
        title,
        organizer_display_name: "主催者".into(),
        cover_image_path: None,
        starts_at: starts,
        ends_at: ends,
        doors_open_at: None,
        venue_type: EventVenueType::Online,
        facility_id: None,
        place: Some("https://meet.example/order".into()),
        visibility: EventVisibility::WholeCampus,
        department_ids: vec![],
        has_capacity: false,
        capacity: None,
        entry_deadline: None,
        description: None,
    };

    // 過去イベント 21 件(25日前〜5日前、すべて ends_at < now)
    // 古い順(starts_at ASC のみ)なら 1 ページ目(20件)がすべて過去で埋まり未来が出ない
    let mut past_ids_oldest_first = Vec::new();
    for days_ago in (5..=25).rev() {
        let starts = now - TimeDelta::days(days_ago);
        let id = repo
            .create_event(
                u1,
                &make_data(format!("過去{days_ago}日前"), starts, starts + TimeDelta::hours(2)),
                starts - TimeDelta::days(1),
            )
            .await
            .expect("past event");
        past_ids_oldest_first.push(id);
    }

    // 開催中イベント 1 件(starts_at < now <= ends_at)
    let e_ongoing = repo
        .create_event(
            u1,
            &make_data("開催中".into(), now - TimeDelta::hours(1), now + TimeDelta::hours(1)),
            now - TimeDelta::days(1),
        )
        .await
        .expect("ongoing");

    // 未来イベント 2 件(3日後を先に作り、1日後を後に作っても開始日時昇順になる)
    let e_future_later = repo
        .create_event(
            u1,
            &make_data(
                "3日後".into(),
                now + TimeDelta::days(3),
                now + TimeDelta::days(3) + TimeDelta::hours(2),
            ),
            now,
        )
        .await
        .expect("future later");
    let e_future_sooner = repo
        .create_event(
            u1,
            &make_data(
                "1日後".into(),
                now + TimeDelta::days(1),
                now + TimeDelta::days(1) + TimeDelta::hours(2),
            ),
            now,
        )
        .await
        .expect("future sooner");

    let v1 = repo.find_viewer(u1).await.expect("v1").expect("some");

    // 1 ページ目(20件): 開催中 → 1日後 → 3日後、続いて新しい過去から 17 件(5日前〜21日前)
    let page1 = repo.list_user_events(u1, &v1, now, 20, 0).await.expect("page1");
    let page1_ids: Vec<_> = page1.iter().map(|e| e.event_id).collect();
    let mut expected_page1 = vec![e_ongoing, e_future_sooner, e_future_later];
    let past_newest_first: Vec<_> = past_ids_oldest_first.iter().rev().copied().collect();
    expected_page1.extend_from_slice(&past_newest_first[..17]);
    assert_eq!(page1_ids, expected_page1);

    // 2 ページ目(残り 4 件): 22日前〜25日前が降順で返る
    let page2 = repo.list_user_events(u1, &v1, now, 20, 20).await.expect("page2");
    let page2_ids: Vec<_> = page2.iter().map(|e| e.event_id).collect();
    assert_eq!(page2_ids, past_newest_first[17..].to_vec());
}

#[tokio::test]
#[ignore = "make test-db が KAMATTA_TEST_DATABASE_URL を渡して実行する"]
async fn pg_イベント検索でカバー画像の保存先パスが取得できる() {
    let pool = connect_test_db().await;
    reset_all_user_tables(&pool).await;

    let now = Utc.with_ymd_and_hms(2026, 12, 18, 3, 0, 0).single().expect("now");
    sqlx::query(
        "INSERT INTO google_accounts (google_sub, google_email, user_status)
         VALUES ('ga-se-cov', 'a024c0901@g.neec.ac.jp', 1)",
    )
    .execute(&pool)
    .await
    .expect("ga");
    let ga_id: i64 = sqlx::query_scalar(
        "SELECT google_account_id FROM google_accounts WHERE google_sub = 'ga-se-cov'",
    )
    .fetch_one(&pool)
    .await
    .expect("ga_id");
    let uid: i64 = sqlx::query_scalar(
        "INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at)
         VALUES ($1, 1, 1, 'a024c0901', true, $2)
         RETURNING user_id",
    )
    .bind(ga_id)
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("uid");
    sqlx::query("INSERT INTO profiles (user_id, display_name) VALUES ($1, '検索 カバー確認')")
        .bind(uid)
        .execute(&pool)
        .await
        .expect("profile");
    sqlx::query(
        "INSERT INTO events (organizer_id, event_title, organizer_display_name, cover_image_url,
                             starts_at, ends_at, venue_type, event_place, visibility,
                             has_capacity, event_status, is_deleted, posted_at)
         VALUES ($1, 'カバー付き検索イベント', '検索 カバー確認', 'events/1/cover.png',
                 $2, $3, 2, '渋谷', 1, false, 1, false, $4)",
    )
    .bind(uid)
    .bind(now + TimeDelta::hours(2))
    .bind(now + TimeDelta::hours(4))
    .bind(now)
    .execute(&pool)
    .await
    .expect("event");

    let event_repo = PgEventRepo::new(pool.clone());
    let viewer = kamatta_backend::domain::post::PostViewer {
        user_id: UserId(uid),
        user_type: kamatta_backend::domain::user::UserType::Student,
        department_id: None,
    };
    let found = EventQueryRepo::search_visible_events(&event_repo, &viewer, "カバー付き", 10, 0)
        .await
        .expect("search_visible_events");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].cover_image_url.as_deref(), Some("events/1/cover.png"));
}

/// Issue #152 / ADR-0086 形 1: 投稿作成(sd04: 新規・下書き公開)と削除(sd41: 利用者・管理者)は
/// 操作ログが書けなければ本体変更もロールバックする。
#[tokio::test]
#[ignore = "要 PostgreSQL(make test-db で実行)"]
async fn pg_posts_投稿の作成と下書き公開と削除は操作ログの記録に失敗したら本体を残さない() {
    use kamatta_backend::domain::post::{
        CreatePostInput, PostRepo, PostVisibility, SaveDraftInput,
    };
    use kamatta_backend::infra::pg_posts::PgPostRepo;

    let pool = connect_test_db().await;
    reset_all_user_tables(&pool).await;
    let now = fixed_time();

    let uid = insert_user_with_profile(&pool, "sub-post-tx", now).await;
    let (admin_id,): (i64,) = sqlx::query_as(
        "INSERT INTO admins (admin_email, admin_name, admin_status, created_at)
         VALUES ('post-tx-admin@g.neec.ac.jp', '管理者', 1, $1)
         RETURNING admin_id",
    )
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("admin");

    let repo = PgPostRepo::new(pool.clone());
    // 失敗させる前に下書き 1 件と公開済み投稿 1 件(+コメント 1 件)を用意
    let draft = repo
        .save_draft(
            UserId(uid),
            &SaveDraftInput {
                draft_id: None,
                body: "下書き元の本文".into(),
                visibility: PostVisibility::WholeCampus,
                department_ids: vec![],
                place: None,
                poll_options: vec![],
            },
            now,
        )
        .await
        .expect("save draft")
        .expect("draft item");
    let existing_post_id = repo
        .publish_new_post(
            UserId(uid),
            &CreatePostInput {
                draft_id: None,
                body: "既存公開投稿".into(),
                visibility: PostVisibility::WholeCampus,
                department_ids: vec![],
                place: None,
                media: None,
                poll_options: vec![],
            },
            now,
        )
        .await
        .expect("existing post");

    // ユーザー操作ログ・管理者操作ログの INSERT を失敗させるトリガー
    sqlx::query(
        "CREATE OR REPLACE FUNCTION kamatta_test_fail_post_log() RETURNS trigger AS $$
         BEGIN RAISE EXCEPTION 'test: post operation log insert fails'; END;
         $$ LANGUAGE plpgsql",
    )
    .execute(&pool)
    .await
    .expect("fn");
    sqlx::query("DROP TRIGGER IF EXISTS kamatta_test_fail_post_ulog ON user_operation_logs")
        .execute(&pool)
        .await
        .expect("drop old ulog");
    sqlx::query("DROP TRIGGER IF EXISTS kamatta_test_fail_post_alog ON admin_operation_logs")
        .execute(&pool)
        .await
        .expect("drop old alog");
    sqlx::query(
        "CREATE TRIGGER kamatta_test_fail_post_ulog BEFORE INSERT ON user_operation_logs
         FOR EACH ROW EXECUTE FUNCTION kamatta_test_fail_post_log()",
    )
    .execute(&pool)
    .await
    .expect("ulog trigger");
    sqlx::query(
        "CREATE TRIGGER kamatta_test_fail_post_alog BEFORE INSERT ON admin_operation_logs
         FOR EACH ROW EXECUTE FUNCTION kamatta_test_fail_post_log()",
    )
    .execute(&pool)
    .await
    .expect("alog trigger");

    let new_res = repo
        .publish_new_post(
            UserId(uid),
            &CreatePostInput {
                draft_id: None,
                body: "残ってはいけない新規投稿".into(),
                visibility: PostVisibility::WholeCampus,
                department_ids: vec![],
                place: None,
                media: None,
                poll_options: vec!["A".into(), "B".into()],
            },
            now,
        )
        .await;
    let draft_res = repo
        .publish_draft_post(
            UserId(uid),
            draft.post_id,
            &CreatePostInput {
                draft_id: Some(draft.post_id),
                body: "公開失敗する本文".into(),
                visibility: PostVisibility::WholeCampus,
                department_ids: vec![],
                place: None,
                media: None,
                poll_options: vec![],
            },
            now,
        )
        .await;
    let user_del_res =
        repo.soft_delete_post(existing_post_id, Principal::User(UserId(uid)), now).await;
    let admin_del_res =
        repo.soft_delete_post(existing_post_id, Principal::Admin(AdminId(admin_id)), now).await;

    // 後片付けを先にする
    sqlx::query("DROP TRIGGER kamatta_test_fail_post_ulog ON user_operation_logs")
        .execute(&pool)
        .await
        .expect("drop ulog trigger");
    sqlx::query("DROP TRIGGER kamatta_test_fail_post_alog ON admin_operation_logs")
        .execute(&pool)
        .await
        .expect("drop alog trigger");
    sqlx::query("DROP FUNCTION kamatta_test_fail_post_log()")
        .execute(&pool)
        .await
        .expect("drop fn");

    assert!(new_res.is_err(), "ログ失敗なら新規投稿はエラー: {new_res:?}");
    assert!(draft_res.is_err(), "ログ失敗なら下書き公開はエラー: {draft_res:?}");
    assert!(user_del_res.is_err(), "ログ失敗なら利用者削除はエラー: {user_del_res:?}");
    assert!(admin_del_res.is_err(), "ログ失敗なら管理者削除はエラー: {admin_del_res:?}");

    // 失敗した新規投稿は残っておらず、下書きは下書きのまま、既存投稿も未削除のまま
    let rows: Vec<(i64, String, bool, bool)> = sqlx::query_as(
        "SELECT post_id, post_body, is_draft, is_deleted FROM posts ORDER BY post_id",
    )
    .fetch_all(&pool)
    .await
    .expect("posts");
    assert_eq!(
        rows,
        vec![
            (draft.post_id.0, "下書き元の本文".to_string(), true, false),
            (existing_post_id.0, "既存公開投稿".to_string(), false, false),
        ]
    );
    let (opt_cnt,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM poll_options").fetch_one(&pool).await.expect("opts");
    assert_eq!(opt_cnt, 0, "ロールバックされた新規投稿のアンケート選択肢も残らない");
    let (ulog_cnt,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM user_operation_logs")
        .fetch_one(&pool)
        .await
        .expect("ulogs");
    assert_eq!(ulog_cnt, 1, "失敗前の既存投稿作成ログ 1 件だけが残る");
    let (alog_cnt,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM admin_operation_logs")
        .fetch_one(&pool)
        .await
        .expect("alogs");
    assert_eq!(alog_cnt, 0);

    // トリガー解除後は下書き公開・管理者削除とも成功し、対応する操作ログが記録される
    repo.publish_draft_post(
        UserId(uid),
        draft.post_id,
        &CreatePostInput {
            draft_id: Some(draft.post_id),
            body: "公開された下書き".into(),
            visibility: PostVisibility::WholeCampus,
            department_ids: vec![],
            place: None,
            media: None,
            poll_options: vec![],
        },
        now,
    )
    .await
    .expect("publish ok")
    .expect("some draft");
    assert!(
        repo.soft_delete_post(existing_post_id, Principal::Admin(AdminId(admin_id)), now)
            .await
            .expect("admin delete ok")
    );
    let (ulog_cnt2, alog_cnt2): (i64, i64) = sqlx::query_as(
        "SELECT (SELECT COUNT(*) FROM user_operation_logs WHERE operation = 9),
                (SELECT COUNT(*) FROM admin_operation_logs WHERE operation = 10)",
    )
    .fetch_one(&pool)
    .await
    .expect("counts after ok");
    assert_eq!((ulog_cnt2, alog_cnt2), (2, 1));

    // 下書き公開のログは本人・種別 9・post_id まで正しく書かれる
    let publish_log: (i64, i32, Option<String>) = sqlx::query_as(
        "SELECT user_id, operation, operation_detail FROM user_operation_logs
          WHERE operation = 9 ORDER BY log_id DESC LIMIT 1",
    )
    .fetch_one(&pool)
    .await
    .expect("publish log");
    assert_eq!(publish_log, (uid, 9, Some(format!("post_id={}", draft.post_id.0))));

    // 利用者本人の削除が成功したら、種別 14・post_id のログが同じトランザクションで残る
    assert!(
        repo.soft_delete_post(draft.post_id, Principal::User(UserId(uid)), now)
            .await
            .expect("user delete ok")
    );
    let delete_log: (i64, i32, Option<String>) = sqlx::query_as(
        "SELECT user_id, operation, operation_detail FROM user_operation_logs
          WHERE operation = 14",
    )
    .fetch_one(&pool)
    .await
    .expect("user delete log");
    assert_eq!(delete_log, (uid, 14, Some(format!("post_id={}", draft.post_id.0))));
}

/// Issue #152 / ADR-0086 形 1: 施設利用予定の投稿(sd14)は操作ログが書けなければ予定も残さない。
#[tokio::test]
#[ignore = "要 PostgreSQL(make test-db で実行)"]
async fn pg_facility_use_plans_は操作ログの記録に失敗したら施設利用予定を残さない() {
    let pool = connect_test_db().await;
    reset_all_user_tables(&pool).await;
    sqlx::query(
        "TRUNCATE TABLE facility_use_plans, facilities, floors, buildings RESTART IDENTITY CASCADE",
    )
    .execute(&pool)
    .await
    .expect("truncate facilities");
    let now = fixed_time();

    let uid = insert_user_with_profile(&pool, "sub-fplan-tx", now).await;
    let (b1,): (i64,) = sqlx::query_as(
        "INSERT INTO buildings (building_name, map_position) VALUES ('3号館', 'x:10,y:20') RETURNING building_id",
    )
    .fetch_one(&pool)
    .await
    .expect("building");
    sqlx::query("INSERT INTO floors (building_id, floor_number) VALUES ($1, 3)")
        .bind(b1)
        .execute(&pool)
        .await
        .expect("floor");
    let (fid,): (i64,) = sqlx::query_as(
        "INSERT INTO facilities (building_id, floor_number, facility_name, facility_kind)
         VALUES ($1, 3, '305教室', 1) RETURNING facility_id",
    )
    .bind(b1)
    .fetch_one(&pool)
    .await
    .expect("facility");

    let repo = PgFacilityUsePlanRepo::new(pool.clone());
    let plan = NewFacilityUsePlan::new(
        UserId(uid),
        FacilityId(fid),
        now + TimeDelta::hours(1),
        now + TimeDelta::hours(2),
        "ロールバック検証",
    )
    .expect("valid plan");

    sqlx::query(
        "CREATE OR REPLACE FUNCTION kamatta_test_fail_fplan_log() RETURNS trigger AS $$
         BEGIN RAISE EXCEPTION 'test: facility use plan log insert fails'; END;
         $$ LANGUAGE plpgsql",
    )
    .execute(&pool)
    .await
    .expect("fn");
    sqlx::query("DROP TRIGGER IF EXISTS kamatta_test_fail_fplan_log ON user_operation_logs")
        .execute(&pool)
        .await
        .expect("drop old");
    sqlx::query(
        "CREATE TRIGGER kamatta_test_fail_fplan_log BEFORE INSERT ON user_operation_logs
         FOR EACH ROW EXECUTE FUNCTION kamatta_test_fail_fplan_log()",
    )
    .execute(&pool)
    .await
    .expect("trigger");

    let fail_res = repo.create(&plan, now).await;

    sqlx::query("DROP TRIGGER kamatta_test_fail_fplan_log ON user_operation_logs")
        .execute(&pool)
        .await
        .expect("drop trigger");
    sqlx::query("DROP FUNCTION kamatta_test_fail_fplan_log()")
        .execute(&pool)
        .await
        .expect("drop fn");

    assert!(fail_res.is_err(), "ログ失敗なら施設利用予定登録もエラー: {fail_res:?}");
    let (plans_cnt, logs_cnt): (i64, i64) = sqlx::query_as(
        "SELECT (SELECT COUNT(*) FROM facility_use_plans),
                (SELECT COUNT(*) FROM user_operation_logs)",
    )
    .fetch_one(&pool)
    .await
    .expect("counts");
    assert_eq!((plans_cnt, logs_cnt), (0, 0), "ログ失敗時は利用予定も残らない");

    // トリガー解除後は利用予定と操作ログ(種別 8)が両方 1 件ずつ残る
    let created = repo.create(&plan, now).await.expect("create ok");
    let log_row: (i64, i32, Option<String>) =
        sqlx::query_as("SELECT user_id, operation, operation_detail FROM user_operation_logs")
            .fetch_one(&pool)
            .await
            .expect("log row");
    assert_eq!(
        log_row,
        (
            uid,
            UserOperation::CreateFacilityUsePlan.code(),
            Some(format!("use_plan_id={},facility_id={}", created.use_plan_id.0, fid)),
        )
    );
}

/// Issue #152 / sd10-12〜14: イベント件数取得は公開範囲・中止開催日当日まで・参加中・主催者の所属絞り込みを実 DB で反映する。
#[tokio::test]
#[ignore = "要 PostgreSQL(make test-db で実行)"]
async fn pg_events_件数取得は公開範囲と中止期限と参加中と主催者所属フィルタを反映する() {
    use kamatta_backend::domain::department::DepartmentId;
    use kamatta_backend::domain::event::{EventFilter, EventRepo, EventViewer};
    use kamatta_backend::domain::user::UserType;

    let pool = connect_test_db().await;
    reset_all_user_tables(&pool).await;
    sqlx::query("TRUNCATE TABLE departments RESTART IDENTITY CASCADE")
        .execute(&pool)
        .await
        .expect("truncate depts");

    // 2026-12-17 15:00 JST = 2026-12-17T06:00:00Z
    let now = Utc.with_ymd_and_hms(2026, 12, 17, 6, 0, 0).single().expect("now");
    let (d1,): (i64,) = sqlx::query_as(
        "INSERT INTO departments (college, department_name) VALUES ('ITカレッジ', '情報処理科') RETURNING department_id",
    )
    .fetch_one(&pool)
    .await
    .expect("d1");
    let (d2,): (i64,) = sqlx::query_as(
        "INSERT INTO departments (college, department_name) VALUES ('デザインカレッジ', 'デザイン科') RETURNING department_id",
    )
    .fetch_one(&pool)
    .await
    .expect("d2");

    let u1 = insert_user_with_profile(&pool, "ev-cnt-u1", now - TimeDelta::days(5)).await;
    let u2 = insert_user_with_profile(&pool, "ev-cnt-u2", now - TimeDelta::days(5)).await;
    sqlx::query("UPDATE profiles SET department_id = $2, grade = 2 WHERE user_id = $1")
        .bind(u1)
        .bind(d1)
        .execute(&pool)
        .await
        .expect("p1");
    sqlx::query("UPDATE profiles SET department_id = $2, grade = 3 WHERE user_id = $1")
        .bind(u2)
        .bind(d2)
        .execute(&pool)
        .await
        .expect("p2");

    // 1. u1(IT・2年)の全体イベント(開催予定)
    let (ev_pub,): (i64,) = sqlx::query_as(
        "INSERT INTO events (organizer_id, event_title, organizer_display_name, starts_at, ends_at,
                             venue_type, event_place, visibility, has_capacity, event_status, posted_at)
         VALUES ($1, 'IT全体イベント', 'U1', $2, $3, 3, 'https://example.com', 1, false, 1, $4)
         RETURNING event_id",
    )
    .bind(u1)
    .bind(now + TimeDelta::hours(2))
    .bind(now + TimeDelta::hours(4))
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("ev_pub");

    // 2. u1 の d1 限定イベント
    let (ev_d1,): (i64,) = sqlx::query_as(
        "INSERT INTO events (organizer_id, event_title, organizer_display_name, starts_at, ends_at,
                             venue_type, event_place, visibility, has_capacity, event_status, posted_at)
         VALUES ($1, 'IT限定イベント', 'U1', $2, $3, 3, 'https://example.com', 2, false, 1, $4)
         RETURNING event_id",
    )
    .bind(u1)
    .bind(now + TimeDelta::hours(3))
    .bind(now + TimeDelta::hours(5))
    .bind(now)
    .fetch_one(&pool)
    .await
    .expect("ev_d1");
    sqlx::query("INSERT INTO event_visibility_targets (event_id, department_id) VALUES ($1, $2)")
        .bind(ev_d1)
        .bind(d1)
        .execute(&pool)
        .await
        .expect("evt");

    // 3. u2(デザイン・3年)の当日中止イベント(当日 JST 内なので数える)
    sqlx::query(
        "INSERT INTO events (organizer_id, event_title, organizer_display_name, starts_at, ends_at,
                             venue_type, event_place, visibility, has_capacity, event_status,
                             cancel_reason, canceled_at, posted_at)
         VALUES ($1, '当日中止', 'U2', $2, $3, 3, 'https://example.com', 1, false, 2, '雨天', $4, $4)",
    )
    .bind(u2)
    .bind(now + TimeDelta::hours(1))
    .bind(now + TimeDelta::hours(2))
    .bind(now)
    .execute(&pool)
    .await
    .expect("ev_cancel_today");

    // 4. u2 の昨日中止イベント(期限切れなので数えない)
    sqlx::query(
        "INSERT INTO events (organizer_id, event_title, organizer_display_name, starts_at, ends_at,
                             venue_type, event_place, visibility, has_capacity, event_status,
                             cancel_reason, canceled_at, posted_at)
         VALUES ($1, '昨日中止', 'U2', $2, $3, 3, 'https://example.com', 1, false, 2, '雨天', $4, $4)",
    )
    .bind(u2)
    .bind(now - TimeDelta::days(1))
    .bind(now - TimeDelta::hours(22))
    .bind(now - TimeDelta::days(2))
    .execute(&pool)
    .await
    .expect("ev_cancel_yesterday");

    // 5. u2 が ev_pub に参加
    sqlx::query(
        "INSERT INTO event_participations (user_id, event_id, participation_status, applied_at)
         VALUES ($1, $2, 1, $3)",
    )
    .bind(u2)
    .bind(ev_pub)
    .bind(now)
    .execute(&pool)
    .await
    .expect("part");

    let repo = PgEventRepo::new(pool.clone());
    let viewer_u1 = EventViewer {
        user_id: UserId(u1),
        user_type: UserType::Student,
        department_id: Some(DepartmentId(d1)),
        display_name: "U1".into(),
    };
    let viewer_u2 = EventViewer {
        user_id: UserId(u2),
        user_type: UserType::Student,
        department_id: Some(DepartmentId(d2)),
        display_name: "U2".into(),
    };

    // u1 には ev_pub + ev_d1 + 当日中止 の 3 件
    assert_eq!(
        repo.count_events(&viewer_u1, &EventFilter::default(), false, now).await.expect("u1"),
        3
    );
    // u2 には ev_pub + 当日中止 の 2 件(ev_d1 は範囲外、昨日中止は期限切れ)
    assert_eq!(
        repo.count_events(&viewer_u2, &EventFilter::default(), false, now).await.expect("u2"),
        2
    );
    // u2 の参加中のみ = ev_pub の 1 件
    assert_eq!(
        repo.count_events(&viewer_u2, &EventFilter::default(), true, now).await.expect("u2 part"),
        1
    );
    // カレッジ・学科・学年フィルタ
    let f_it = EventFilter::normalized(Some("ITカレッジ"), None, None).expect("f_it");
    assert_eq!(repo.count_events(&viewer_u1, &f_it, false, now).await.expect("it"), 2);
    assert_eq!(repo.count_events(&viewer_u2, &f_it, false, now).await.expect("it u2"), 1);
    let f_grade3 = EventFilter::normalized(None, None, Some(3)).expect("g3");
    assert_eq!(repo.count_events(&viewer_u1, &f_grade3, false, now).await.expect("g3"), 1);
    let f_d2 = EventFilter::normalized(None, Some(d2), None).expect("d2");
    assert_eq!(repo.count_events(&viewer_u1, &f_d2, false, now).await.expect("d2"), 1);
}

#[tokio::test]
#[ignore = "make test-db が KAMATTA_TEST_DATABASE_URL を渡して実行する"]
async fn pg_dm_過去メッセージをbefore_idでさかのぼりhas_moreと削除除外とafter_idを確認できる() {
    use kamatta_backend::domain::dm::{
        DirectMessageRepo, DirectMessageRoomRepo, DmMessageCursor, RoomMembers,
    };
    use kamatta_backend::infra::pg_dm::PgDmRepo;

    let pool = connect_test_db().await;
    reset_all_user_tables(&pool).await;
    let now = Utc.with_ymd_and_hms(2026, 12, 20, 3, 0, 0).single().expect("now");

    let mut uids = Vec::new();
    for (i, (sub, email, sn)) in [
        ("ga-dm-pg1", "a024c0911@g.neec.ac.jp", "a024c0911"),
        ("ga-dm-pg2", "a024c0912@g.neec.ac.jp", "a024c0912"),
    ]
    .into_iter()
    .enumerate()
    {
        let ga_id: i64 = sqlx::query_scalar(
            "INSERT INTO google_accounts (google_sub, google_email, user_status)
             VALUES ($1, $2, 1) RETURNING google_account_id",
        )
        .bind(sub)
        .bind(email)
        .fetch_one(&pool)
        .await
        .expect("ga");
        let uid: i64 = sqlx::query_scalar(
            "INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at)
             VALUES ($1, 1, 1, $2, true, $3) RETURNING user_id",
        )
        .bind(ga_id)
        .bind(sn)
        .bind(now)
        .fetch_one(&pool)
        .await
        .expect("uid");
        sqlx::query("INSERT INTO profiles (user_id, display_name) VALUES ($1, $2)")
            .bind(uid)
            .bind(format!("DMユーザ{}", i + 1))
            .execute(&pool)
            .await
            .expect("profile");
        uids.push(UserId(uid));
    }

    let dm_repo = PgDmRepo::new(pool.clone());
    let members = RoomMembers::new(uids[0], uids[1]).expect("members");
    let (access, created) = dm_repo.create_room(members, uids[0], now).await.expect("create_room");
    assert!(created);

    // 6 件作成し、3 件目を論理削除しておく
    let mut ids = Vec::new();
    for i in 1..=6 {
        let msg = dm_repo
            .create_message(
                access.room_id,
                if i % 2 == 1 { uids[0] } else { uids[1] },
                Some(&format!("m{i}")),
                None,
                now + TimeDelta::seconds(i),
            )
            .await
            .expect("create_message");
        ids.push(msg.message_id);
    }
    sqlx::query(
        "UPDATE direct_messages SET is_deleted = true, deleted_at = $2 WHERE direct_message_id = $1",
    )
    .bind(ids[2].0)
    .bind(now)
    .execute(&pool)
    .await
    .expect("soft delete m3");

    // 残り有効は [ids[0], ids[1], ids[3], ids[4], ids[5]] の 5 件
    // Latest limit=2 -> [ids[4], ids[5]], has_more=true
    let p1 =
        dm_repo.list_messages(access.room_id, DmMessageCursor::Latest, 2).await.expect("latest");
    assert_eq!(p1.messages.iter().map(|m| m.message_id).collect::<Vec<_>>(), vec![ids[4], ids[5]]);
    assert!(p1.has_more);

    // Before(ids[4]) limit=2 -> 論理削除された ids[2] を飛ばして [ids[1], ids[3]], has_more=true
    let p2 = dm_repo
        .list_messages(access.room_id, DmMessageCursor::Before(ids[4]), 2)
        .await
        .expect("before 1");
    assert_eq!(p2.messages.iter().map(|m| m.message_id).collect::<Vec<_>>(), vec![ids[1], ids[3]]);
    assert!(p2.has_more);

    // Before(ids[1]) limit=2 -> [ids[0]], has_more=false
    let p3 = dm_repo
        .list_messages(access.room_id, DmMessageCursor::Before(ids[1]), 2)
        .await
        .expect("before 2");
    assert_eq!(p3.messages.iter().map(|m| m.message_id).collect::<Vec<_>>(), vec![ids[0]]);
    assert!(!p3.has_more);

    // After(ids[3]) limit=1 -> [ids[4]], has_more=true
    let after1 = dm_repo
        .list_messages(access.room_id, DmMessageCursor::After(ids[3]), 1)
        .await
        .expect("after 1");
    assert_eq!(after1.messages.iter().map(|m| m.message_id).collect::<Vec<_>>(), vec![ids[4]]);
    assert!(after1.has_more);

    // After(ids[4]) limit=2 -> [ids[5]], has_more=false
    let after2 = dm_repo
        .list_messages(access.room_id, DmMessageCursor::After(ids[4]), 2)
        .await
        .expect("after 2");
    assert_eq!(after2.messages.iter().map(|m| m.message_id).collect::<Vec<_>>(), vec![ids[5]]);
    assert!(!after2.has_more);
}
