//! 入口から通す検索(sd15)・DM(sd17・sd18)の全エンドポイント統合テスト。
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use chrono::{DateTime, TimeZone, Utc};
use http_body_util::BodyExt;
use kamatta_backend::app::auth::AuthDeps;
use kamatta_backend::app::dm::DmDeps;
use kamatta_backend::app::search::SearchDeps;
use kamatta_backend::domain::admin::{Admin, AdminRepo, AdminStatus};
use kamatta_backend::domain::auth::{IdTokenVerifier, IdentityClaims};
use kamatta_backend::domain::auto_login_token::{
    AdminId, AutoLoginToken, AutoLoginTokenRepo, Principal, TokenHash, TokenHasher,
};
use kamatta_backend::domain::calendar::{
    CalendarPeriod, ScheduleId, UserScheduleItem, UserScheduleRepo, ValidatedScheduleInput,
};
use kamatta_backend::domain::clock::Clock;
use kamatta_backend::domain::department::DepartmentId;
use kamatta_backend::domain::dm::{
    DirectMessageId, DirectMessageRepo, DirectMessageRoomId, DirectMessageRoomRepo,
    DmMessageCursor, DmPartner, DmRoomAccess, DmRoomSummary, NewDmMedia, RoomMembers,
    StoredDmMedia, StoredDmMessage, StoredDmMessagesPage, dm_send_log_detail,
};
use kamatta_backend::domain::error::{DomainError, DomainResult};
use kamatta_backend::domain::event::EventQueryRepo;
use kamatta_backend::domain::facility::{BuildingId, CongestionSummary, FacilityId};
use kamatta_backend::domain::google_account::{GoogleAccount, GoogleAccountId, GoogleAccountRepo};
use kamatta_backend::domain::media::MediaStorage;
use kamatta_backend::domain::post::{
    PostAuthor, PostFilter, PostId, PostViewer, PostVisibility, StoredPostItem,
};
use kamatta_backend::domain::search::{
    NextScheduleCandidate, NextScheduleKind, SearchEventItem, SearchFacilityItem,
    SearchFacilityQueryRepo, SearchHistoryRepo, SearchPostQueryRepo, SearchPostSort,
    SearchUserItem, SearchUserQueryRepo,
};
use kamatta_backend::domain::user::{
    NewUser, SuspendedUserAccount, UserAccount, UserAccountState, UserId, UserRecord, UserRepo,
    UserType,
};
use kamatta_backend::domain::user_operation_log::{
    UserOperation, UserOperationLogEntry, UserOperationLogRepo,
};
use kamatta_backend::entry::{DevMediaStorage, search_dm_router};
use kamatta_backend::infra::crypto::{CsprngTokenGenerator, Sha256TokenHasher};
use kamatta_backend::infra::local_storage::LocalDiskMediaStorage;
use serde_json::{Value, json};
use tower::ServiceExt;

fn fixed_now() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 17, 3, 0, 0).single().expect("valid time")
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
struct MemRoom {
    room_id: DirectMessageRoomId,
    members: RoomMembers,
    last_message_at: Option<DateTime<Utc>>,
}

struct Store {
    tokens: HashMap<TokenHash, AutoLoginToken>,
    viewers: HashMap<UserId, PostViewer>,
    partners: HashMap<UserId, DmPartner>,
    histories: Vec<(UserId, String, DateTime<Utc>)>,
    posts: Vec<StoredPostItem>,
    facilities: Vec<SearchFacilityItem>,
    users: Vec<SearchUserItem>,
    schedules: Vec<NextScheduleCandidate>,
    events: Vec<SearchEventItem>,
    rooms: Vec<MemRoom>,
    messages: Vec<StoredDmMessage>,
    user_logs: Vec<(UserId, UserOperation, Option<String>)>,
}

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
        Ok(s.partners.get(&user_id).map(|p| {
            if !p.can_send && !p.is_deleted {
                UserAccountState::Suspended
            } else if p.is_deleted {
                UserAccountState::Deleted
            } else {
                UserAccountState::Active
            }
        }))
    }
    async fn find_latest_by_google_account(
        &self,
        _id: GoogleAccountId,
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
        Ok((admin_id == AdminId(99)).then_some(AdminStatus::Active))
    }
    async fn find_by_id(&self, admin_id: AdminId) -> DomainResult<Option<Admin>> {
        Ok(Some(Admin {
            admin_id,
            google_account_id: Some(GoogleAccountId(101)),
            admin_email: "admin@g.neec.ac.jp".into(),
            admin_name: "管理者".into(),
            image_url: None,
            admin_status: AdminStatus::Active,
            created_at: fixed_now(),
            last_login_at: None,
        }))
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
        Ok(Vec::new())
    }
}

