//! sd11 カレンダー・sd12 予定の追加・編集の全エンドポイントをルータ経由で通す統合テスト。
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use chrono::{DateTime, TimeZone, Utc};
use http_body_util::BodyExt;
use kamatta_backend::app::auth::AuthDeps;
use kamatta_backend::app::calendar::CalendarDeps;
use kamatta_backend::app::schedule_editor::ScheduleEditorDeps;
use kamatta_backend::domain::admin::{Admin, AdminRepo, AdminStatus};
use kamatta_backend::domain::auth::{IdTokenVerifier, IdentityClaims};
use kamatta_backend::domain::auto_login_token::{
    AdminId, AutoLoginToken, AutoLoginTokenRepo, Principal, TokenHash, TokenHasher,
};
use kamatta_backend::domain::calendar::{
    CalendarEventItem, CalendarPeriod, ScheduleId, UserScheduleItem, UserScheduleRepo,
    ValidatedScheduleInput, schedule_log_detail,
};
use kamatta_backend::domain::clock::Clock;
use kamatta_backend::domain::error::{DomainError, DomainResult};
use kamatta_backend::domain::event::EventQueryRepo;
use kamatta_backend::domain::google_account::{GoogleAccount, GoogleAccountId, GoogleAccountRepo};
use kamatta_backend::domain::user::{
    NewUser, SuspendedUserAccount, UserAccount, UserAccountState, UserId, UserRecord, UserRepo,
};
use kamatta_backend::domain::user_operation_log::{
    UserOperation, UserOperationLogEntry, UserOperationLogRepo,
};
use kamatta_backend::entry::calendar_router;
use kamatta_backend::infra::crypto::{CsprngTokenGenerator, Sha256TokenHasher};
use serde_json::{Value, json};
use tower::ServiceExt;

struct FixedClock(DateTime<Utc>);
impl Clock for FixedClock {
    fn now(&self) -> DateTime<Utc> {
        self.0
    }
}

struct UnusedVerifier;
#[async_trait]
impl IdTokenVerifier for UnusedVerifier {
    async fn verify(&self, _id_token: &str) -> DomainResult<IdentityClaims> {
        Err(DomainError::Unauthorized)
    }
}

#[derive(Default)]
struct Store {
    next_schedule_id: i64,
    tokens: HashMap<TokenHash, AutoLoginToken>,
    active_users: HashSet<UserId>,
    schedules: Vec<UserScheduleItem>,
    participating_ids: Vec<(UserId, i64)>,
    events: Vec<CalendarEventItem>,
    user_logs: Vec<(UserId, UserOperation, Option<String>)>,
}

#[derive(Clone)]
struct MemRepos(Arc<Mutex<Store>>);

#[async_trait]
impl GoogleAccountRepo for MemRepos {
    async fn find_by_id(&self, _id: GoogleAccountId) -> DomainResult<Option<GoogleAccount>> {
        Ok(None)
    }
    async fn find_by_sub(&self, _sub: &str) -> DomainResult<Option<GoogleAccount>> {
        Ok(None)
    }
    async fn insert(&self, _sub: &str, _email: &str) -> DomainResult<GoogleAccountId> {
        Ok(GoogleAccountId(101))
    }
    async fn insert_if_absent(&self, _sub: &str, _email: &str) -> DomainResult<GoogleAccountId> {
        Ok(GoogleAccountId(101))
    }
}

#[async_trait]
impl UserRepo for MemRepos {
    async fn find_state(&self, user_id: UserId) -> DomainResult<Option<UserAccountState>> {
        let s = self.0.lock().expect("lock");
        Ok(s.active_users.contains(&user_id).then_some(UserAccountState::Active))
    }
    async fn find_latest_by_google_account(
        &self,
        _google_account_id: GoogleAccountId,
    ) -> DomainResult<Option<UserAccount>> {
        Ok(None)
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
        Ok(Vec::new())
    }
    async fn unsuspend_by_user_id(&self, _user_id: UserId) -> DomainResult<bool> {
        Ok(false)
    }
}

