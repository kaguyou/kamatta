//! 入口から通すイベント機能(sd07・08・09・40・42)とカバー画像アップロードの全エンドポイント統合テスト。
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use chrono::{DateTime, TimeDelta, TimeZone, Utc};
use http_body_util::BodyExt;
use kamatta_backend::app::auth::AuthDeps;
use kamatta_backend::app::events::EventsDeps;
use kamatta_backend::domain::admin::{Admin, AdminRepo, AdminStatus};
use kamatta_backend::domain::admin_operation_log::{
    AdminOperation, AdminOperationLogEntry, AdminOperationLogRepo,
};
use kamatta_backend::domain::auth::{IdTokenVerifier, IdentityClaims};
use kamatta_backend::domain::auto_login_token::{
    AdminId, AutoLoginToken, AutoLoginTokenRepo, Principal, RawToken, TokenHash, TokenHasher,
};
use kamatta_backend::domain::clock::Clock;
use kamatta_backend::domain::department::{Department, DepartmentId, DepartmentRepo};
use kamatta_backend::domain::error::{DomainError, DomainResult};
use kamatta_backend::domain::event::{
    CreateEventData, EventAnnouncementId, EventAnnouncementItem, EventDeleteTarget, EventEditTx,
    EventFilter, EventId, EventJoinTx, EventLikeToggleOutcome, EventNotificationRepo,
    EventParticipationStatus, EventQuestionId, EventQuestionMeta, EventRepo,
    EventShareToggleOutcome, EventSort, EventStatus, EventVenueType, EventViewer, EventVisibility,
    LockedEventForEdit, LockedEventForJoin, NOTIFICATION_KIND_EVENT_REMINDER, StoredEventDetail,
    StoredEventListItem, StoredEventQuestion, TomorrowEventTarget, UpdateEventData,
    VisibleEventMeta,
};
use kamatta_backend::domain::facility::{Building, BuildingId, Facility, FacilityId, FacilityRepo};
use kamatta_backend::domain::google_account::{GoogleAccount, GoogleAccountId, GoogleAccountRepo};
use kamatta_backend::domain::user::{
    NewUser, SuspendedUserAccount, UserAccount, UserAccountState, UserId, UserRecord, UserRepo,
    UserType,
};
use kamatta_backend::domain::user_operation_log::{
    UserOperation, UserOperationLogEntry, UserOperationLogRepo,
};
use kamatta_backend::entry::{DevMediaStorage, events_router};
use kamatta_backend::infra::crypto::{CsprngTokenGenerator, Sha256TokenHasher};
use kamatta_backend::infra::local_storage::LocalDiskMediaStorage;
use serde_json::{Value, json};
use tower::ServiceExt;

fn fixed_now() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 17, 6, 0, 0).single().expect("valid")
}

struct FixedClock(DateTime<Utc>);
impl Clock for FixedClock {
    fn now(&self) -> DateTime<Utc> {
        self.0
    }
}

struct NoopVerifier;
#[async_trait]
impl IdTokenVerifier for NoopVerifier {
    async fn verify(&self, _id_token: &str) -> DomainResult<IdentityClaims> {
        Err(DomainError::Unauthorized)
    }
}

#[derive(Clone)]
struct MemEvent {
    id: EventId,
    organizer_id: UserId,
    organizer_display_name: String,
    title: String,
    cover_image_path: Option<String>,
    starts_at: DateTime<Utc>,
    ends_at: DateTime<Utc>,
    doors_open_at: Option<DateTime<Utc>>,
    venue_type: EventVenueType,
    facility_id: Option<FacilityId>,
    place: Option<String>,
    visibility: EventVisibility,
    dept_ids: Vec<DepartmentId>,
    has_capacity: bool,
    capacity: Option<i32>,
    entry_deadline: Option<DateTime<Utc>>,
    description: Option<String>,
    status: EventStatus,
    cancel_reason: Option<String>,
    canceled_at: Option<DateTime<Utc>>,
    like_count: i32,
    share_count: i32,
    is_deleted: bool,
    posted_at: DateTime<Utc>,
}

struct Store {
    tokens: HashMap<TokenHash, AutoLoginToken>,
    viewers: HashMap<UserId, EventViewer>,
    departments: Vec<Department>,
    facilities: HashMap<FacilityId, Facility>,
    events: Vec<MemEvent>,
    participations: HashMap<(UserId, EventId), EventParticipationStatus>,
    likes: HashSet<(UserId, EventId)>,
    shares: HashSet<(UserId, EventId)>,
    announcements: Vec<EventAnnouncementItem>,
    questions: Vec<(StoredEventQuestion, bool)>,
    notifications: Vec<(UserId, EventId, i32)>,
    sent_reminders: HashSet<(UserId, EventId)>,
    user_logs: Vec<(UserId, UserOperation)>,
    admin_logs: Vec<(AdminId, AdminOperation, i64)>,
    next_event_id: i64,
    next_ann_id: i64,
    next_q_id: i64,
}

#[derive(Clone)]
struct MemRepos(Arc<Mutex<Store>>);

impl MemRepos {
    fn to_stored(s: &Store, ev: &MemEvent, viewer_id: UserId) -> StoredEventListItem {
        let count = s
            .participations
            .iter()
            .filter(|((_, eid), st)| {
                *eid == ev.id && **st == EventParticipationStatus::Participating
            })
            .count() as i64;
        let fac = ev.facility_id.and_then(|fid| s.facilities.get(&fid));
        StoredEventListItem {
            event_id: ev.id,
            organizer_id: ev.organizer_id,
            organizer_display_name: ev.organizer_display_name.clone(),
            title: ev.title.clone(),
            cover_image_path: ev.cover_image_path.clone(),
            starts_at: ev.starts_at,
            ends_at: ev.ends_at,
            doors_open_at: ev.doors_open_at,
            venue_type: ev.venue_type,
            facility_id: ev.facility_id,
            facility_name: fac.map(|f| f.facility_name.clone()),
            building_id: fac.and_then(|f| f.building_id),
            building_name: fac.and_then(|f| f.building_id.map(|_| "1号館".into())),
            floor_number: fac.and_then(|f| f.floor_number),
            place: ev.place.clone(),
            visibility: ev.visibility,
            visibility_department_ids: ev.dept_ids.clone(),
            has_capacity: ev.has_capacity,
            capacity: ev.capacity,
            entry_deadline: ev.entry_deadline,
            description: ev.description.clone(),
            event_status: ev.status,
            cancel_reason: ev.cancel_reason.clone(),
            canceled_at: ev.canceled_at,
            like_count: ev.like_count,
            share_count: ev.share_count,
            liked_by_me: s.likes.contains(&(viewer_id, ev.id)),
            shared_by_me: s.shares.contains(&(viewer_id, ev.id)),
            participant_count: count,
            my_participation_status: s.participations.get(&(viewer_id, ev.id)).copied(),
            posted_at: ev.posted_at,
        }
    }
}