#[async_trait]
impl SearchHistoryRepo for MemRepos {
    async fn list_recent(&self, user_id: UserId, limit: i64) -> DomainResult<Vec<String>> {
        let s = self.0.lock().expect("lock");
        let mut mine: Vec<_> =
            s.histories.iter().filter(|(u, _, _)| *u == user_id).cloned().collect();
        mine.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.1.cmp(&b.1)));
        mine.truncate(limit as usize);
        Ok(mine.into_iter().map(|(_, k, _)| k).collect())
    }
    async fn upsert(
        &self,
        user_id: UserId,
        keyword: &str,
        searched_at: DateTime<Utc>,
    ) -> DomainResult<()> {
        let mut s = self.0.lock().expect("lock");
        if let Some(e) = s.histories.iter_mut().find(|(u, k, _)| *u == user_id && k == keyword) {
            e.2 = searched_at;
        } else {
            s.histories.push((user_id, keyword.into(), searched_at));
        }
        Ok(())
    }
}

#[async_trait]
impl SearchPostQueryRepo for MemRepos {
    async fn find_viewer(&self, user_id: UserId) -> DomainResult<Option<PostViewer>> {
        Ok(self.0.lock().expect("lock").viewers.get(&user_id).cloned())
    }
    async fn list_recent_visible_post_texts(
        &self,
        viewer: &PostViewer,
        _since: DateTime<Utc>,
        _limit: i64,
    ) -> DomainResult<Vec<(String, Option<String>)>> {
        let s = self.0.lock().expect("lock");
        Ok(s.posts
            .iter()
            .filter(|p| {
                viewer.can_view(p.author.user_id, p.visibility, &p.visibility_department_ids, None)
            })
            .map(|p| (p.body.clone(), p.place.clone()))
            .collect())
    }
    async fn search_visible_posts(
        &self,
        viewer: &PostViewer,
        keyword: &str,
        sort: SearchPostSort,
        _filter: &PostFilter,
        limit: i64,
        offset: i64,
    ) -> DomainResult<Vec<StoredPostItem>> {
        let s = self.0.lock().expect("lock");
        let kw = keyword.to_lowercase();
        let mut list: Vec<_> = s
            .posts
            .iter()
            .filter(|p| {
                viewer.can_view(p.author.user_id, p.visibility, &p.visibility_department_ids, None)
                    && p.body.to_lowercase().contains(&kw)
            })
            .cloned()
            .collect();
        match sort {
            SearchPostSort::Popular => list.sort_by(|a, b| {
                (b.like_count + b.share_count).cmp(&(a.like_count + a.share_count))
            }),
            SearchPostSort::Latest => list.sort_by_key(|a| std::cmp::Reverse(a.posted_at)),
        }
        Ok(list.into_iter().skip(offset as usize).take(limit as usize).collect())
    }
}

#[async_trait]
impl SearchFacilityQueryRepo for MemRepos {
    async fn search_facilities(
        &self,
        keyword: &str,
        _viewer_id: UserId,
        _congestion_since: DateTime<Utc>,
        limit: i64,
    ) -> DomainResult<Vec<SearchFacilityItem>> {
        let s = self.0.lock().expect("lock");
        let kw = keyword.to_lowercase();
        Ok(s.facilities
            .iter()
            .filter(|f| f.facility_name.to_lowercase().contains(&kw))
            .take(limit as usize)
            .cloned()
            .collect())
    }
}

#[async_trait]
impl SearchUserQueryRepo for MemRepos {
    async fn search_active_users(
        &self,
        keyword: &str,
        _filter: &PostFilter,
        limit: i64,
        offset: i64,
    ) -> DomainResult<Vec<SearchUserItem>> {
        let s = self.0.lock().expect("lock");
        let kw = keyword.to_lowercase();
        Ok(s.users
            .iter()
            .filter(|u| u.display_name.to_lowercase().contains(&kw))
            .skip(offset as usize)
            .take(limit as usize)
            .cloned()
            .collect())
    }
}