#[async_trait]
impl AdminRepo for MemRepos {
    async fn find_status(&self, admin_id: AdminId) -> DomainResult<Option<AdminStatus>> {
        Ok((admin_id == AdminId(1)).then_some(AdminStatus::Active))
    }
    async fn find_by_id(&self, _admin_id: AdminId) -> DomainResult<Option<Admin>> {
        Ok(None)
    }
    async fn find_by_google_account(&self, _id: GoogleAccountId) -> DomainResult<Option<Admin>> {
        Ok(None)
    }
    async fn find_unlinked_by_email(&self, _email: &str) -> DomainResult<Option<Admin>> {
        Ok(None)
    }
    async fn exists_by_email(&self, _email: &str) -> DomainResult<bool> {
        Ok(false)
    }
    async fn list_all(&self) -> DomainResult<Vec<Admin>> {
        Ok(Vec::new())
    }
    async fn link_google_account(&self, _id: AdminId, _ga: GoogleAccountId) -> DomainResult<()> {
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

#[async_trait]
impl AutoLoginTokenRepo for MemRepos {
    async fn find_by_hash(&self, hash: &TokenHash) -> DomainResult<Option<AutoLoginToken>> {
        Ok(self.0.lock().expect("lock").tokens.get(hash).cloned())
    }
    async fn insert(&self, token: &AutoLoginToken) -> DomainResult<()> {
        self.0.lock().expect("lock").tokens.insert(token.token_hash.clone(), token.clone());
        Ok(())
    }
    async fn delete_by_hash(&self, hash: &TokenHash) -> DomainResult<()> {
        self.0.lock().expect("lock").tokens.remove(hash);
        Ok(())
    }
    async fn delete_all_by_user(&self, _user_id: UserId) -> DomainResult<()> {
        Ok(())
    }
}

#[async_trait]
impl UserOperationLogRepo for MemRepos {
    async fn record(
        &self,
        user_id: UserId,
        operation: UserOperation,
        detail: Option<&str>,
        _logged_at: DateTime<Utc>,
    ) -> DomainResult<()> {
        self.0.lock().expect("lock").user_logs.push((user_id, operation, detail.map(String::from)));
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

#[async_trait]
impl UserScheduleRepo for MemRepos {
    async fn list_by_period(
        &self,
        user_id: UserId,
        period: CalendarPeriod,
    ) -> DomainResult<Vec<UserScheduleItem>> {
        let s = self.0.lock().expect("lock");
        Ok(s.schedules
            .iter()
            .filter(|item| {
                item.user_id == user_id
                    && item.starts_at < period.to
                    && (item.ends_at > period.from || (item.all_day && item.ends_at >= period.from))
            })
            .cloned()
            .collect())
    }

    async fn list_upcoming(
        &self,
        user_id: UserId,
        jst_today_start_utc: DateTime<Utc>,
    ) -> DomainResult<Vec<UserScheduleItem>> {
        let s = self.0.lock().expect("lock");
        Ok(s.schedules
            .iter()
            .filter(|item| item.user_id == user_id && item.starts_at >= jst_today_start_utc)
            .cloned()
            .collect())
    }

    async fn find_owned(
        &self,
        user_id: UserId,
        schedule_id: ScheduleId,
    ) -> DomainResult<Option<UserScheduleItem>> {
        let s = self.0.lock().expect("lock");
        Ok(s.schedules
            .iter()
            .find(|item| item.user_id == user_id && item.schedule_id == schedule_id)
            .cloned())
    }

    async fn create(
        &self,
        user_id: UserId,
        input: &ValidatedScheduleInput,
        _now: DateTime<Utc>,
    ) -> DomainResult<UserScheduleItem> {
        let mut s = self.0.lock().expect("lock");
        s.next_schedule_id += 1;
        let item = UserScheduleItem {
            schedule_id: ScheduleId(s.next_schedule_id),
            user_id,
            title: input.title.clone(),
            category: input.category.code(),
            category_label: input.category.label().to_string(),
            starts_at: input.starts_at,
            ends_at: input.ends_at,
            all_day: input.all_day,
            place: input.place.clone(),
            memo: input.memo.clone(),
        };
        s.schedules.push(item.clone());
        // 本物と同じく、同じ書き込みで操作ログ 35 を残す
        s.user_logs.push((
            user_id,
            UserOperation::CreateSchedule,
            Some(schedule_log_detail(item.schedule_id)),
        ));
        Ok(item)
    }

    async fn update(
        &self,
        user_id: UserId,
        schedule_id: ScheduleId,
        input: &ValidatedScheduleInput,
        _now: DateTime<Utc>,
    ) -> DomainResult<Option<UserScheduleItem>> {
        let mut s = self.0.lock().expect("lock");
        let Some(item) = s
            .schedules
            .iter_mut()
            .find(|item| item.user_id == user_id && item.schedule_id == schedule_id)
        else {
            return Ok(None);
        };
        item.title = input.title.clone();
        item.category = input.category.code();
        item.category_label = input.category.label().to_string();
        item.starts_at = input.starts_at;
        item.ends_at = input.ends_at;
        item.all_day = input.all_day;
        item.place = input.place.clone();
        item.memo = input.memo.clone();
        let updated = item.clone();
        // 本物と同じく、更新できたときだけ同じ書き込みで操作ログ 36 を残す
        s.user_logs.push((
            user_id,
            UserOperation::UpdateSchedule,
            Some(schedule_log_detail(schedule_id)),
        ));
        Ok(Some(updated))
    }

    async fn delete(
        &self,
        user_id: UserId,
        schedule_id: ScheduleId,
        _now: DateTime<Utc>,
    ) -> DomainResult<bool> {
        let mut s = self.0.lock().expect("lock");
        let before = s.schedules.len();
        s.schedules.retain(|item| !(item.user_id == user_id && item.schedule_id == schedule_id));
        let deleted = s.schedules.len() < before;
        if deleted {
            // 本物と同じく、削除できたときだけ同じ書き込みで操作ログ 37 を残す
            s.user_logs.push((
                user_id,
                UserOperation::DeleteSchedule,
                Some(schedule_log_detail(schedule_id)),
            ));
        }
        Ok(deleted)
    }
}

#[async_trait]
impl EventQueryRepo for MemRepos {
    async fn list_visible_by_floor(
        &self,
        _building_id: kamatta_backend::domain::facility::BuildingId,
        _floor_number: i32,
        _viewer_id: UserId,
        _now: DateTime<Utc>,
    ) -> DomainResult<Vec<kamatta_backend::domain::facility::FloorEventItem>> {
        Ok(vec![])
    }

    async fn list_visible_outdoor(
        &self,
        _viewer_id: UserId,
        _now: DateTime<Utc>,
    ) -> DomainResult<Vec<kamatta_backend::domain::facility::FloorEventItem>> {
        Ok(vec![])
    }

    async fn list_admin_events(
        &self,
        _keyword: Option<&str>,
        _status: kamatta_backend::domain::admin_event::AdminEventStatusFilter,
        _now: DateTime<Utc>,
    ) -> DomainResult<Vec<kamatta_backend::domain::admin_event::AdminEventListItem>> {
        Ok(vec![])
    }

    async fn find_admin_event_detail(
        &self,
        _event_id: kamatta_backend::domain::admin_event::AdminEventId,
        _now: DateTime<Utc>,
    ) -> DomainResult<Option<kamatta_backend::domain::admin_event::AdminEventDetail>> {
        Ok(None)
    }

    async fn list_admin_calendar_events(
        &self,
        _range_start: DateTime<Utc>,
        _range_end: DateTime<Utc>,
        _now: DateTime<Utc>,
    ) -> DomainResult<Vec<kamatta_backend::domain::admin_event::AdminEventCalendarItem>> {
        Ok(vec![])
    }

    async fn list_participating_event_ids(&self, user_id: UserId) -> DomainResult<Vec<i64>> {
        let s = self.0.lock().expect("lock");
        Ok(s.participating_ids.iter().filter(|(u, _)| *u == user_id).map(|(_, eid)| *eid).collect())
    }

    async fn list_calendar_visible_by_ids_in_period(
        &self,
        event_ids: &[i64],
        _viewer_id: UserId,
        period: CalendarPeriod,
        _now: DateTime<Utc>,
    ) -> DomainResult<Vec<CalendarEventItem>> {
        let s = self.0.lock().expect("lock");
        Ok(s.events
            .iter()
            .filter(|e| {
                event_ids.contains(&e.event_id)
                    && e.starts_at < period.to
                    && e.ends_at > period.from
            })
            .cloned()
            .collect())
    }

    async fn list_calendar_visible_in_period(
        &self,
        _viewer_id: UserId,
        period: CalendarPeriod,
        _now: DateTime<Utc>,
    ) -> DomainResult<Vec<CalendarEventItem>> {
        let s = self.0.lock().expect("lock");
        Ok(s.events
            .iter()
            .filter(|e| e.starts_at < period.to && e.ends_at > period.from)
            .cloned()
            .collect())
    }

    async fn list_upcoming_user_events(
        &self,
        _viewer: &kamatta_backend::domain::post::PostViewer,
        _now: DateTime<Utc>,
    ) -> DomainResult<Vec<kamatta_backend::domain::search::NextScheduleCandidate>> {
        Ok(vec![])
    }

    async fn search_visible_events(
        &self,
        _viewer: &kamatta_backend::domain::post::PostViewer,
        _keyword: &str,
        _limit: i64,
        _offset: i64,
    ) -> DomainResult<Vec<kamatta_backend::domain::search::SearchEventItem>> {
        Ok(vec![])
    }

    async fn count_today_visible_events_by_facility(
        &self,
        _viewer: &kamatta_backend::domain::post::PostViewer,
        _facility_ids: &[kamatta_backend::domain::facility::FacilityId],
        _day_start_utc: DateTime<Utc>,
        _day_end_utc: DateTime<Utc>,
    ) -> DomainResult<HashMap<kamatta_backend::domain::facility::FacilityId, i64>> {
        Ok(HashMap::new())
    }
}

fn setup() -> (Router, Arc<Mutex<Store>>, String, String, String) {
    let now = Utc.with_ymd_and_hms(2026, 12, 17, 1, 0, 0).single().expect("valid");
    let store = Arc::new(Mutex::new(Store::default()));
    let user1_tok = "tok-user-1".to_string();
    let user2_tok = "tok-user-2".to_string();
    let admin_tok = "tok-admin-1".to_string();
    {
        let mut s = store.lock().expect("lock");
        let hasher = Sha256TokenHasher;
        s.active_users.insert(UserId(10));
        s.active_users.insert(UserId(20));
        let h1 = hasher.hash(&user1_tok);
        s.tokens.insert(h1.clone(), AutoLoginToken::issue(h1, Principal::User(UserId(10)), now));
        let h2 = hasher.hash(&user2_tok);
        s.tokens.insert(h2.clone(), AutoLoginToken::issue(h2, Principal::User(UserId(20)), now));
        let ha = hasher.hash(&admin_tok);
        s.tokens.insert(ha.clone(), AutoLoginToken::issue(ha, Principal::Admin(AdminId(1)), now));
        s.participating_ids.push((UserId(10), 100));
        s.events.push(CalendarEventItem {
            event_id: 100,
            event_title: "おすすめの本トーク会".into(),
            organizer_id: UserId(99),
            organizer_display_name: "図書委員".into(),
            starts_at: Utc.with_ymd_and_hms(2026, 12, 17, 4, 0, 0).single().expect("t"),
            ends_at: Utc.with_ymd_and_hms(2026, 12, 17, 5, 0, 0).single().expect("t"),
            venue_type: 1,
            facility_id: None,
            place: "3号館 3F 305".into(),
            event_status: 1,
            cancel_reason: None,
            is_participating: true,
            is_mine: false,
        });
        s.events.push(CalendarEventItem {
            event_id: 101,
            event_title: "オンライン交流会".into(),
            organizer_id: UserId(99),
            organizer_display_name: "学生会".into(),
            starts_at: Utc.with_ymd_and_hms(2026, 12, 18, 10, 0, 0).single().expect("t"),
            ends_at: Utc.with_ymd_and_hms(2026, 12, 18, 11, 0, 0).single().expect("t"),
            venue_type: 3,
            facility_id: None,
            place: "https://meet.example.com/abc".into(),
            event_status: 2,
            cancel_reason: Some("悪天候のため".into()),
            is_participating: false,
            is_mine: false,
        });
    }

    let repos = Arc::new(MemRepos(store.clone()));
    let clock = Arc::new(FixedClock(now));
    let auth = AuthDeps {
        verifier: Arc::new(UnusedVerifier),
        google_accounts: repos.clone(),
        users: repos.clone(),
        admins: repos.clone(),
        auto_login_tokens: repos.clone(),
        user_operation_logs: repos.clone(),
        clock: clock.clone(),
        token_generator: Arc::new(CsprngTokenGenerator),
        token_hasher: Arc::new(Sha256TokenHasher),
        allowed_hd: "g.neec.ac.jp".into(),
    };
    let calendar =
        CalendarDeps { schedules: repos.clone(), events: repos.clone(), clock: clock.clone() };
    let schedule_editor = ScheduleEditorDeps { schedules: repos, clock };
    (calendar_router(auth, calendar, schedule_editor), store, user1_tok, user2_tok, admin_tok)
}

async fn send(
    app: Router,
    method: Method,
    uri: &str,
    bearer: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut b = Request::builder().method(method).uri(uri);
    if let Some(tok) = bearer {
        b = b.header(header::AUTHORIZATION, format!("Bearer {tok}"));
    }
    let req = if let Some(v) = body {
        b.header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(v.to_string()))
            .expect("req")
    } else {
        b.body(Body::empty()).expect("req")
    };
    let res = app.oneshot(req).await.expect("res");
    let status = res.status();
    let bytes = res.into_body().collect().await.expect("body").to_bytes();
    let v: Value = serde_json::from_slice(&bytes).expect("json");
    (status, v)
}

#[tokio::test]
async fn カレンダーと予定の全エンドポイントが認証と作成更新削除と操作ログまで一貫して動く() {
    let (app, store, u1, u2, admin) = setup();
    let range_qs = "from=2026-11-30T15:00:00Z&to=2026-12-31T15:00:00Z";

    // 未認証 401・管理者トークン 403
    let (st, _) =
        send(app.clone(), Method::GET, &format!("/calendar/personal?{range_qs}"), None, None).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
    let (st, _) = send(
        app.clone(),
        Method::GET,
        &format!("/calendar/personal?{range_qs}"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    // 1. POST /calendar/schedules(作成 201)
    let (st, created) = send(
        app.clone(),
        Method::POST,
        "/calendar/schedules",
        Some(&u1),
        Some(json!({
            "title": "経済学入門 休講",
            "category": 1,
            "all_day": false,
            "starts_at": "2026-12-17T04:00:00Z",
            "ends_at": "2026-12-17T05:30:00Z",
            "place": "3号館 201",
            "memo": "来週レポート提出"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let sid = created["schedule_id"].as_i64().expect("id");
    assert_eq!(created["category"], 1);
    assert_eq!(created["category_label"], "授業");

    // 2. GET /calendar/schedules/{id}(本人 200 / 他人 404)
    let (st, fetched) =
        send(app.clone(), Method::GET, &format!("/calendar/schedules/{sid}"), Some(&u1), None)
            .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(fetched["title"], "経済学入門 休講");

    let (st, _) =
        send(app.clone(), Method::GET, &format!("/calendar/schedules/{sid}"), Some(&u2), None)
            .await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    // 3. GET /calendar/personal(自分の予定 1 + 参加イベント 1)
    let (st, personal) =
        send(app.clone(), Method::GET, &format!("/calendar/personal?{range_qs}"), Some(&u1), None)
            .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(personal["schedules"].as_array().expect("s").len(), 1);
    assert_eq!(personal["events"].as_array().expect("e").len(), 1);
    assert_eq!(personal["events"][0]["event_id"], 100);

    // 4. GET /calendar/all(公開範囲内のイベント 2 件)
    let (st, all) =
        send(app.clone(), Method::GET, &format!("/calendar/all?{range_qs}"), Some(&u1), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(all["events"].as_array().expect("e").len(), 2);

    // 5. PUT /calendar/schedules/{id}(終日 1 日へ更新 200 / 他人は 404)
    let (st, updated) = send(
        app.clone(),
        Method::PUT,
        &format!("/calendar/schedules/{sid}"),
        Some(&u1),
        Some(json!({
            "title": "レポート締切",
            "category": 2,
            "all_day": true,
            "starts_at": "2026-11-30T15:00:00Z",
            "ends_at": "2026-11-30T15:00:00Z",
            "place": null,
            "memo": "PDF提出"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(updated["title"], "レポート締切");
    assert_eq!(updated["all_day"], true);

    let (st, _) = send(
        app.clone(),
        Method::PUT,
        &format!("/calendar/schedules/{sid}"),
        Some(&u2),
        Some(json!({
            "title": "乗っ取り",
            "category": 6,
            "all_day": true,
            "starts_at": "2026-11-30T15:00:00Z",
            "ends_at": "2026-11-30T15:00:00Z",
            "place": null,
            "memo": null
        })),
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    // 1 日だけの終日予定が月初境界(starts_at == ends_at == from)で取得できる
    let (st, personal_after) =
        send(app.clone(), Method::GET, &format!("/calendar/personal?{range_qs}"), Some(&u1), None)
            .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(personal_after["schedules"].as_array().expect("s").len(), 1);

    // 6. DELETE /calendar/schedules/{id}(他人 404 → 本人 200 → 再削除 404)
    let (st, _) =
        send(app.clone(), Method::DELETE, &format!("/calendar/schedules/{sid}"), Some(&u2), None)
            .await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    let (st, del) =
        send(app.clone(), Method::DELETE, &format!("/calendar/schedules/{sid}"), Some(&u1), None)
            .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(del["deleted"], true);

    let (st, _) =
        send(app.clone(), Method::DELETE, &format!("/calendar/schedules/{sid}"), Some(&u1), None)
            .await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    // 操作ログ 35・36・37 が順に記録されている
    let logs = &store.lock().expect("lock").user_logs;
    assert_eq!(logs.len(), 3);
    assert_eq!(logs[0].1, UserOperation::CreateSchedule);
    assert_eq!(logs[1].1, UserOperation::UpdateSchedule);
    assert_eq!(logs[2].1, UserOperation::DeleteSchedule);
}

#[tokio::test]
async fn 不正なクエリと入力は400を返す() {
    let (app, _, u1, _, _) = setup();

    // from / to 欠落・不正形式・逆転
    let (st, _) = send(app.clone(), Method::GET, "/calendar/personal", Some(&u1), None).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let (st, _) = send(
        app.clone(),
        Method::GET,
        "/calendar/all?from=not-a-date&to=2026-12-31T15:00:00Z",
        Some(&u1),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let (st, _) = send(
        app.clone(),
        Method::GET,
        "/calendar/all?from=2026-12-31T15:00:00Z&to=2026-11-30T15:00:00Z",
        Some(&u1),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    // タイトル空・カテゴリ不正・終了 <= 開始
    let (st, _) = send(
        app.clone(),
        Method::POST,
        "/calendar/schedules",
        Some(&u1),
        Some(json!({
            "title": "   ",
            "category": 6,
            "all_day": false,
            "starts_at": "2026-12-17T04:00:00Z",
            "ends_at": "2026-12-17T05:00:00Z",
            "place": null,
            "memo": null
        })),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    let (st, _) = send(
        app.clone(),
        Method::POST,
        "/calendar/schedules",
        Some(&u1),
        Some(json!({
            "title": "ゼミ",
            "category": 99,
            "all_day": false,
            "starts_at": "2026-12-17T04:00:00Z",
            "ends_at": "2026-12-17T05:00:00Z",
            "place": null,
            "memo": null
        })),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    let (st, _) = send(
        app,
        Method::POST,
        "/calendar/schedules",
        Some(&u1),
        Some(json!({
            "title": "ゼミ",
            "category": 1,
            "all_day": false,
            "starts_at": "2026-12-17T05:00:00Z",
            "ends_at": "2026-12-17T05:00:00Z",
            "place": null,
            "memo": null
        })),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
}