struct MemJoinTx(Arc<Mutex<Store>>);
#[async_trait]
impl EventJoinTx for MemJoinTx {
    async fn lock_visible_event(
        &mut self,
        event_id: EventId,
        viewer: &EventViewer,
    ) -> DomainResult<Option<LockedEventForJoin>> {
        let s = self.0.lock().expect("lock");
        Ok(s.events.iter().find(|e| e.id == event_id && !e.is_deleted).and_then(|e| {
            if viewer.can_view(e.organizer_id, e.visibility, &e.dept_ids) {
                Some(LockedEventForJoin {
                    event_id: e.id,
                    organizer_id: e.organizer_id,
                    title: e.title.clone(),
                    starts_at: e.starts_at,
                    entry_deadline: e.entry_deadline,
                    event_status: e.status,
                    has_capacity: e.has_capacity,
                    capacity: e.capacity,
                })
            } else {
                None
            }
        }))
    }
    async fn find_my_participation(
        &mut self,
        event_id: EventId,
        user_id: UserId,
    ) -> DomainResult<Option<EventParticipationStatus>> {
        Ok(self.0.lock().expect("lock").participations.get(&(user_id, event_id)).copied())
    }
    async fn count_participants(&mut self, event_id: EventId) -> DomainResult<i64> {
        let s = self.0.lock().expect("lock");
        Ok(s.participations
            .iter()
            .filter(|((_, eid), st)| {
                *eid == event_id && **st == EventParticipationStatus::Participating
            })
            .count() as i64)
    }
    async fn upsert_participation(
        &mut self,
        event_id: EventId,
        user_id: UserId,
        _applied_at: DateTime<Utc>,
    ) -> DomainResult<bool> {
        let mut s = self.0.lock().expect("lock");
        if s.participations.get(&(user_id, event_id))
            == Some(&EventParticipationStatus::Participating)
        {
            return Ok(false);
        }
        s.participations.insert((user_id, event_id), EventParticipationStatus::Participating);
        Ok(true)
    }
    async fn commit(self: Box<Self>) -> DomainResult<()> {
        Ok(())
    }
}

struct MemEditTx(Arc<Mutex<Store>>);
#[async_trait]
impl EventEditTx for MemEditTx {
    async fn lock_event_for_edit(
        &mut self,
        event_id: EventId,
    ) -> DomainResult<Option<LockedEventForEdit>> {
        let s = self.0.lock().expect("lock");
        Ok(s.events.iter().find(|e| e.id == event_id && !e.is_deleted).map(|e| {
            LockedEventForEdit {
                event_id: e.id,
                organizer_id: e.organizer_id,
                title: e.title.clone(),
                cover_image_path: e.cover_image_path.clone(),
                starts_at: e.starts_at,
                ends_at: e.ends_at,
                doors_open_at: e.doors_open_at,
                venue_type: e.venue_type,
                facility_id: e.facility_id,
                place: e.place.clone(),
                visibility: e.visibility,
                visibility_department_ids: e.dept_ids.clone(),
                has_capacity: e.has_capacity,
                capacity: e.capacity,
                event_status: e.status,
            }
        }))
    }
    async fn count_participants(&mut self, event_id: EventId) -> DomainResult<i64> {
        let s = self.0.lock().expect("lock");
        Ok(s.participations
            .iter()
            .filter(|((_, eid), st)| {
                *eid == event_id && **st == EventParticipationStatus::Participating
            })
            .count() as i64)
    }
    async fn update_event(
        &mut self,
        event_id: EventId,
        organizer_id: UserId,
        input: &UpdateEventData,
    ) -> DomainResult<bool> {
        let mut s = self.0.lock().expect("lock");
        let Some(e) = s.events.iter_mut().find(|e| {
            e.id == event_id
                && !e.is_deleted
                && e.organizer_id == organizer_id
                && e.status == EventStatus::Scheduled
        }) else {
            return Ok(false);
        };
        e.title = input.title.clone();
        e.organizer_display_name = input.organizer_display_name.clone();
        e.cover_image_path = input.cover_image_path.clone();
        e.starts_at = input.starts_at;
        e.ends_at = input.ends_at;
        e.doors_open_at = input.doors_open_at;
        e.venue_type = input.venue_type;
        e.facility_id = input.facility_id;
        e.place = input.place.clone();
        e.visibility = input.visibility;
        e.dept_ids = input.department_ids.clone();
        e.capacity = input.capacity;
        e.entry_deadline = input.entry_deadline;
        e.description = input.description.clone();
        Ok(true)
    }
    async fn commit(self: Box<Self>) -> DomainResult<()> {
        Ok(())
    }
}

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
        Ok(s.viewers.contains_key(&user_id).then_some(UserAccountState::Active))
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
        Ok((admin_id == AdminId(10)).then_some(AdminStatus::Active))
    }
    async fn find_by_id(&self, admin_id: AdminId) -> DomainResult<Option<Admin>> {
        if admin_id == AdminId(10) {
            return Ok(Some(Admin {
                admin_id,
                google_account_id: Some(GoogleAccountId(101)),
                admin_email: "dev-admin@g.neec.ac.jp".into(),
                admin_name: "管理者".into(),
                image_url: None,
                admin_status: AdminStatus::Active,
                created_at: fixed_now(),
                last_login_at: None,
            }));
        }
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
        _detail: Option<&str>,
        _logged_at: DateTime<Utc>,
    ) -> DomainResult<()> {
        self.0.lock().expect("lock").user_logs.push((user_id, operation));
        Ok(())
    }
    async fn list_recent(&self, _l: i64, _o: i64) -> DomainResult<Vec<UserOperationLogEntry>> {
        Ok(vec![])
    }
}