#[async_trait]
impl UserScheduleRepo for MemRepos {
    async fn list_by_period(
        &self,
        _user_id: UserId,
        _period: CalendarPeriod,
    ) -> DomainResult<Vec<UserScheduleItem>> {
        Ok(Vec::new())
    }
    async fn list_upcoming(
        &self,
        user_id: UserId,
        _jst_today_start_utc: DateTime<Utc>,
    ) -> DomainResult<Vec<UserScheduleItem>> {
        Ok(self
            .0
            .lock()
            .expect("lock")
            .schedules
            .iter()
            .map(|c| UserScheduleItem {
                schedule_id: ScheduleId(c.id),
                user_id,
                title: c.title.clone(),
                category: c.category.unwrap_or(1),
                category_label: String::new(),
                starts_at: c.starts_at,
                ends_at: c.ends_at,
                all_day: c.all_day,
                place: c.place.clone(),
                memo: None,
            })
            .collect())
    }
    async fn find_owned(
        &self,
        _user_id: UserId,
        _schedule_id: ScheduleId,
    ) -> DomainResult<Option<UserScheduleItem>> {
        Ok(None)
    }
    async fn create(
        &self,
        _user_id: UserId,
        _input: &ValidatedScheduleInput,
        _now: DateTime<Utc>,
    ) -> DomainResult<UserScheduleItem> {
        Err(DomainError::Internal("unused".into()))
    }
    async fn update(
        &self,
        _user_id: UserId,
        _schedule_id: ScheduleId,
        _input: &ValidatedScheduleInput,
        _now: DateTime<Utc>,
    ) -> DomainResult<Option<UserScheduleItem>> {
        Ok(None)
    }
    async fn delete(
        &self,
        _user_id: UserId,
        _schedule_id: ScheduleId,
        _now: DateTime<Utc>,
    ) -> DomainResult<bool> {
        Ok(false)
    }
}

#[async_trait]
impl EventQueryRepo for MemRepos {
    async fn list_visible_by_floor(
        &self,
        _building_id: BuildingId,
        _floor_number: i32,
        _viewer_id: UserId,
        _now: DateTime<Utc>,
    ) -> DomainResult<Vec<kamatta_backend::domain::facility::FloorEventItem>> {
        Ok(Vec::new())
    }
    async fn list_visible_outdoor(
        &self,
        _viewer_id: UserId,
        _now: DateTime<Utc>,
    ) -> DomainResult<Vec<kamatta_backend::domain::facility::FloorEventItem>> {
        Ok(Vec::new())
    }
    async fn list_admin_events(
        &self,
        _keyword: Option<&str>,
        _status: kamatta_backend::domain::admin_event::AdminEventStatusFilter,
        _now: DateTime<Utc>,
    ) -> DomainResult<Vec<kamatta_backend::domain::admin_event::AdminEventListItem>> {
        Ok(Vec::new())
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
        Ok(Vec::new())
    }
    async fn list_participating_event_ids(&self, _user_id: UserId) -> DomainResult<Vec<i64>> {
        Ok(Vec::new())
    }
    async fn list_calendar_visible_by_ids_in_period(
        &self,
        _event_ids: &[i64],
        _viewer_id: UserId,
        _period: CalendarPeriod,
        _now: DateTime<Utc>,
    ) -> DomainResult<Vec<kamatta_backend::domain::calendar::CalendarEventItem>> {
        Ok(Vec::new())
    }
    async fn list_calendar_visible_in_period(
        &self,
        _viewer_id: UserId,
        _period: CalendarPeriod,
        _now: DateTime<Utc>,
    ) -> DomainResult<Vec<kamatta_backend::domain::calendar::CalendarEventItem>> {
        Ok(Vec::new())
    }
    async fn list_upcoming_user_events(
        &self,
        _viewer: &PostViewer,
        _now: DateTime<Utc>,
    ) -> DomainResult<Vec<NextScheduleCandidate>> {
        Ok(Vec::new())
    }
    async fn search_visible_events(
        &self,
        _viewer: &PostViewer,
        keyword: &str,
        limit: i64,
        offset: i64,
    ) -> DomainResult<Vec<SearchEventItem>> {
        let s = self.0.lock().expect("lock");
        let kw = keyword.to_lowercase();
        Ok(s.events
            .iter()
            .filter(|e| e.event_title.to_lowercase().contains(&kw))
            .skip(offset as usize)
            .take(limit as usize)
            .cloned()
            .collect())
    }
    async fn count_today_visible_events_by_facility(
        &self,
        _viewer: &PostViewer,
        _facility_ids: &[FacilityId],
        _day_start_utc: DateTime<Utc>,
        _day_end_utc: DateTime<Utc>,
    ) -> DomainResult<HashMap<FacilityId, i64>> {
        Ok(HashMap::from([(FacilityId(10), 1)]))
    }
}

#[async_trait]
impl DirectMessageRoomRepo for MemRepos {
    async fn list_rooms_for_user(&self, user_id: UserId) -> DomainResult<Vec<DmRoomSummary>> {
        let s = self.0.lock().expect("lock");
        let mut out = Vec::new();
        for room in &s.rooms {
            let Some(pid) = room.members.partner_of(user_id) else { continue };
            let Some(partner) = s.partners.get(&pid).cloned() else { continue };
            let msgs: Vec<_> =
                s.messages.iter().filter(|m| m.room_id == room.room_id).cloned().collect();
            let unread =
                msgs.iter().filter(|m| m.sender_id != user_id && !m.is_read).count() as i64;
            // 本物と同じく、メッセージが 1 件も無い部屋は出さない
            let Some(last) = msgs.last() else { continue };
            let last = Some(last);
            out.push(DmRoomSummary {
                room_id: room.room_id,
                partner,
                last_message_body: last.and_then(|m| m.body.clone()),
                last_message_media_kind: last.and_then(|m| m.media.first().map(|f| f.file_kind)),
                last_message_at: last.map(|m| m.sent_at).or(room.last_message_at),
                last_message_sender_id: last.map(|m| m.sender_id),
                unread_count: unread,
            });
        }
        Ok(out)
    }

    async fn find_room_for_member(
        &self,
        room_id: DirectMessageRoomId,
        viewer_id: UserId,
    ) -> DomainResult<Option<DmRoomAccess>> {
        let s = self.0.lock().expect("lock");
        Ok(s.rooms.iter().find(|r| r.room_id == room_id && r.members.contains(viewer_id)).and_then(
            |r| {
                let pid = r.members.partner_of(viewer_id)?;
                Some(DmRoomAccess {
                    room_id: r.room_id,
                    members: r.members,
                    partner: s.partners.get(&pid)?.clone(),
                })
            },
        ))
    }

    async fn find_room_by_members(
        &self,
        members: RoomMembers,
        viewer_id: UserId,
    ) -> DomainResult<Option<DmRoomAccess>> {
        let s = self.0.lock().expect("lock");
        Ok(s.rooms.iter().find(|r| r.members == members).and_then(|r| {
            let pid = r.members.partner_of(viewer_id)?;
            Some(DmRoomAccess {
                room_id: r.room_id,
                members: r.members,
                partner: s.partners.get(&pid)?.clone(),
            })
        }))
    }

    async fn find_partner_profile(&self, partner_id: UserId) -> DomainResult<Option<DmPartner>> {
        Ok(self.0.lock().expect("lock").partners.get(&partner_id).cloned())
    }

    async fn create_room(
        &self,
        members: RoomMembers,
        viewer_id: UserId,
        _created_at: DateTime<Utc>,
    ) -> DomainResult<(DmRoomAccess, bool)> {
        let mut s = self.0.lock().expect("lock");
        if let Some(r) = s.rooms.iter().find(|r| r.members == members) {
            let pid = r.members.partner_of(viewer_id).ok_or(DomainError::NotFound)?;
            let partner = s.partners.get(&pid).cloned().ok_or(DomainError::NotFound)?;
            return Ok((DmRoomAccess { room_id: r.room_id, members: r.members, partner }, false));
        }
        let next_id = DirectMessageRoomId((s.rooms.len() as i64) + 1);
        s.rooms.push(MemRoom { room_id: next_id, members, last_message_at: None });
        let pid = members.partner_of(viewer_id).ok_or(DomainError::NotFound)?;
        let partner = s.partners.get(&pid).cloned().ok_or(DomainError::NotFound)?;
        Ok((DmRoomAccess { room_id: next_id, members, partner }, true))
    }
}

#[async_trait]
impl DirectMessageRepo for MemRepos {
    async fn list_messages(
        &self,
        room_id: DirectMessageRoomId,
        cursor: DmMessageCursor,
        limit: i64,
    ) -> DomainResult<StoredDmMessagesPage> {
        let s = self.0.lock().expect("lock");
        let mut list: Vec<_> = s
            .messages
            .iter()
            .filter(|m| {
                m.room_id == room_id
                    && match cursor {
                        DmMessageCursor::Latest => true,
                        DmMessageCursor::After(aid) => m.message_id.0 > aid.0,
                        DmMessageCursor::Before(bid) => m.message_id.0 < bid.0,
                    }
            })
            .cloned()
            .collect();
        let limit_usize = limit as usize;
        let has_more = match cursor {
            DmMessageCursor::After(_) => {
                list.sort_by_key(|m| m.message_id.0);
                let more = list.len() > limit_usize;
                list.truncate(limit_usize);
                more
            }
            DmMessageCursor::Latest | DmMessageCursor::Before(_) => {
                list.sort_by_key(|m| std::cmp::Reverse(m.message_id.0));
                let more = list.len() > limit_usize;
                list.truncate(limit_usize);
                list.reverse();
                more
            }
        };
        Ok(StoredDmMessagesPage { messages: list, has_more })
    }