#[async_trait]
impl AdminOperationLogRepo for MemRepos {
    async fn record(
        &self,
        admin_id: AdminId,
        operation: AdminOperation,
        target_id: i64,
        _detail: Option<&str>,
        _logged_at: DateTime<Utc>,
    ) -> DomainResult<()> {
        self.0.lock().expect("lock").admin_logs.push((admin_id, operation, target_id));
        Ok(())
    }
    async fn list_recent(&self, _l: i64, _o: i64) -> DomainResult<Vec<AdminOperationLogEntry>> {
        Ok(vec![])
    }
}

#[async_trait]
impl DepartmentRepo for MemRepos {
    async fn find_by_student_number(&self, _sn: &str) -> DomainResult<Option<DepartmentId>> {
        Ok(None)
    }
    async fn list_all(&self) -> DomainResult<Vec<Department>> {
        Ok(self.0.lock().expect("lock").departments.clone())
    }
    async fn existing_ids(&self, ids: &[DepartmentId]) -> DomainResult<Vec<DepartmentId>> {
        let s = self.0.lock().expect("lock");
        Ok(ids
            .iter()
            .copied()
            .filter(|id| s.departments.iter().any(|d| d.department_id == *id))
            .collect())
    }
}

#[async_trait]
impl FacilityRepo for MemRepos {
    async fn list_buildings(&self) -> DomainResult<Vec<Building>> {
        Ok(vec![])
    }
    async fn find_building(&self, _id: BuildingId) -> DomainResult<Option<Building>> {
        Ok(None)
    }
    async fn list_floors(&self, _id: BuildingId) -> DomainResult<Vec<i32>> {
        Ok(vec![])
    }
    async fn floor_exists(&self, _id: BuildingId, _f: i32) -> DomainResult<bool> {
        Ok(false)
    }
    async fn list_shared_facilities(&self, _id: BuildingId) -> DomainResult<Vec<Facility>> {
        Ok(vec![])
    }
    async fn list_floor_use_plan_facilities(
        &self,
        _id: BuildingId,
        _f: i32,
    ) -> DomainResult<Vec<Facility>> {
        Ok(vec![])
    }
    async fn list_outdoor_facilities(&self) -> DomainResult<Vec<Facility>> {
        Ok(vec![])
    }
    async fn find_facility(&self, id: FacilityId) -> DomainResult<Option<Facility>> {
        Ok(self.0.lock().expect("lock").facilities.get(&id).cloned())
    }
}