    async fn mark_partner_messages_read(
        &self,
        room_id: DirectMessageRoomId,
        reader_id: UserId,
    ) -> DomainResult<u64> {
        let mut s = self.0.lock().expect("lock");
        let mut n = 0;
        for m in &mut s.messages {
            if m.room_id == room_id && m.sender_id != reader_id && !m.is_read {
                m.is_read = true;
                n += 1;
            }
        }
        Ok(n)
    }

    async fn create_message(
        &self,
        room_id: DirectMessageRoomId,
        sender_id: UserId,
        body: Option<&str>,
        media: Option<&NewDmMedia>,
        sent_at: DateTime<Utc>,
    ) -> DomainResult<StoredDmMessage> {
        let mut s = self.0.lock().expect("lock");
        let next_id = DirectMessageId((s.messages.len() as i64) + 1);
        let stored_media = media
            .map(|m| {
                m.storage_paths
                    .iter()
                    .enumerate()
                    .map(|(i, p)| StoredDmMedia {
                        sort_order: (i + 1) as i32,
                        file_kind: m.file_kind,
                        storage_path: p.clone(),
                    })
                    .collect()
            })
            .unwrap_or_default();
        let msg = StoredDmMessage {
            message_id: next_id,
            room_id,
            sender_id,
            body: body.map(String::from),
            sent_at,
            is_read: false,
            media: stored_media,
        };
        s.messages.push(msg.clone());
        if let Some(r) = s.rooms.iter_mut().find(|r| r.room_id == room_id) {
            r.last_message_at = Some(sent_at);
        }
        // 本物は送信と同じトランザクションで操作ログ 45 を書く(ADR-0086)
        s.user_logs.push((
            sender_id,
            UserOperation::SendDirectMessage,
            Some(dm_send_log_detail(room_id, next_id)),
        ));
        Ok(msg)
    }
}

fn setup_router() -> (Router, Arc<Mutex<Store>>, String, String, String, String) {
    let now = fixed_now();
    let hasher = Sha256TokenHasher;
    let tok_u1 = "a".repeat(64);
    let tok_u2 = "b".repeat(64);
    let tok_u3 = "c".repeat(64);
    let tok_admin = "f".repeat(64);

    let mut tokens = HashMap::new();
    for (raw, p) in [
        (&tok_u1, Principal::User(UserId(1))),
        (&tok_u2, Principal::User(UserId(2))),
        (&tok_u3, Principal::User(UserId(3))),
        (&tok_admin, Principal::Admin(AdminId(99))),
    ] {
        tokens.insert(hasher.hash(raw), AutoLoginToken::issue(hasher.hash(raw), p, now));
    }

    let mut viewers = HashMap::new();
    viewers.insert(
        UserId(1),
        PostViewer {
            user_id: UserId(1),
            user_type: UserType::Student,
            department_id: Some(DepartmentId(1)),
        },
    );
    viewers.insert(
        UserId(2),
        PostViewer {
            user_id: UserId(2),
            user_type: UserType::Student,
            department_id: Some(DepartmentId(2)),
        },
    );

    let mut partners = HashMap::new();
    for (id, name, del, susp) in [
        (1, "田中 太郎", false, false),
        (2, "山田 花子", false, false),
        (3, "部外者 ユーザー", false, false),
        (4, "停止 ユーザー", false, true),
    ] {
        partners.insert(
            UserId(id),
            DmPartner {
                user_id: UserId(id),
                display_name: name.into(),
                user_type: UserType::Student,
                icon_url: None,
                is_deleted: del,
                can_send: !del && !susp,
            },
        );
    }

    let store = Arc::new(Mutex::new(Store {
        tokens,
        viewers,
        partners,
        histories: vec![(UserId(1), "図書館".into(), now)],
        posts: vec![
            StoredPostItem {
                post_id: PostId(101),
                reply_to_id: None,
                author: PostAuthor {
                    user_id: UserId(2),
                    display_name: "山田 花子".into(),
                    user_type: UserType::Student,
                    college: Some("IT".into()),
                    department_name: Some("情報".into()),
                    grade: Some(2),
                    icon_url: None,
                },
                body: "図書館 の3階が空いています".into(),
                place: None,
                visibility: PostVisibility::WholeCampus,
                visibility_department_ids: vec![],
                posted_at: now,
                updated_at: None,
                is_pinned: false,
                like_count: 5,
                share_count: 1,
                comment_count: 0,
                liked_by_me: false,
                shared_by_me: false,
                shared_by_display_name: None,
                media: vec![],
                poll: None,
            },
            StoredPostItem {
                post_id: PostId(102),
                reply_to_id: None,
                author: PostAuthor {
                    user_id: UserId(2),
                    display_name: "山田 花子".into(),
                    user_type: UserType::Student,
                    college: Some("デザイン".into()),
                    department_name: Some("デザイン".into()),
                    grade: Some(2),
                    icon_url: None,
                },
                body: "図書館 学科2だけの秘密".into(),
                place: None,
                visibility: PostVisibility::SelectedDepartments,
                visibility_department_ids: vec![DepartmentId(2)],
                posted_at: now,
                updated_at: None,
                is_pinned: false,
                like_count: 10,
                share_count: 0,
                comment_count: 0,
                liked_by_me: false,
                shared_by_me: false,
                shared_by_display_name: None,
                media: vec![],
                poll: None,
            },
        ],
        facilities: vec![SearchFacilityItem {
            facility_id: FacilityId(10),
            facility_name: "中央図書館".into(),
            facility_kind: 2,
            building_id: Some(BuildingId(1)),
            building_name: Some("1号館".into()),
            floor_number: Some(3),
            congestion: Some(CongestionSummary::from_counts(FacilityId(10), 2, 0, 0, None)),
            today_event_count: 0,
        }],
        users: vec![SearchUserItem {
            user_id: UserId(2),
            display_name: "山田 花子".into(),
            user_type: UserType::Student,
            college: Some("IT".into()),
            department_name: Some("情報".into()),
            grade: Some(2),
            bio: None,
            icon_url: None,
        }],
        schedules: vec![NextScheduleCandidate {
            kind: NextScheduleKind::UserSchedule,
            id: 50,
            title: "4限 情報処理演習".into(),
            starts_at: Utc.with_ymd_and_hms(2026, 12, 17, 5, 40, 0).single().expect("t"),
            ends_at: Utc.with_ymd_and_hms(2026, 12, 17, 7, 10, 0).single().expect("t"),
            all_day: false,
            category: Some(1),
            place: None,
        }],
        events: vec![SearchEventItem {
            event_id: 77,
            event_title: "図書館ツアー".into(),
            organizer_id: UserId(2),
            organizer_display_name: "山田 花子".into(),
            cover_image_url: None,
            starts_at: Utc.with_ymd_and_hms(2026, 12, 18, 3, 0, 0).single().expect("t"),
            ends_at: Utc.with_ymd_and_hms(2026, 12, 18, 4, 0, 0).single().expect("t"),
            venue_type: 1,
            facility_name: Some("中央図書館".into()),
            event_place: None,
            event_status: 1,
            visibility: PostVisibility::WholeCampus,
        }],
        rooms: vec![],
        messages: vec![],
        user_logs: vec![],
    }));

    let repos = Arc::new(MemRepos(store.clone()));
    let clock: Arc<dyn Clock> = Arc::new(FixedClock(now));
    let token_gen = Arc::new(CsprngTokenGenerator);
    let temp_dir =
        std::env::temp_dir().join(format!("kamatta-search-dm-test-{}", std::process::id()));
    let local_storage =
        Arc::new(LocalDiskMediaStorage::new(temp_dir, token_gen.clone(), clock.clone()));
    let media_storage: Arc<dyn MediaStorage> = local_storage.clone();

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
    let search = SearchDeps {
        search_histories: repos.clone(),
        posts: repos.clone(),
        facilities: repos.clone(),
        users: repos.clone(),
        schedules: repos.clone(),
        events: repos.clone(),
        media_storage: media_storage.clone(),
        clock: clock.clone(),
    };
    let dm = DmDeps {
        rooms: repos.clone(),
        messages: repos.clone(),
        media_storage,
        token_generator: token_gen,
        clock,
    };

    let router = search_dm_router(auth, search, dm, DevMediaStorage(Some(local_storage)));
    (router, store, tok_u1, tok_u2, tok_u3, tok_admin)
}

async fn req_json(
    app: &Router,
    method: Method,
    uri: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut b = Request::builder().method(method).uri(uri);
    if let Some(t) = token {
        b = b.header(header::AUTHORIZATION, format!("Bearer {t}"));
    }
    let req = if let Some(v) = body {
        b = b.header(header::CONTENT_TYPE, "application/json");
        b.body(Body::from(v.to_string())).expect("req")
    } else {
        b.body(Body::empty()).expect("req")
    };
    let res = app.clone().oneshot(req).await.expect("res");
    let status = res.status();
    let bytes = res.into_body().collect().await.expect("body").to_bytes();
    let val = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, val)
}