#[async_trait]
impl EventRepo for MemRepos {
    async fn find_viewer(&self, user_id: UserId) -> DomainResult<Option<EventViewer>> {
        Ok(self.0.lock().expect("lock").viewers.get(&user_id).cloned())
    }
    async fn is_active_user(&self, user_id: UserId) -> DomainResult<bool> {
        Ok(self.0.lock().expect("lock").viewers.contains_key(&user_id))
    }
    async fn list_events(
        &self,
        viewer: &EventViewer,
        _filter: &EventFilter,
        _sort: EventSort,
        participating_only: bool,
        _now: DateTime<Utc>,
        limit: i64,
        offset: i64,
    ) -> DomainResult<Vec<StoredEventListItem>> {
        let s = self.0.lock().expect("lock");
        Ok(s.events
            .iter()
            .filter(|e| !e.is_deleted)
            .filter(|e| viewer.can_view(e.organizer_id, e.visibility, &e.dept_ids))
            .filter(|e| {
                !participating_only
                    || s.participations.get(&(viewer.user_id, e.id))
                        == Some(&EventParticipationStatus::Participating)
            })
            .skip(offset as usize)
            .take(limit as usize)
            .map(|e| Self::to_stored(&s, e, viewer.user_id))
            .collect())
    }
    async fn count_events(
        &self,
        viewer: &EventViewer,
        filter: &EventFilter,
        participating_only: bool,
        _now: DateTime<Utc>,
    ) -> DomainResult<i64> {
        let s = self.0.lock().expect("lock");
        let count = s
            .events
            .iter()
            .filter(|e| !e.is_deleted)
            .filter(|e| viewer.can_view(e.organizer_id, e.visibility, &e.dept_ids))
            .filter(|e| {
                !participating_only
                    || s.participations.get(&(viewer.user_id, e.id))
                        == Some(&EventParticipationStatus::Participating)
            })
            .filter(|e| match filter.department_id {
                None => true,
                Some(dept_id) => {
                    s.viewers.get(&e.organizer_id).and_then(|v| v.department_id) == Some(dept_id)
                }
            })
            .count() as i64;
        Ok(count)
    }
    async fn list_user_events(
        &self,
        target_user_id: UserId,
        viewer: &EventViewer,
        now: DateTime<Utc>,
        limit: i64,
        offset: i64,
    ) -> DomainResult<Vec<StoredEventListItem>> {
        let s = self.0.lock().expect("lock");
        let mut items: Vec<_> = s
            .events
            .iter()
            .filter(|e| !e.is_deleted)
            .filter(|e| viewer.can_view(e.organizer_id, e.visibility, &e.dept_ids))
            .filter(|e| {
                e.organizer_id == target_user_id
                    || s.participations.get(&(target_user_id, e.id))
                        == Some(&EventParticipationStatus::Participating)
            })
            .map(|e| Self::to_stored(&s, e, viewer.user_id))
            .collect();
        items.sort_by(|a, b| {
            let a_past = a.ends_at < now;
            let b_past = b.ends_at < now;
            a_past
                .cmp(&b_past)
                .then_with(|| {
                    if a_past {
                        b.starts_at.cmp(&a.starts_at)
                    } else {
                        a.starts_at.cmp(&b.starts_at)
                    }
                })
                .then_with(|| a.event_id.0.cmp(&b.event_id.0))
        });
        Ok(items.into_iter().skip(offset as usize).take(limit as usize).collect())
    }
    async fn find_visible_event_detail(
        &self,
        event_id: EventId,
        viewer: &EventViewer,
    ) -> DomainResult<Option<StoredEventDetail>> {
        let s = self.0.lock().expect("lock");
        let Some(e) = s.events.iter().find(|e| e.id == event_id && !e.is_deleted) else {
            return Ok(None);
        };
        if !viewer.can_view(e.organizer_id, e.visibility, &e.dept_ids) {
            return Ok(None);
        }
        Ok(Some(StoredEventDetail {
            event: Self::to_stored(&s, e, viewer.user_id),
            announcements: s
                .announcements
                .iter()
                .filter(|a| a.event_id == event_id)
                .cloned()
                .collect(),
            questions: s
                .questions
                .iter()
                .filter(|(q, del)| q.event_id == event_id && !*del)
                .map(|(q, _)| q.clone())
                .collect(),
        }))
    }
    async fn find_visible_event_meta(
        &self,
        event_id: EventId,
        viewer: &EventViewer,
    ) -> DomainResult<Option<VisibleEventMeta>> {
        let s = self.0.lock().expect("lock");
        Ok(s.events.iter().find(|e| e.id == event_id && !e.is_deleted).and_then(|e| {
            if viewer.can_view(e.organizer_id, e.visibility, &e.dept_ids) {
                Some(VisibleEventMeta {
                    event_id: e.id,
                    organizer_id: e.organizer_id,
                    title: e.title.clone(),
                    starts_at: e.starts_at,
                    event_status: e.status,
                    has_capacity: e.has_capacity,
                    capacity: e.capacity,
                })
            } else {
                None
            }
        }))
    }
    async fn create_event(
        &self,
        organizer_id: UserId,
        input: &CreateEventData,
        now: DateTime<Utc>,
    ) -> DomainResult<EventId> {
        let mut s = self.0.lock().expect("lock");
        let id = EventId(s.next_event_id);
        s.next_event_id += 1;
        s.events.push(MemEvent {
            id,
            organizer_id,
            organizer_display_name: input.organizer_display_name.clone(),
            title: input.title.clone(),
            cover_image_path: input.cover_image_path.clone(),
            starts_at: input.starts_at,
            ends_at: input.ends_at,
            doors_open_at: input.doors_open_at,
            venue_type: input.venue_type,
            facility_id: input.facility_id,
            place: input.place.clone(),
            visibility: input.visibility,
            dept_ids: input.department_ids.clone(),
            has_capacity: input.has_capacity,
            capacity: input.capacity,
            entry_deadline: input.entry_deadline,
            description: input.description.clone(),
            status: EventStatus::Scheduled,
            cancel_reason: None,
            canceled_at: None,
            like_count: 0,
            share_count: 0,
            is_deleted: false,
            posted_at: now,
        });
        Ok(id)
    }
    async fn begin_join(&self) -> DomainResult<Box<dyn EventJoinTx>> {
        Ok(Box::new(MemJoinTx(self.0.clone())))
    }
    async fn begin_edit(&self) -> DomainResult<Box<dyn EventEditTx>> {
        Ok(Box::new(MemEditTx(self.0.clone())))
    }
    async fn cancel_participation(
        &self,
        event_id: EventId,
        user_id: UserId,
    ) -> DomainResult<(bool, i64)> {
        let mut s = self.0.lock().expect("lock");
        let updated = if s.participations.get(&(user_id, event_id))
            == Some(&EventParticipationStatus::Participating)
        {
            s.participations.insert((user_id, event_id), EventParticipationStatus::Canceled);
            true
        } else {
            false
        };
        let count = s
            .participations
            .iter()
            .filter(|((_, eid), st)| {
                *eid == event_id && **st == EventParticipationStatus::Participating
            })
            .count() as i64;
        Ok((updated, count))
    }
    async fn toggle_like(
        &self,
        user_id: UserId,
        event_id: EventId,
        _now: DateTime<Utc>,
    ) -> DomainResult<EventLikeToggleOutcome> {
        let mut s = self.0.lock().expect("lock");
        let liked = if s.likes.remove(&(user_id, event_id)) {
            false
        } else {
            s.likes.insert((user_id, event_id));
            true
        };
        let e = s.events.iter_mut().find(|e| e.id == event_id).expect("ev");
        e.like_count = if liked { e.like_count + 1 } else { (e.like_count - 1).max(0) };
        Ok(EventLikeToggleOutcome { event_id, liked, like_count: e.like_count })
    }
    async fn toggle_share(
        &self,
        user_id: UserId,
        event_id: EventId,
        _now: DateTime<Utc>,
    ) -> DomainResult<EventShareToggleOutcome> {
        let mut s = self.0.lock().expect("lock");
        let shared = if s.shares.remove(&(user_id, event_id)) {
            false
        } else {
            s.shares.insert((user_id, event_id));
            true
        };
        let e = s.events.iter_mut().find(|e| e.id == event_id).expect("ev");
        e.share_count = if shared { e.share_count + 1 } else { (e.share_count - 1).max(0) };
        Ok(EventShareToggleOutcome { event_id, shared, share_count: e.share_count })
    }
    async fn create_announcement(
        &self,
        event_id: EventId,
        author_id: UserId,
        body: &str,
        now: DateTime<Utc>,
    ) -> DomainResult<EventAnnouncementItem> {
        let mut s = self.0.lock().expect("lock");
        let id = EventAnnouncementId(s.next_ann_id);
        s.next_ann_id += 1;
        let item = EventAnnouncementItem {
            announcement_id: id,
            event_id,
            author_id,
            author_display_name: "主催".into(),
            body: body.into(),
            posted_at: now,
        };
        s.announcements.insert(0, item.clone());
        Ok(item)
    }
    async fn list_active_participant_ids(&self, event_id: EventId) -> DomainResult<Vec<UserId>> {
        let s = self.0.lock().expect("lock");
        Ok(s.participations
            .iter()
            .filter(|((_, eid), st)| {
                *eid == event_id && **st == EventParticipationStatus::Participating
            })
            .map(|((uid, _), _)| *uid)
            .collect())
    }
    async fn create_question(
        &self,
        event_id: EventId,
        author_id: UserId,
        reply_to_id: Option<EventQuestionId>,
        body: &str,
        now: DateTime<Utc>,
    ) -> DomainResult<StoredEventQuestion> {
        let mut s = self.0.lock().expect("lock");
        let id = EventQuestionId(s.next_q_id);
        s.next_q_id += 1;
        let item = StoredEventQuestion {
            question_id: id,
            event_id,
            reply_to_id,
            author_id,
            author_display_name: "質問者".into(),
            body: body.into(),
            posted_at: now,
        };
        s.questions.push((item.clone(), false));
        Ok(item)
    }
    async fn find_question(
        &self,
        event_id: EventId,
        question_id: EventQuestionId,
    ) -> DomainResult<Option<EventQuestionMeta>> {
        let s = self.0.lock().expect("lock");
        Ok(s.questions
            .iter()
            .find(|(q, del)| q.event_id == event_id && q.question_id == question_id && !*del)
            .map(|(q, _)| EventQuestionMeta {
                question_id: q.question_id,
                event_id: q.event_id,
                reply_to_id: q.reply_to_id,
                author_id: q.author_id,
            }))
    }
    async fn soft_delete_question(
        &self,
        event_id: EventId,
        question_id: EventQuestionId,
        _deleted_at: DateTime<Utc>,
    ) -> DomainResult<bool> {
        let mut s = self.0.lock().expect("lock");
        let mut hit = false;
        for (q, del) in &mut s.questions {
            if q.event_id == event_id
                && !*del
                && (q.question_id == question_id || q.reply_to_id == Some(question_id))
            {
                *del = true;
                hit = true;
            }
        }
        Ok(hit)
    }
    async fn cancel_event(
        &self,
        event_id: EventId,
        organizer_id: UserId,
        cancel_reason: &str,
        canceled_at: DateTime<Utc>,
    ) -> DomainResult<bool> {
        let mut s = self.0.lock().expect("lock");
        let Some(e) = s.events.iter_mut().find(|e| {
            e.id == event_id
                && e.organizer_id == organizer_id
                && !e.is_deleted
                && e.status == EventStatus::Scheduled
        }) else {
            return Ok(false);
        };
        e.status = EventStatus::Canceled;
        e.cancel_reason = Some(cancel_reason.into());
        e.canceled_at = Some(canceled_at);
        Ok(true)
    }
    async fn find_event_for_delete(
        &self,
        event_id: EventId,
    ) -> DomainResult<Option<EventDeleteTarget>> {
        let s = self.0.lock().expect("lock");
        Ok(s.events.iter().find(|e| e.id == event_id && !e.is_deleted).map(|e| EventDeleteTarget {
            event_id: e.id,
            organizer_id: e.organizer_id,
            title: e.title.clone(),
            starts_at: e.starts_at,
            event_status: e.status,
            visibility: e.visibility,
            visibility_department_ids: e.dept_ids.clone(),
        }))
    }
    async fn soft_delete_event(
        &self,
        event_id: EventId,
        _deleted_at: DateTime<Utc>,
    ) -> DomainResult<Option<Vec<UserId>>> {
        let mut s = self.0.lock().expect("lock");
        let Some(pos) = s.events.iter().position(|e| e.id == event_id && !e.is_deleted) else {
            return Ok(None);
        };
        let participants = s
            .participations
            .iter()
            .filter(|((_, eid), st)| {
                *eid == event_id && **st == EventParticipationStatus::Participating
            })
            .map(|((uid, _), _)| *uid)
            .collect();
        s.events[pos].is_deleted = true;
        Ok(Some(participants))
    }
    async fn list_tomorrow_active_events(
        &self,
        now: DateTime<Utc>,
    ) -> DomainResult<Vec<TomorrowEventTarget>> {
        let s = self.0.lock().expect("lock");
        let tomorrow = (now + TimeDelta::hours(9)).date_naive() + TimeDelta::days(1);
        Ok(s.events
            .iter()
            .filter(|e| {
                !e.is_deleted
                    && e.status == EventStatus::Scheduled
                    && (e.starts_at + TimeDelta::hours(9)).date_naive() == tomorrow
            })
            .map(|e| TomorrowEventTarget {
                event_id: e.id,
                title: e.title.clone(),
                starts_at: e.starts_at,
            })
            .collect())
    }
}

#[async_trait]
impl EventNotificationRepo for MemRepos {
    async fn list_bell_subscribers_in_scope(
        &self,
        _org: UserId,
        _vis: EventVisibility,
        _depts: &[DepartmentId],
    ) -> DomainResult<Vec<UserId>> {
        Ok(vec![])
    }
    async fn notify_users_if_enabled(
        &self,
        recipient_ids: &[UserId],
        _actor: Option<UserId>,
        event_id: EventId,
        kind: i32,
        _detail: &str,
        _at: DateTime<Utc>,
    ) -> DomainResult<u64> {
        let mut s = self.0.lock().expect("lock");
        for &r in recipient_ids {
            s.notifications.push((r, event_id, kind));
        }
        Ok(recipient_ids.len() as u64)
    }
    async fn notify_users_always(
        &self,
        recipient_ids: &[UserId],
        _actor: Option<UserId>,
        event_id: EventId,
        kind: i32,
        _detail: &str,
        _at: DateTime<Utc>,
    ) -> DomainResult<u64> {
        let mut s = self.0.lock().expect("lock");
        for &r in recipient_ids {
            s.notifications.push((r, event_id, kind));
        }
        Ok(recipient_ids.len() as u64)
    }
    async fn notify_day_before_if_unsent(
        &self,
        recipient_ids: &[UserId],
        event_id: EventId,
        _detail: &str,
        _at: DateTime<Utc>,
    ) -> DomainResult<u64> {
        let mut s = self.0.lock().expect("lock");
        let mut cnt = 0;
        for &r in recipient_ids {
            if s.sent_reminders.insert((r, event_id)) {
                s.notifications.push((r, event_id, NOTIFICATION_KIND_EVENT_REMINDER));
                cnt += 1;
            }
        }
        Ok(cnt)
    }
}