#[tokio::test]
async fn 検索エンドポイントは認証と公開範囲と空白拒否と各タブを通し検証できる() {
    let (app, _, tok_u1, _, _, tok_admin) = setup_router();

    // 未認証 401・管理者 403
    let (st, _) = req_json(&app, Method::GET, "/search/discover", None, None).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
    let (st, _) = req_json(&app, Method::GET, "/search/discover", Some(&tok_admin), None).await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    // 検索前情報 200
    let (st, discover) = req_json(&app, Method::GET, "/search/discover", Some(&tok_u1), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(discover["recent_keywords"][0], "図書館");
    assert_eq!(discover["next_schedule"]["title"], "4限 情報処理演習");

    // 空白だけのキーワードは 400
    let (st, _) = req_json(&app, Method::GET, "/search?q=%20%E3%80%80", Some(&tok_u1), None).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    // 人気タブ: 施設 + 公開範囲内の投稿だけ返る(dept2 限定の post 102 は出ない)
    let (st, res) = req_json(
        &app,
        Method::GET,
        "/search?q=%E5%9B%B3%E6%9B%B8%E9%A4%A8&tab=popular",
        Some(&tok_u1),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(res["facilities"][0]["facility_name"], "中央図書館");
    assert_eq!(res["facilities"][0]["today_event_count"], 1);
    assert_eq!(res["posts"].as_array().expect("posts").len(), 1);
    assert_eq!(res["posts"][0]["post_id"], 101);

    // ユーザー・イベントタブ
    let (st, ures) = req_json(
        &app,
        Method::GET,
        "/search?q=%E5%B1%B1%E7%94%B0&tab=users&record_history=false",
        Some(&tok_u1),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(ures["users"][0]["display_name"], "山田 花子");

    let (st, eres) = req_json(
        &app,
        Method::GET,
        "/search?q=%E5%9B%B3%E6%9B%B8%E9%A4%A8&tab=events&record_history=false",
        Some(&tok_u1),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(eres["events"][0]["event_id"], 77);
}

#[tokio::test]
async fn dmエンドポイントはルーム作成とメンバー外404と添付アップロード送信と既読を通し検証できる() {
    let (app, store, tok_u1, tok_u2, tok_u3, _) = setup_router();

    // 自分自身は 400、停止済み相手は 404
    let (st, _) = req_json(
        &app,
        Method::POST,
        "/dm/rooms",
        Some(&tok_u1),
        Some(json!({"partner_user_id": 1})),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let (st, _) = req_json(
        &app,
        Method::POST,
        "/dm/rooms",
        Some(&tok_u1),
        Some(json!({"partner_user_id": 4})),
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    // u1 -> u2 の新規ルーム作成(201)、2 回目は既存(200)
    let (st, created) = req_json(
        &app,
        Method::POST,
        "/dm/rooms",
        Some(&tok_u1),
        Some(json!({"partner_user_id": 2})),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    assert_eq!(created["created"], true);
    let room_id = created["room_id"].as_i64().expect("room_id");

    let (st, again) = req_json(
        &app,
        Method::POST,
        "/dm/rooms",
        Some(&tok_u1),
        Some(json!({"partner_user_id": 2})),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(again["created"], false);
    assert_eq!(again["room_id"], room_id);

    // 部外者 u3 は閲覧も送信も 404
    let (st, _) =
        req_json(&app, Method::GET, &format!("/dm/rooms/{room_id}/messages"), Some(&tok_u3), None)
            .await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    let (st, _) = req_json(
        &app,
        Method::POST,
        &format!("/dm/rooms/{room_id}/messages"),
        Some(&tok_u3),
        Some(json!({"body": "部外者"})),
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    // 置いていない添付の送信は 400、空送信も 400
    let (st, _) = req_json(
        &app,
        Method::POST,
        &format!("/dm/rooms/{room_id}/messages"),
        Some(&tok_u1),
        Some(json!({"body": "  "})),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    let (st, _) = req_json(
        &app,
        Method::POST,
        &format!("/dm/rooms/{room_id}/messages"),
        Some(&tok_u1),
        Some(json!({"media": {"file_kind": "photo", "storage_paths": ["dm/1/notfound.jpg"]}})),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    // 署名付きアップロード URL 発行 -> PUT でローカル保存 -> メッセージ送信(201)
    let (st, issued) = req_json(
        &app,
        Method::POST,
        "/dm/media/upload-urls",
        Some(&tok_u1),
        Some(json!({"file_kind": "photo", "files": [{"content_type": "image/jpeg", "size_bytes": 12}]})),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let upload_url = issued["uploads"][0]["upload_url"].as_str().expect("upload_url");
    let storage_path = issued["uploads"][0]["storage_path"].as_str().expect("storage_path");

    let put_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PUT)
                .uri(upload_url)
                .header(header::CONTENT_TYPE, "image/jpeg")
                .body(Body::from(b"fake-jpg-12b".to_vec()))
                .expect("put"),
        )
        .await
        .expect("put res");
    assert_eq!(put_res.status(), StatusCode::OK);

    let (st, sent) = req_json(
        &app,
        Method::POST,
        &format!("/dm/rooms/{room_id}/messages"),
        Some(&tok_u1),
        Some(json!({
            "body": "写真送ります",
            "media": {"file_kind": "photo", "storage_paths": [storage_path]}
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let download_url = sent["media"][0]["url"].as_str().expect("download_url");
    let dl_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(download_url)
                .body(Body::empty())
                .expect("dl"),
        )
        .await
        .expect("dl res");
    assert_eq!(dl_res.status(), StatusCode::OK);

    // u2 の DM 一覧は未読 1、メッセージ取得で既読になり一覧の未読 0 になる
    let (st, list_before) = req_json(&app, Method::GET, "/dm/rooms", Some(&tok_u2), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(list_before["has_unread_dm"], true);
    assert_eq!(list_before["rooms"][0]["unread_count"], 1);

    let (st, msgs) =
        req_json(&app, Method::GET, &format!("/dm/rooms/{room_id}/messages"), Some(&tok_u2), None)
            .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(msgs["messages"][0]["is_read"], true);

    let (st, list_after) = req_json(&app, Method::GET, "/dm/rooms", Some(&tok_u2), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(list_after["has_unread_dm"], false);
    assert_eq!(list_after["rooms"][0]["unread_count"], 0);

    // 操作ログ 45 が記録されている
    let logs = &store.lock().expect("lock").user_logs;
    assert_eq!(logs.len(), 1);
    assert_eq!(logs[0].1, UserOperation::SendDirectMessage);
}

#[tokio::test]
async fn dmのメッセージ取得はbefore_idとhas_moreで過去ページをさかのぼれ同時指定は400になる() {
    let (app, _store, tok_u1, tok_u2, _, _) = setup_router();

    let (st, created) = req_json(
        &app,
        Method::POST,
        "/dm/rooms",
        Some(&tok_u1),
        Some(json!({"partner_user_id": 2})),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let room_id = created["room_id"].as_i64().expect("room_id");

    // 5 通送信する
    let mut ids = Vec::new();
    for i in 1..=5 {
        let (st, sent) = req_json(
            &app,
            Method::POST,
            &format!("/dm/rooms/{room_id}/messages"),
            Some(&tok_u1),
            Some(json!({"body": format!("msg-{i}")})),
        )
        .await;
        assert_eq!(st, StatusCode::CREATED);
        ids.push(sent["message_id"].as_i64().expect("id"));
    }

    // after_id と before_id の同時指定は 400、before_id=0 も 400
    let (st, _) = req_json(
        &app,
        Method::GET,
        &format!("/dm/rooms/{room_id}/messages?after_id={}&before_id={}", ids[0], ids[4]),
        Some(&tok_u2),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    let (st, _) = req_json(
        &app,
        Method::GET,
        &format!("/dm/rooms/{room_id}/messages?before_id=0"),
        Some(&tok_u2),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    // 最新 2 件: [4, 5], has_more=true
    let (st, page1) = req_json(
        &app,
        Method::GET,
        &format!("/dm/rooms/{room_id}/messages?limit=2"),
        Some(&tok_u2),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(page1["has_more"], true);
    let p1_ids: Vec<i64> = page1["messages"]
        .as_array()
        .expect("arr")
        .iter()
        .map(|m| m["message_id"].as_i64().expect("id"))
        .collect();
    assert_eq!(p1_ids, vec![ids[3], ids[4]]);

    // before_id=ids[3] で 2 件: [2, 3], has_more=true
    let (st, page2) = req_json(
        &app,
        Method::GET,
        &format!("/dm/rooms/{room_id}/messages?before_id={}&limit=2", ids[3]),
        Some(&tok_u2),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(page2["has_more"], true);
    let p2_ids: Vec<i64> = page2["messages"]
        .as_array()
        .expect("arr")
        .iter()
        .map(|m| m["message_id"].as_i64().expect("id"))
        .collect();
    assert_eq!(p2_ids, vec![ids[1], ids[2]]);

    // before_id=ids[1] で残り 1 件: [1], has_more=false
    let (st, page3) = req_json(
        &app,
        Method::GET,
        &format!("/dm/rooms/{room_id}/messages?before_id={}&limit=2", ids[1]),
        Some(&tok_u2),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(page3["has_more"], false);
    let p3_ids: Vec<i64> = page3["messages"]
        .as_array()
        .expect("arr")
        .iter()
        .map(|m| m["message_id"].as_i64().expect("id"))
        .collect();
    assert_eq!(p3_ids, vec![ids[0]]);
}