fn setup_router() -> (Router, String, String, String, String) {
    let now = fixed_now();
    let hasher = Sha256TokenHasher;
    let tok_u1 = RawToken::new("1".repeat(64)).expect("tok");
    let tok_u2 = RawToken::new("2".repeat(64)).expect("tok");
    let tok_u3 = RawToken::new("3".repeat(64)).expect("tok");
    let tok_admin = RawToken::new("a".repeat(64)).expect("tok");

    let mut tokens = HashMap::new();
    tokens.insert(
        hasher.hash(tok_u1.as_str()),
        AutoLoginToken::issue(hasher.hash(tok_u1.as_str()), Principal::User(UserId(1)), now),
    );
    tokens.insert(
        hasher.hash(tok_u2.as_str()),
        AutoLoginToken::issue(hasher.hash(tok_u2.as_str()), Principal::User(UserId(2)), now),
    );
    tokens.insert(
        hasher.hash(tok_u3.as_str()),
        AutoLoginToken::issue(hasher.hash(tok_u3.as_str()), Principal::User(UserId(3)), now),
    );
    tokens.insert(
        hasher.hash(tok_admin.as_str()),
        AutoLoginToken::issue(hasher.hash(tok_admin.as_str()), Principal::Admin(AdminId(10)), now),
    );

    let mut viewers = HashMap::new();
    viewers.insert(
        UserId(1),
        EventViewer {
            user_id: UserId(1),
            user_type: UserType::Student,
            department_id: Some(DepartmentId(1)),
            display_name: "主催 太郎".into(),
        },
    );
    viewers.insert(
        UserId(2),
        EventViewer {
            user_id: UserId(2),
            user_type: UserType::Student,
            department_id: Some(DepartmentId(1)),
            display_name: "同科 花子".into(),
        },
    );
    viewers.insert(
        UserId(3),
        EventViewer {
            user_id: UserId(3),
            user_type: UserType::Student,
            department_id: Some(DepartmentId(2)),
            display_name: "他科 次郎".into(),
        },
    );

    let mut facilities = HashMap::new();
    facilities.insert(
        FacilityId(10),
        Facility {
            facility_id: FacilityId(10),
            building_id: Some(BuildingId(1)),
            floor_number: Some(3),
            facility_name: "305".into(),
            facility_kind: 1,
        },
    );

    let store = Arc::new(Mutex::new(Store {
        tokens,
        viewers,
        departments: vec![
            Department {
                department_id: DepartmentId(1),
                college: "IT".into(),
                department_name: "IT科".into(),
            },
            Department {
                department_id: DepartmentId(2),
                college: "デザイン".into(),
                department_name: "デザイン科".into(),
            },
        ],
        facilities,
        events: vec![],
        participations: HashMap::new(),
        likes: HashSet::new(),
        shares: HashSet::new(),
        announcements: vec![],
        questions: vec![],
        notifications: vec![],
        sent_reminders: HashSet::new(),
        user_logs: vec![],
        admin_logs: vec![],
        next_event_id: 1,
        next_ann_id: 1,
        next_q_id: 1,
    }));
    let repos = Arc::new(MemRepos(store));
    let clock = Arc::new(FixedClock(now));
    let token_gen = Arc::new(CsprngTokenGenerator);
    let local_storage = Arc::new(LocalDiskMediaStorage::new(
        std::env::temp_dir().join(format!("kamatta-events-test-{}", std::process::id())),
        token_gen.clone(),
        clock.clone(),
    ));

    let auth = AuthDeps {
        verifier: Arc::new(NoopVerifier),
        google_accounts: repos.clone(),
        users: repos.clone(),
        admins: repos.clone(),
        auto_login_tokens: repos.clone(),
        user_operation_logs: repos.clone(),
        clock: clock.clone(),
        token_generator: token_gen.clone(),
        token_hasher: Arc::new(Sha256TokenHasher),
        allowed_hd: "g.neec.ac.jp".into(),
    };
    let events = EventsDeps {
        events: repos.clone(),
        facilities: repos.clone(),
        departments: repos.clone(),
        notifications: repos.clone(),
        media_storage: local_storage.clone(),
        token_generator: token_gen,
        user_operation_logs: repos.clone(),
        admin_operation_logs: repos,
        clock,
        scheduler_secret: Some("scheduler-test-secret".into()),
    };

    let app = events_router(auth, events, DevMediaStorage(Some(local_storage)));
    (
        app,
        tok_u1.as_str().to_string(),
        tok_u2.as_str().to_string(),
        tok_u3.as_str().to_string(),
        tok_admin.as_str().to_string(),
    )
}

async fn send(
    app: &Router,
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
    let res = app.clone().oneshot(req).await.expect("res");
    let status = res.status();
    let bytes = res.into_body().collect().await.expect("bytes").to_bytes();
    let json = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, json)
}

#[tokio::test]
async fn イベントの全エンドポイントを入口から通し検証できる() {
    let (app, u1, u2, u3, admin) = setup_router();

    // 1. カバー画像一時アップロード URL 発行 → ローカル PUT
    let (st, up) = send(
        &app,
        Method::POST,
        "/events/cover/upload-url",
        Some(&u1),
        Some(json!({ "content_type": "image/png", "size_bytes": 4 })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let upload_url = up["upload_url"].as_str().expect("upload_url");
    let storage_path = up["storage_path"].as_str().expect("storage_path");
    let put_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PUT)
                .uri(upload_url)
                .header(header::CONTENT_TYPE, "image/png")
                .body(Body::from(vec![1u8, 2, 3, 4]))
                .expect("put"),
        )
        .await
        .expect("put res");
    assert_eq!(put_res.status(), StatusCode::OK);

    // 2. イベント投稿(学科 1 限定、翌日開催)
    let (st, ev) = send(
        &app,
        Method::POST,
        "/events",
        Some(&u1),
        Some(json!({
            "title": "IT科交流会",
            "cover_image_path": storage_path,
            "starts_at": "2026-12-18T08:00:00Z",
            "ends_at": "2026-12-18T10:00:00Z",
            "doors_open_at": "2026-12-18T07:30:00Z",
            "venue_type": "on_campus",
            "facility_id": 10,
            "visibility": "selected_departments",
            "department_ids": [1],
            "has_capacity": true,
            "capacity": 2,
            "entry_deadline": "2026-12-18T07:00:00Z",
            "description": "楽しい交流会"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let eid = ev["event_id"].as_i64().expect("eid");
    assert_eq!(ev["organizer_display_name"], "主催 太郎");
    assert!(ev["cover_image_url"].as_str().is_some());

    // 3. 一覧・詳細・範囲外 404
    let (st, list_u2) = send(&app, Method::GET, "/events?sort=soonest", Some(&u2), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(list_u2["events"].as_array().expect("arr").len(), 1);

    let (st, list_u3) = send(&app, Method::GET, "/events", Some(&u3), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(list_u3["events"].as_array().expect("arr").len(), 0);

    let (st, _) = send(&app, Method::GET, &format!("/events/{eid}"), Some(&u3), None).await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    // 4. いいね・共有
    let (st, like) =
        send(&app, Method::POST, &format!("/events/{eid}/like"), Some(&u2), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(like["liked"], true);
    let (st, share) =
        send(&app, Method::POST, &format!("/events/{eid}/share"), Some(&u2), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(share["shared"], true);

    // 5. 参加・参加中一覧・取消・再参加
    let (st, join) =
        send(&app, Method::POST, &format!("/events/{eid}/participations"), Some(&u2), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(join["participant_count"], 1);
    let (st, joined_list) =
        send(&app, Method::GET, "/events?participating=true", Some(&u2), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(joined_list["events"].as_array().expect("arr").len(), 1);

    let (st, cancel_p) =
        send(&app, Method::DELETE, &format!("/events/{eid}/participations/me"), Some(&u2), None)
            .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(cancel_p["canceled"], true);

    let (st, _) =
        send(&app, Method::POST, &format!("/events/{eid}/participations"), Some(&u2), None).await;
    assert_eq!(st, StatusCode::OK);

    // 6. お知らせ・質問・返信・質問削除
    let (st, _) = send(
        &app,
        Method::POST,
        &format!("/events/{eid}/announcements"),
        Some(&u1),
        Some(json!({ "body": "当日 305 教室集合" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);

    let (st, q) = send(
        &app,
        Method::POST,
        &format!("/events/{eid}/questions"),
        Some(&u2),
        Some(json!({ "body": "途中参加できますか？" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    assert_eq!(q["is_mine"], true);
    let qid = q["question_id"].as_i64().expect("qid");

    let (st, reply) = send(
        &app,
        Method::POST,
        &format!("/events/{eid}/questions/{qid}/replies"),
        Some(&u1),
        Some(json!({ "body": "大丈夫です" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    assert_eq!(reply["is_mine"], true);

    // 閲覧者ごとに質問・回答の is_mine が切り替わる(自分の投稿は通報不可に使う)
    let (st, detail_as_u1) =
        send(&app, Method::GET, &format!("/events/{eid}"), Some(&u1), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(detail_as_u1["questions"][0]["is_mine"], false);
    assert_eq!(detail_as_u1["questions"][0]["replies"][0]["is_mine"], true);

    let (st, detail_as_u2) =
        send(&app, Method::GET, &format!("/events/{eid}"), Some(&u2), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(detail_as_u2["questions"][0]["is_mine"], true);
    assert_eq!(detail_as_u2["questions"][0]["replies"][0]["is_mine"], false);

    let (st, _) =
        send(&app, Method::DELETE, &format!("/events/{eid}/questions/{qid}"), Some(&u2), None)
            .await;
    assert_eq!(st, StatusCode::OK);

    // 7. 編集(PUT)
    let (st, edited) = send(
        &app,
        Method::PUT,
        &format!("/events/{eid}"),
        Some(&u1),
        Some(json!({
            "title": "IT科交流会(更新)",
            "starts_at": "2026-12-18T09:00:00Z",
            "ends_at": "2026-12-18T11:00:00Z",
            "venue_type": "online",
            "place": "https://meet.example/it",
            "visibility": "selected_departments",
            "department_ids": [1],
            "capacity": 5
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(edited["title"], "IT科交流会(更新)");

    // 8. sd42 前日のお知らせ: 一般ユーザー Bearer では 401、正しい X-Scheduler-Secret で 200 & 冪等
    let (st, _) =
        send(&app, Method::POST, "/internal/jobs/events/day-before-reminders", Some(&u1), None)
            .await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);

    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/internal/jobs/events/day-before-reminders")
                .header("x-scheduler-secret", "scheduler-test-secret")
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("res");
    assert_eq!(res.status(), StatusCode::OK);
    let body: Value =
        serde_json::from_slice(&res.into_body().collect().await.expect("b").to_bytes())
            .expect("json");
    assert_eq!(body["event_count"], 1);
    assert_eq!(body["notified_count"], 1);

    // 9. 中止 → 管理者による削除(sd40)
    let (st, canceled) = send(
        &app,
        Method::POST,
        &format!("/events/{eid}/cancel"),
        Some(&u1),
        Some(json!({ "cancel_reason": "会場都合" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(canceled["event_status"], "canceled");

    let (st, deleted) =
        send(&app, Method::DELETE, &format!("/events/{eid}"), Some(&admin), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(deleted["status"], "deleted");

    let (st, _) = send(&app, Method::GET, &format!("/events/{eid}"), Some(&u1), None).await;
    assert_eq!(st, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn sd19_sd22_プロフィールとユーザープロフィールのイベント一覧エンドポイントが公開範囲と404を守る()
 {
    let (app, u1, u2, u3, _admin) = setup_router();

    // User 1(学科1)が学内全体イベントと学科1限定イベントを作成
    let (st, ev_pub) = send(
        &app,
        Method::POST,
        "/events",
        Some(&u1),
        Some(json!({
            "title": "全体公開イベント",
            "starts_at": "2026-12-19T05:00:00Z",
            "ends_at": "2026-12-19T07:00:00Z",
            "venue_type": "online",
            "place": "https://meet.example/pub",
            "visibility": "whole_campus",
            "department_ids": [],
            "has_capacity": false
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let pub_id = ev_pub["event_id"].as_i64().expect("pub_id");

    let (st, ev_dept) = send(
        &app,
        Method::POST,
        "/events",
        Some(&u1),
        Some(json!({
            "title": "学科1限定イベント",
            "starts_at": "2026-12-18T05:00:00Z",
            "ends_at": "2026-12-18T07:00:00Z",
            "venue_type": "online",
            "place": "https://meet.example/dept",
            "visibility": "selected_departments",
            "department_ids": [1],
            "has_capacity": false
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let dept_id = ev_dept["event_id"].as_i64().expect("dept_id");

    // User 2(学科1)が全体公開イベントに参加
    let (st, _) =
        send(&app, Method::POST, &format!("/events/{pub_id}/participations"), Some(&u2), None)
            .await;
    assert_eq!(st, StatusCode::OK);

    // GET /profile/me/events (User 1): 自分の主催 2 件が日付順(dept_id → pub_id)で返る
    let (st, own) = send(&app, Method::GET, "/profile/me/events", Some(&u1), None).await;
    assert_eq!(st, StatusCode::OK);
    let own_ids: Vec<i64> = own["events"]
        .as_array()
        .expect("arr")
        .iter()
        .map(|e| e["event_id"].as_i64().expect("id"))
        .collect();
    assert_eq!(own_ids, vec![dept_id, pub_id]);

    // GET /profile/me/events (User 2): 参加中の 1 件が返る
    let (st, own2) = send(&app, Method::GET, "/profile/me/events", Some(&u2), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(own2["events"].as_array().expect("arr").len(), 1);
    assert_eq!(own2["events"][0]["event_id"], pub_id);

    // GET /users/1/events (User 3: 学科2): 学科1限定イベントは見えず、全体公開のみ返る
    let (st, other3) = send(&app, Method::GET, "/users/1/events", Some(&u3), None).await;
    assert_eq!(st, StatusCode::OK);
    let other3_ids: Vec<i64> = other3["events"]
        .as_array()
        .expect("arr")
        .iter()
        .map(|e| e["event_id"].as_i64().expect("id"))
        .collect();
    assert_eq!(other3_ids, vec![pub_id]);

    // GET /users/1/events (User 2: 学科1): 両方見える
    let (st, other2) = send(&app, Method::GET, "/users/1/events", Some(&u2), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(other2["events"].as_array().expect("arr").len(), 2);

    // 存在しないユーザーは 404、未認証は 401
    let (st, _) = send(&app, Method::GET, "/users/999/events", Some(&u2), None).await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    let (st, _) = send(&app, Method::GET, "/profile/me/events", None, None).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn sd10_イベント件数エンドポイントは絞り込みと参加中と不正入力と未認証を正しく処理する() {
    let (app, u1, u2, u3, admin) = setup_router();

    // User 1(学科1)が全体公開 1 件と学科1限定 1 件を作成
    let (st, ev_pub) = send(
        &app,
        Method::POST,
        "/events",
        Some(&u1),
        Some(json!({
            "title": "全体イベント",
            "starts_at": "2026-12-20T05:00:00Z",
            "ends_at": "2026-12-20T07:00:00Z",
            "venue_type": "online",
            "place": "https://meet.example/pub",
            "visibility": "whole_campus",
            "has_capacity": false
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let pub_id = ev_pub["event_id"].as_i64().expect("pub_id");

    let (st, _) = send(
        &app,
        Method::POST,
        "/events",
        Some(&u1),
        Some(json!({
            "title": "学科1限定イベント",
            "starts_at": "2026-12-21T05:00:00Z",
            "ends_at": "2026-12-21T07:00:00Z",
            "venue_type": "online",
            "place": "https://meet.example/d1",
            "visibility": "selected_departments",
            "department_ids": [1],
            "has_capacity": false
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);

    // User 2(学科1)には 2 件、User 3(学科2)には全体公開の 1 件だけ
    let (st, body2) = send(&app, Method::GET, "/events/count", Some(&u2), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(body2["count"], 2);

    let (st, body3) = send(&app, Method::GET, "/events/count", Some(&u3), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(body3["count"], 1);

    // 参加中フィルタ: 参加前は 0、参加後は 1
    let (st, p0) =
        send(&app, Method::GET, "/events/count?participating=true", Some(&u2), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(p0["count"], 0);

    let (st, _) =
        send(&app, Method::POST, &format!("/events/{pub_id}/participations"), Some(&u2), None)
            .await;
    assert_eq!(st, StatusCode::OK);

    let (st, p1) =
        send(&app, Method::GET, "/events/count?participating=true", Some(&u2), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(p1["count"], 1);

    // 主催者学科フィルタ
    let (st, d1) = send(&app, Method::GET, "/events/count?department_id=1", Some(&u2), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(d1["count"], 2);
    let (st, d2) = send(&app, Method::GET, "/events/count?department_id=2", Some(&u2), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(d2["count"], 0);

    // 範囲外パラメータは 400、未認証は 401、管理者トークンは 403
    let (st, _) = send(&app, Method::GET, "/events/count?grade=5", Some(&u2), None).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let (st, _) = send(&app, Method::GET, "/events/count?department_id=0", Some(&u2), None).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let (st, _) = send(&app, Method::GET, "/events/count", None, None).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
    let (st, _) = send(&app, Method::GET, "/events/count", Some(&admin), None).await;
    assert_eq!(st, StatusCode::FORBIDDEN);
}
