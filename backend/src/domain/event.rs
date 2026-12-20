//! イベント(エンティティ)・イベント参加・お知らせ・質問/回答・公開範囲と各 DM の trait(sd07・08・09・40・42)。
use std::collections::{HashMap, HashSet};

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::domain::admin_event::{
    AdminEventCalendarItem, AdminEventDetail, AdminEventId, AdminEventListItem,
    AdminEventStatusFilter,
};
use crate::domain::calendar::{CalendarEventItem, CalendarPeriod};
use crate::domain::department::DepartmentId;
use crate::domain::error::{DomainError, DomainResult};
use crate::domain::facility::{BuildingId, FacilityId, FloorEventItem};
use crate::domain::post::PostViewer;
use crate::domain::search::{NextScheduleCandidate, SearchEventItem};
use crate::domain::user::{UserId, UserType};

/// イベント名の最大文字数(`events.event_title VARCHAR(255)`)。
pub const MAX_EVENT_TITLE_CHARS: usize = 255;
/// 主催者表示名の最大文字数(`events.organizer_display_name VARCHAR(100)`)。
pub const MAX_ORGANIZER_DISPLAY_NAME_CHARS: usize = 100;
/// 学外・オンラインの場所の最大文字数(`events.event_place VARCHAR(500)`、product-specs/イベント.md)。
pub const MAX_EVENT_PLACE_CHARS: usize = 500;
/// 説明の最大文字数(`events.description VARCHAR(800)`)。
pub const MAX_EVENT_DESCRIPTION_CHARS: usize = 800;
/// 中止理由の最大文字数(`events.cancel_reason VARCHAR(500)`)。
pub const MAX_CANCEL_REASON_CHARS: usize = 500;
/// お知らせ本文の最大文字数(`event_announcements.announcement_body VARCHAR(300)`)。
pub const MAX_ANNOUNCEMENT_BODY_CHARS: usize = 300;
/// 質問・回答本文の最大文字数(`event_questions.question_body VARCHAR(300)`)。
pub const MAX_QUESTION_BODY_CHARS: usize = 300;
/// 一覧 1 回の既定取得件数。
pub const DEFAULT_EVENT_LIST_LIMIT: i64 = 20;
/// 一覧 1 回の最大取得件数。
pub const MAX_EVENT_LIST_LIMIT: i64 = 100;

/// 通知種別(product-specs/通知.md・er-diagram.md・0009_code_values.sql)。
pub const NOTIFICATION_KIND_EVENT_LIKE: i32 = 1;
pub const NOTIFICATION_KIND_EVENT_SHARE: i32 = 2;
pub const NOTIFICATION_KIND_NEW_EVENT: i32 = 5;
pub const NOTIFICATION_KIND_EVENT_PARTICIPATION: i32 = 6;
pub const NOTIFICATION_KIND_EVENT_CHAT: i32 = 7;
pub const NOTIFICATION_KIND_EVENT_REMINDER: i32 = 8;
/// 常にオンの通知種別(10〜12)。
pub const NOTIFICATION_KIND_EVENT_CANCELED: i32 = 10;
pub const NOTIFICATION_KIND_EVENT_SCHEDULE_OR_VENUE_CHANGED: i32 = 11;
pub const NOTIFICATION_KIND_EVENT_DELETED_BY_ADMIN: i32 = 12;

/// イベントID(`events.event_id`)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct EventId(pub i64);

/// イベントお知らせID(`event_announcements.announcement_id`)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct EventAnnouncementId(pub i64);

/// イベント質問・回答ID(`event_questions.question_id`)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct EventQuestionId(pub i64);

/// 開催形式(`events.venue_type`: 1=学内、2=学外、3=オンライン。0007_event_venue_type.sql)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[repr(i32)]
pub enum EventVenueType {
    OnCampus = 1,
    OffCampus = 2,
    Online = 3,
}

impl EventVenueType {
    pub fn code(self) -> i32 {
        self as i32
    }
}

impl TryFrom<i32> for EventVenueType {
    type Error = DomainError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::OnCampus),
            2 => Ok(Self::OffCampus),
            3 => Ok(Self::Online),
            other => Err(DomainError::Internal(format!("events.venue_type が想定外: {other}"))),
        }
    }
}

/// イベント状態(`events.event_status`: 1=開催予定、2=中止。ADR-0030)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[repr(i32)]
pub enum EventStatus {
    Scheduled = 1,
    Canceled = 2,
}

impl EventStatus {
    pub fn code(self) -> i32 {
        self as i32
    }
}

impl TryFrom<i32> for EventStatus {
    type Error = DomainError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::Scheduled),
            2 => Ok(Self::Canceled),
            other => Err(DomainError::Internal(format!("events.event_status が想定外: {other}"))),
        }
    }
}

/// イベント参加状態(`event_participations.participation_status`: 1=参加、2=取消。ADR-0014・ADR-0031)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[repr(i32)]
pub enum EventParticipationStatus {
    Participating = 1,
    Canceled = 2,
}

impl EventParticipationStatus {
    pub fn code(self) -> i32 {
        self as i32
    }
}

impl TryFrom<i32> for EventParticipationStatus {
    type Error = DomainError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::Participating),
            2 => Ok(Self::Canceled),
            other => Err(DomainError::Internal(format!(
                "event_participations.participation_status が想定外: {other}"
            ))),
        }
    }
}

/// イベント公開範囲(`events.visibility`: 1=学内全体、2=選んだ学科だけ。0010_visibility_targets.sql)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[repr(i32)]
pub enum EventVisibility {
    WholeCampus = 1,
    SelectedDepartments = 2,
}

impl EventVisibility {
    pub fn code(self) -> i32 {
        self as i32
    }
}

impl TryFrom<i32> for EventVisibility {
    type Error = DomainError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::WholeCampus),
            2 => Ok(Self::SelectedDepartments),
            other => Err(DomainError::Internal(format!("events.visibility が想定外: {other}"))),
        }
    }
}

/// イベント一覧の並び順(sd07-10)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventSort {
    /// 開催が近い順
    #[default]
    Soonest,
    /// 人気順
    Popular,
}

/// 閲覧者(公開範囲の判定と主催者表示名の補完に使う最小情報)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventViewer {
    pub user_id: UserId,
    pub user_type: UserType,
    pub department_id: Option<DepartmentId>,
    pub display_name: String,
}

impl EventViewer {
    /// product-specs/アカウントと設定.md・イベント.md の公開範囲ルールを純粋に判定する。
    /// - 学内全体(1): 全員閲覧可
    /// - 主催者本人: 常に閲覧可
    /// - 教職員(`UserType::Staff`): すべて閲覧可
    /// - 選んだ学科だけ(2): 閲覧者の所属学科が公開先に含まれる場合のみ閲覧可
    pub fn can_view(
        &self,
        organizer_id: UserId,
        visibility: EventVisibility,
        target_department_ids: &[DepartmentId],
    ) -> bool {
        if visibility == EventVisibility::WholeCampus {
            return true;
        }
        if organizer_id == self.user_id {
            return true;
        }
        if self.user_type == UserType::Staff {
            return true;
        }
        self.department_id.is_some_and(|dept| target_department_ids.contains(&dept))
    }
}

/// sd07 の絞り込み条件(主催者の所属カレッジ・学科・学年)。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EventFilter {
    pub college: Option<String>,
    pub department_id: Option<DepartmentId>,
    pub grade: Option<i32>,
}

impl EventFilter {
    pub fn normalized(
        college: Option<&str>,
        department_id: Option<i64>,
        grade: Option<i32>,
    ) -> DomainResult<Self> {
        let college = college.map(str::trim).filter(|s| !s.is_empty()).map(String::from);
        let department_id = match department_id {
            Some(id) if id <= 0 => {
                return Err(DomainError::Invalid("department_id は 1 以上にする".into()));
            }
            Some(id) => Some(DepartmentId(id)),
            None => None,
        };
        let grade = match grade {
            Some(g) if !(1..=4).contains(&g) => {
                return Err(DomainError::Invalid("学年は 1〜4 で指定する".into()));
            }
            other => other,
        };
        Ok(Self { college, department_id, grade })
    }
}

/// 残り定員を計算する(人数制限なしなら None)。
pub fn remaining_capacity(
    has_capacity: bool,
    capacity: Option<i32>,
    participant_count: i64,
) -> Option<i64> {
    if has_capacity { capacity.map(|c| (i64::from(c) - participant_count).max(0)) } else { None }
}

/// 申込締切(空なら開始日時)を過ぎているか判定する(sd08-18・sd08-31)。
pub fn is_entry_closed(
    starts_at: DateTime<Utc>,
    entry_deadline: Option<DateTime<Utc>>,
    now: DateTime<Utc>,
) -> bool {
    now >= entry_deadline.unwrap_or(starts_at)
}

/// 日本時間(UTC+9)での翌日日付文字列(`YYYY-MM-DD`)を計算する(sd42)。
pub fn jst_tomorrow_date_string(now: DateTime<Utc>) -> String {
    let jst_now = now + chrono::TimeDelta::hours(9);
    let tomorrow = jst_now.date_naive() + chrono::TimeDelta::days(1);
    tomorrow.format("%Y-%m-%d").to_string()
}

// === バリデーション関数 =================================================================

/// イベント名を検証する(必須・255 文字以内)。
pub fn validate_event_title(raw: &str) -> DomainResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(DomainError::Invalid("イベント名を入力してください".into()));
    }
    if trimmed.chars().count() > MAX_EVENT_TITLE_CHARS {
        return Err(DomainError::Invalid(format!(
            "イベント名は {MAX_EVENT_TITLE_CHARS} 文字以内で入力してください"
        )));
    }
    Ok(trimmed.to_string())
}

/// 主催者の表示名を検証する(空なら投稿者の表示名を補完、100 文字以内: sd09-34)。
pub fn validate_organizer_display_name(
    raw: Option<&str>,
    fallback_display_name: &str,
) -> DomainResult<String> {
    let chosen = raw
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| fallback_display_name.trim());
    if chosen.is_empty() {
        return Err(DomainError::Invalid("主催者の表示名を入力してください".into()));
    }
    if chosen.chars().count() > MAX_ORGANIZER_DISPLAY_NAME_CHARS {
        return Err(DomainError::Invalid(format!(
            "主催者の表示名は {MAX_ORGANIZER_DISPLAY_NAME_CHARS} 文字以内で入力してください"
        )));
    }
    Ok(chosen.to_string())
}

/// 日時の条件を検証する(product-specs/イベント.md・0011_time_order_and_search_history_key.sql)。
/// - 終了は開始より後
/// - 開場時刻は入力されていれば開始より前
/// - 申込締切は入力されていれば開始より前
pub fn validate_event_times(
    starts_at: DateTime<Utc>,
    ends_at: DateTime<Utc>,
    doors_open_at: Option<DateTime<Utc>>,
    entry_deadline: Option<DateTime<Utc>>,
) -> DomainResult<()> {
    if ends_at <= starts_at {
        return Err(DomainError::Invalid("終了日時は開始日時より後にしてください".into()));
    }
    if let Some(doors) = doors_open_at
        && doors >= starts_at
    {
        return Err(DomainError::Invalid("開場時刻は開始日時より前にしてください".into()));
    }
    if let Some(deadline) = entry_deadline
        && deadline >= starts_at
    {
        return Err(DomainError::Invalid("申込締切は開始日時より前にしてください".into()));
    }
    Ok(())
}

/// 開催形式と場所(施設ID / 自由入力場所)を検証する(product-specs/イベント.md・0007_event_venue_type.sql)。
pub fn validate_event_venue(
    venue_type: EventVenueType,
    facility_id: Option<FacilityId>,
    place: Option<&str>,
) -> DomainResult<(Option<FacilityId>, Option<String>)> {
    let trimmed_place = place.map(str::trim).filter(|s| !s.is_empty());
    match venue_type {
        EventVenueType::OnCampus => {
            let fid = facility_id.ok_or_else(|| {
                DomainError::Invalid("学内イベントでは施設を選んでください".into())
            })?;
            if fid.0 <= 0 {
                return Err(DomainError::Invalid("施設ID が不正です".into()));
            }
            if trimmed_place.is_some() {
                return Err(DomainError::Invalid(
                    "学内イベントでは自由入力の場所を指定できません".into(),
                ));
            }
            Ok((Some(fid), None))
        }
        EventVenueType::OffCampus | EventVenueType::Online => {
            if facility_id.is_some() {
                return Err(DomainError::Invalid(
                    "学外・オンラインイベントでは施設ID を指定できません".into(),
                ));
            }
            let p = trimmed_place.ok_or_else(|| {
                DomainError::Invalid("開催場所または URL を入力してください".into())
            })?;
            if p.chars().count() > MAX_EVENT_PLACE_CHARS {
                return Err(DomainError::Invalid(format!(
                    "場所は {MAX_EVENT_PLACE_CHARS} 文字以内で入力してください"
                )));
            }
            Ok((None, Some(p.to_string())))
        }
    }
}

/// 公開範囲と公開先学科ID を検証・重複除去する(product-specs/イベント.md・アカウントと設定.md)。
pub fn validate_event_visibility(
    visibility: EventVisibility,
    department_ids: &[DepartmentId],
) -> DomainResult<Vec<DepartmentId>> {
    let mut seen = HashSet::new();
    let mut deduped = Vec::new();
    for &id in department_ids {
        if id.0 <= 0 {
            return Err(DomainError::Invalid("公開先の学科ID が不正です".into()));
        }
        if seen.insert(id) {
            deduped.push(id);
        }
    }
    match visibility {
        EventVisibility::WholeCampus => {
            if !deduped.is_empty() {
                return Err(DomainError::Invalid(
                    "公開範囲が学内全体のときは公開先学科を指定できません".into(),
                ));
            }
        }
        EventVisibility::SelectedDepartments => {
            if deduped.is_empty() {
                return Err(DomainError::Invalid(
                    "公開範囲が選んだ学科だけのときは学科を 1 つ以上選んでください".into(),
                ));
            }
        }
    }
    Ok(deduped)
}

/// 人数制限と定員を検証する(product-specs/イベント.md・0003_events_capacity_check.sql)。
pub fn validate_event_capacity(
    has_capacity: bool,
    capacity: Option<i32>,
) -> DomainResult<Option<i32>> {
    match (has_capacity, capacity) {
        (true, Some(c)) if c >= 1 => Ok(Some(c)),
        (true, _) => {
            Err(DomainError::Invalid("人数制限ありのときは定員を 1 人以上にしてください".into()))
        }
        (false, None) => Ok(None),
        (false, Some(_)) => {
            Err(DomainError::Invalid("人数制限なしのときは定員を指定できません".into()))
        }
    }
}

/// イベント説明を検証する(任意・800 文字以内)。
pub fn validate_event_description(raw: Option<&str>) -> DomainResult<Option<String>> {
    match raw.map(str::trim).filter(|s| !s.is_empty()) {
        None => Ok(None),
        Some(s) if s.chars().count() > MAX_EVENT_DESCRIPTION_CHARS => Err(DomainError::Invalid(
            format!("説明は {MAX_EVENT_DESCRIPTION_CHARS} 文字以内で入力してください"),
        )),
        Some(s) => Ok(Some(s.to_string())),
    }
}

/// 中止理由を検証する(必須・500 文字以内: sd08-149・product-specs/イベント.md)。
pub fn validate_cancel_reason(raw: &str) -> DomainResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(DomainError::Invalid("中止理由を入力してください".into()));
    }
    if trimmed.chars().count() > MAX_CANCEL_REASON_CHARS {
        return Err(DomainError::Invalid(format!(
            "中止理由は {MAX_CANCEL_REASON_CHARS} 文字以内で入力してください"
        )));
    }
    Ok(trimmed.to_string())
}

/// お知らせ本文を検証する(必須・300 文字以内: sd08-66)。
pub fn validate_announcement_body(raw: &str) -> DomainResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(DomainError::Invalid("お知らせの本文を入力してください".into()));
    }
    if trimmed.chars().count() > MAX_ANNOUNCEMENT_BODY_CHARS {
        return Err(DomainError::Invalid(format!(
            "お知らせの本文は {MAX_ANNOUNCEMENT_BODY_CHARS} 文字以内で入力してください"
        )));
    }
    Ok(trimmed.to_string())
}

/// 質問・回答本文を検証する(必須・300 文字以内: sd08-88・106)。
pub fn validate_question_body(raw: &str) -> DomainResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(DomainError::Invalid("本文を入力してください".into()));
    }
    if trimmed.chars().count() > MAX_QUESTION_BODY_CHARS {
        return Err(DomainError::Invalid(format!(
            "本文は {MAX_QUESTION_BODY_CHARS} 文字以内で入力してください"
        )));
    }
    Ok(trimmed.to_string())
}

/// limit / offset を検証して既定値を補う。
pub fn normalize_event_list_limit_offset(
    limit: Option<i64>,
    offset: Option<i64>,
) -> DomainResult<(i64, i64)> {
    let limit = limit.unwrap_or(DEFAULT_EVENT_LIST_LIMIT);
    let offset = offset.unwrap_or(0);
    if !(1..=MAX_EVENT_LIST_LIMIT).contains(&limit) {
        return Err(DomainError::Invalid(format!(
            "limit は 1〜{MAX_EVENT_LIST_LIMIT} で指定してください"
        )));
    }
    if offset < 0 {
        return Err(DomainError::Invalid("offset は 0 以上にしてください".into()));
    }
    Ok((limit, offset))
}

// === DTO / 永続化モデル =================================================================

/// sd09 新規登録の検証済みデータ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreateEventData {
    pub title: String,
    pub organizer_display_name: String,
    pub cover_image_path: Option<String>,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    pub doors_open_at: Option<DateTime<Utc>>,
    pub venue_type: EventVenueType,
    pub facility_id: Option<FacilityId>,
    pub place: Option<String>,
    pub visibility: EventVisibility,
    pub department_ids: Vec<DepartmentId>,
    pub has_capacity: bool,
    pub capacity: Option<i32>,
    pub entry_deadline: Option<DateTime<Utc>>,
    pub description: Option<String>,
}

/// sd09 編集更新の検証済みデータ(`has_capacity` は既存値のまま変えない)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateEventData {
    pub title: String,
    pub organizer_display_name: String,
    pub cover_image_path: Option<String>,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    pub doors_open_at: Option<DateTime<Utc>>,
    pub venue_type: EventVenueType,
    pub facility_id: Option<FacilityId>,
    pub place: Option<String>,
    pub visibility: EventVisibility,
    pub department_ids: Vec<DepartmentId>,
    pub capacity: Option<i32>,
    pub entry_deadline: Option<DateTime<Utc>>,
    pub description: Option<String>,
}

/// DM から取得したイベント一覧 1 件(カバー画像 URL 署名変換前)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredEventListItem {
    pub event_id: EventId,
    pub organizer_id: UserId,
    pub organizer_display_name: String,
    pub title: String,
    pub cover_image_path: Option<String>,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    pub doors_open_at: Option<DateTime<Utc>>,
    pub venue_type: EventVenueType,
    pub facility_id: Option<FacilityId>,
    pub facility_name: Option<String>,
    pub building_id: Option<BuildingId>,
    pub building_name: Option<String>,
    pub floor_number: Option<i32>,
    pub place: Option<String>,
    pub visibility: EventVisibility,
    pub visibility_department_ids: Vec<DepartmentId>,
    pub has_capacity: bool,
    pub capacity: Option<i32>,
    pub entry_deadline: Option<DateTime<Utc>>,
    pub description: Option<String>,
    pub event_status: EventStatus,
    pub cancel_reason: Option<String>,
    pub canceled_at: Option<DateTime<Utc>>,
    pub like_count: i32,
    pub share_count: i32,
    pub liked_by_me: bool,
    pub shared_by_me: bool,
    pub participant_count: i64,
    pub my_participation_status: Option<EventParticipationStatus>,
    pub posted_at: DateTime<Utc>,
}

/// API 応答のイベント一覧 1 件(sd07)。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EventListItem {
    pub event_id: EventId,
    pub organizer_id: UserId,
    pub organizer_display_name: String,
    pub title: String,
    pub cover_image_url: Option<String>,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    pub doors_open_at: Option<DateTime<Utc>>,
    pub venue_type: EventVenueType,
    pub facility_id: Option<FacilityId>,
    pub facility_name: Option<String>,
    pub building_id: Option<BuildingId>,
    pub building_name: Option<String>,
    pub floor_number: Option<i32>,
    pub place: Option<String>,
    pub visibility: EventVisibility,
    pub visibility_department_ids: Vec<DepartmentId>,
    pub has_capacity: bool,
    pub capacity: Option<i32>,
    pub entry_deadline: Option<DateTime<Utc>>,
    pub description: Option<String>,
    pub event_status: EventStatus,
    pub cancel_reason: Option<String>,
    pub canceled_at: Option<DateTime<Utc>>,
    pub like_count: i32,
    pub share_count: i32,
    pub liked_by_me: bool,
    pub shared_by_me: bool,
    pub participant_count: i64,
    pub remaining_capacity: Option<i64>,
    pub my_participation_status: Option<EventParticipationStatus>,
    pub is_organizer: bool,
    pub is_entry_closed: bool,
    pub posted_at: DateTime<Utc>,
}

impl StoredEventListItem {
    pub fn into_list_item(
        self,
        viewer_id: UserId,
        cover_image_url: Option<String>,
        now: DateTime<Utc>,
    ) -> EventListItem {
        let rem = remaining_capacity(self.has_capacity, self.capacity, self.participant_count);
        let closed = is_entry_closed(self.starts_at, self.entry_deadline, now);
        let is_organizer = self.organizer_id == viewer_id;
        EventListItem {
            event_id: self.event_id,
            organizer_id: self.organizer_id,
            organizer_display_name: self.organizer_display_name,
            title: self.title,
            cover_image_url,
            starts_at: self.starts_at,
            ends_at: self.ends_at,
            doors_open_at: self.doors_open_at,
            venue_type: self.venue_type,
            facility_id: self.facility_id,
            facility_name: self.facility_name,
            building_id: self.building_id,
            building_name: self.building_name,
            floor_number: self.floor_number,
            place: self.place,
            visibility: self.visibility,
            visibility_department_ids: self.visibility_department_ids,
            has_capacity: self.has_capacity,
            capacity: self.capacity,
            entry_deadline: self.entry_deadline,
            description: self.description,
            event_status: self.event_status,
            cancel_reason: self.cancel_reason,
            canceled_at: self.canceled_at,
            like_count: self.like_count,
            share_count: self.share_count,
            liked_by_me: self.liked_by_me,
            shared_by_me: self.shared_by_me,
            participant_count: self.participant_count,
            remaining_capacity: rem,
            my_participation_status: self.my_participation_status,
            is_organizer,
            is_entry_closed: closed,
            posted_at: self.posted_at,
        }
    }
}

/// イベントお知らせ 1 件(sd08)。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EventAnnouncementItem {
    pub announcement_id: EventAnnouncementId,
    pub event_id: EventId,
    pub author_id: UserId,
    pub author_display_name: String,
    pub body: String,
    pub posted_at: DateTime<Utc>,
}

/// DM から取得した質問・回答の 1 行。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredEventQuestion {
    pub question_id: EventQuestionId,
    pub event_id: EventId,
    pub reply_to_id: Option<EventQuestionId>,
    pub author_id: UserId,
    pub author_display_name: String,
    pub body: String,
    pub posted_at: DateTime<Utc>,
}

/// API 応答の質問への回答 1 件(sd08)。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EventQuestionReplyItem {
    pub question_id: EventQuestionId,
    pub event_id: EventId,
    pub reply_to_id: EventQuestionId,
    pub author_id: UserId,
    pub author_display_name: String,
    pub is_organizer: bool,
    pub is_mine: bool,
    pub body: String,
    pub posted_at: DateTime<Utc>,
    pub can_delete: bool,
}

/// API 応答の質問 1 件と配下の回答一覧(sd08)。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EventQuestionItem {
    pub question_id: EventQuestionId,
    pub event_id: EventId,
    pub author_id: UserId,
    pub author_display_name: String,
    pub is_mine: bool,
    pub body: String,
    pub posted_at: DateTime<Utc>,
    pub can_delete: bool,
    pub can_reply: bool,
    pub replies: Vec<EventQuestionReplyItem>,
}

/// DM から取得したイベント詳細(カバー画像 URL 署名変換前)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredEventDetail {
    pub event: StoredEventListItem,
    pub announcements: Vec<EventAnnouncementItem>,
    pub questions: Vec<StoredEventQuestion>,
}

/// API 応答のイベント詳細(sd08・sd09)。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EventDetail {
    pub event_id: EventId,
    pub organizer_id: UserId,
    pub organizer_display_name: String,
    pub title: String,
    pub cover_image_url: Option<String>,
    pub has_cover_image: bool,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    pub doors_open_at: Option<DateTime<Utc>>,
    pub venue_type: EventVenueType,
    pub facility_id: Option<FacilityId>,
    pub facility_name: Option<String>,
    pub building_id: Option<BuildingId>,
    pub building_name: Option<String>,
    pub floor_number: Option<i32>,
    pub place: Option<String>,
    pub visibility: EventVisibility,
    pub visibility_department_ids: Vec<DepartmentId>,
    pub has_capacity: bool,
    pub capacity: Option<i32>,
    pub entry_deadline: Option<DateTime<Utc>>,
    pub description: Option<String>,
    pub event_status: EventStatus,
    pub cancel_reason: Option<String>,
    pub canceled_at: Option<DateTime<Utc>>,
    pub like_count: i32,
    pub share_count: i32,
    pub liked_by_me: bool,
    pub shared_by_me: bool,
    pub participant_count: i64,
    pub remaining_capacity: Option<i64>,
    pub my_participation_status: Option<EventParticipationStatus>,
    pub is_organizer: bool,
    pub is_entry_closed: bool,
    pub posted_at: DateTime<Utc>,
    pub announcements: Vec<EventAnnouncementItem>,
    pub questions: Vec<EventQuestionItem>,
    pub unanswered_question_count: i64,
}

impl StoredEventDetail {
    /// 質問一覧と回答一覧を 1 段構造にまとめ、未回答件数と操作可否フラグを付けて `EventDetail` に変換する。
    pub fn into_detail(
        self,
        viewer_id: UserId,
        cover_image_url: Option<String>,
        now: DateTime<Utc>,
    ) -> EventDetail {
        let has_cover_image = self.event.cover_image_path.is_some();
        let organizer_id = self.event.organizer_id;
        let is_canceled = self.event.event_status == EventStatus::Canceled;
        let item = self.event.into_list_item(viewer_id, cover_image_url, now);

        let mut roots: Vec<StoredEventQuestion> = Vec::new();
        let mut replies_by_parent: std::collections::HashMap<
            EventQuestionId,
            Vec<StoredEventQuestion>,
        > = std::collections::HashMap::new();
        for q in self.questions {
            match q.reply_to_id {
                None => roots.push(q),
                Some(parent_id) => replies_by_parent.entry(parent_id).or_default().push(q),
            }
        }

        // 質問は新しい順(sd08-102: 新しい質問は先頭)、回答は古い順(sd08-123: 返信は下に追記)
        roots.sort_by(|a, b| {
            b.posted_at.cmp(&a.posted_at).then_with(|| b.question_id.0.cmp(&a.question_id.0))
        });

        let mut unanswered_question_count = 0i64;
        let mut questions = Vec::with_capacity(roots.len());
        for root in roots {
            let mut raw_replies = replies_by_parent.remove(&root.question_id).unwrap_or_default();
            raw_replies.sort_by(|a, b| {
                a.posted_at.cmp(&b.posted_at).then_with(|| a.question_id.0.cmp(&b.question_id.0))
            });
            let has_organizer_reply = raw_replies.iter().any(|r| r.author_id == organizer_id);
            if !has_organizer_reply {
                unanswered_question_count += 1;
            }
            let replies: Vec<EventQuestionReplyItem> = raw_replies
                .into_iter()
                .map(|r| EventQuestionReplyItem {
                    question_id: r.question_id,
                    event_id: r.event_id,
                    reply_to_id: root.question_id,
                    author_id: r.author_id,
                    author_display_name: r.author_display_name,
                    is_organizer: r.author_id == organizer_id,
                    is_mine: r.author_id == viewer_id,
                    body: r.body,
                    posted_at: r.posted_at,
                    can_delete: r.author_id == viewer_id || organizer_id == viewer_id,
                })
                .collect();
            let can_reply =
                !is_canceled && (viewer_id == organizer_id || viewer_id == root.author_id);
            let can_delete = root.author_id == viewer_id || organizer_id == viewer_id;
            questions.push(EventQuestionItem {
                question_id: root.question_id,
                event_id: root.event_id,
                author_id: root.author_id,
                author_display_name: root.author_display_name,
                is_mine: root.author_id == viewer_id,
                body: root.body,
                posted_at: root.posted_at,
                can_delete,
                can_reply,
                replies,
            });
        }

        EventDetail {
            event_id: item.event_id,
            organizer_id: item.organizer_id,
            organizer_display_name: item.organizer_display_name,
            title: item.title,
            cover_image_url: item.cover_image_url,
            has_cover_image,
            starts_at: item.starts_at,
            ends_at: item.ends_at,
            doors_open_at: item.doors_open_at,
            venue_type: item.venue_type,
            facility_id: item.facility_id,
            facility_name: item.facility_name,
            building_id: item.building_id,
            building_name: item.building_name,
            floor_number: item.floor_number,
            place: item.place,
            visibility: item.visibility,
            visibility_department_ids: item.visibility_department_ids,
            has_capacity: item.has_capacity,
            capacity: item.capacity,
            entry_deadline: item.entry_deadline,
            description: item.description,
            event_status: item.event_status,
            cancel_reason: item.cancel_reason,
            canceled_at: item.canceled_at,
            like_count: item.like_count,
            share_count: item.share_count,
            liked_by_me: item.liked_by_me,
            shared_by_me: item.shared_by_me,
            participant_count: item.participant_count,
            remaining_capacity: item.remaining_capacity,
            my_participation_status: item.my_participation_status,
            is_organizer: item.is_organizer,
            is_entry_closed: item.is_entry_closed,
            posted_at: item.posted_at,
            announcements: self.announcements,
            questions,
            unanswered_question_count,
        }
    }
}

/// sd07 イベント一覧応答。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EventListOutcome {
    pub events: Vec<EventListItem>,
}

/// sd10-12〜14: イベント絞り込み件数応答。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EventCountOutcome {
    pub count: i64,
}

/// sd07-41〜56: いいね切り替え応答。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EventLikeToggleOutcome {
    pub event_id: EventId,
    pub liked: bool,
    pub like_count: i32,
}

/// sd07-58〜73: 共有切り替え応答。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EventShareToggleOutcome {
    pub event_id: EventId,
    pub shared: bool,
    pub share_count: i32,
}

/// sd08-27〜51: イベント参加登録応答。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EventJoinOutcome {
    pub event_id: EventId,
    pub joined: bool,
    pub already_joined: bool,
    pub participant_count: i64,
    pub remaining_capacity: Option<i64>,
}

/// sd08-55〜65: イベント参加取り消し応答。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EventCancelParticipationOutcome {
    pub event_id: EventId,
    pub canceled: bool,
    pub participant_count: i64,
    pub remaining_capacity: Option<i64>,
}

/// sd40: イベント削除応答。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DeleteEventOutcome {
    pub event_id: EventId,
    pub status: &'static str,
}

/// sd08-131〜138: 質問・回答削除応答。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DeleteEventQuestionOutcome {
    pub question_id: EventQuestionId,
    pub status: &'static str,
}

/// sd42: 前日のお知らせ実行結果。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DayBeforeRemindersOutcome {
    pub target_date_jst: String,
    pub event_count: i64,
    pub notified_count: u64,
}

/// 公開範囲内のイベント最小メタ情報(リアクション・参加取消・お知らせ・質問・中止で参照)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisibleEventMeta {
    pub event_id: EventId,
    pub organizer_id: UserId,
    pub title: String,
    pub starts_at: DateTime<Utc>,
    pub event_status: EventStatus,
    pub has_capacity: bool,
    pub capacity: Option<i32>,
}

/// sd08-28〜30: 参加登録のために排他ロックしたイベント情報。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LockedEventForJoin {
    pub event_id: EventId,
    pub organizer_id: UserId,
    pub title: String,
    pub starts_at: DateTime<Utc>,
    pub entry_deadline: Option<DateTime<Utc>>,
    pub event_status: EventStatus,
    pub has_capacity: bool,
    pub capacity: Option<i32>,
}

/// sd09-48〜49: 編集のために排他ロックしたイベント情報。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LockedEventForEdit {
    pub event_id: EventId,
    pub organizer_id: UserId,
    pub title: String,
    pub cover_image_path: Option<String>,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    pub doors_open_at: Option<DateTime<Utc>>,
    pub venue_type: EventVenueType,
    pub facility_id: Option<FacilityId>,
    pub place: Option<String>,
    pub visibility: EventVisibility,
    pub visibility_department_ids: Vec<DepartmentId>,
    pub has_capacity: bool,
    pub capacity: Option<i32>,
    pub event_status: EventStatus,
}

/// sd08-108・132: 質問・回答の最小メタ情報。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventQuestionMeta {
    pub question_id: EventQuestionId,
    pub event_id: EventId,
    pub reply_to_id: Option<EventQuestionId>,
    pub author_id: UserId,
}

/// sd40-3〜5: 削除可否判定に使うイベントの最小情報。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventDeleteTarget {
    pub event_id: EventId,
    pub organizer_id: UserId,
    pub title: String,
    pub starts_at: DateTime<Utc>,
    pub event_status: EventStatus,
    pub visibility: EventVisibility,
    pub visibility_department_ids: Vec<DepartmentId>,
}

/// sd42-3〜5: 翌日開催の対象イベント。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TomorrowEventTarget {
    pub event_id: EventId,
    pub title: String,
    pub starts_at: DateTime<Utc>,
}

// === DM の trait(ADR-0086) ==============================================================

/// sd08-28〜47: イベント参加登録を排他ロック(`SELECT FOR UPDATE`)付き 1 トランザクションで行う操作境界(ADR-0086 の形 2)。
/// 図では イベントDM(手順 28〜30・46〜47)と イベント参加申請DM(手順 31〜36)に分かれているが、
/// 定員判定と参加 UPSERT を同一ロック下で実行しつつ業務判断を app に置くため 1 つの trait にした。
#[async_trait]
pub trait EventJoinTx: Send {
    /// sd08-28〜30: 公開範囲内・未削除のイベントを `FOR UPDATE` で排他ロックして取得する。範囲外・削除済みは None。
    async fn lock_visible_event(
        &mut self,
        event_id: EventId,
        viewer: &EventViewer,
    ) -> DomainResult<Option<LockedEventForJoin>>;

    /// 自分の現在の参加状態(未削除行)を取得する。
    async fn find_my_participation(
        &mut self,
        event_id: EventId,
        user_id: UserId,
    ) -> DomainResult<Option<EventParticipationStatus>>;

    /// sd08-31〜33: 状態が「参加」かつ未削除の行数を数える。
    async fn count_participants(&mut self, event_id: EventId) -> DomainResult<i64>;

    /// sd08-34〜36: なければ INSERT、取消行なら参加に戻す UPDATE(`ON CONFLICT DO UPDATE`)を実行する。
    /// 1 行登録・更新できたら `true`、すでに参加中なら `false`。
    async fn upsert_participation(
        &mut self,
        event_id: EventId,
        user_id: UserId,
        applied_at: DateTime<Utc>,
    ) -> DomainResult<bool>;

    /// sd08-46〜47: トランザクションを確定してロックを解除する。呼ばずにドロップするとロールバック。
    async fn commit(self: Box<Self>) -> DomainResult<()>;
}

/// sd09-48〜55: イベント編集を排他ロック(`SELECT FOR UPDATE`)付き 1 トランザクションで行う操作境界(ADR-0086 の形 2)。
/// 図では イベントDM(手順 48〜49・53〜55)と イベント参加申請DM(手順 50〜52)と公開先DMに分かれているが、
/// 参加人数下限の確認と本体・公開先更新を同一ロック下で実行しつつ業務判断を app に置くため 1 つの trait にした。
#[async_trait]
pub trait EventEditTx: Send {
    /// sd09-48〜49: 未削除のイベントを `FOR UPDATE` で排他ロックして取得する(公開先学科も含む)。
    async fn lock_event_for_edit(
        &mut self,
        event_id: EventId,
    ) -> DomainResult<Option<LockedEventForEdit>>;

    /// sd09-50〜52: 現在の参加人数(状態が「参加」かつ未削除)を数える。
    async fn count_participants(&mut self, event_id: EventId) -> DomainResult<i64>;

    /// sd09-53〜55: イベント本体と公開先学科(`event_visibility_targets`)を更新する。
    /// 図のとおり「主催者で、中止していない場合だけ」更新する(app の確認に加えて SQL の条件でも守る)。
    /// 主催者が違う・中止済み・削除済みなら何も変えず `false`。
    async fn update_event(
        &mut self,
        event_id: EventId,
        organizer_id: UserId,
        input: &UpdateEventData,
    ) -> DomainResult<bool>;

    /// トランザクションを確定してロックを解除する。呼ばずにドロップするとロールバック。
    async fn commit(self: Box<Self>) -> DomainResult<()>;
}

/// イベントDM・イベント参加申請DM・イベントお知らせDM・イベント質問DM・いいねDM・共有DM・公開先DM の責務。
/// 複数表更新(新規作成・いいね/共有切り替え・sd40 削除)は 1 トランザクションにまとめる(ADR-0086 の形 1)。
#[async_trait]
pub trait EventRepo: Send + Sync {
    /// 閲覧者(区分・所属学科・表示名)を取得する。
    async fn find_viewer(&self, user_id: UserId) -> DomainResult<Option<EventViewer>>;

    /// 対象ユーザーが利用中(未削除かつ Google アカウントが利用中)かを返す(sd22)。
    async fn is_active_user(&self, user_id: UserId) -> DomainResult<bool>;

    /// sd07-3〜8・12〜17・21〜26・33〜38: 公開範囲内で、中止したものは開催日(JST)が終わるまでのイベント一覧を取得する。
    #[allow(clippy::too_many_arguments)]
    async fn list_events(
        &self,
        viewer: &EventViewer,
        filter: &EventFilter,
        sort: EventSort,
        participating_only: bool,
        now: DateTime<Utc>,
        limit: i64,
        offset: i64,
    ) -> DomainResult<Vec<StoredEventListItem>>;

    /// sd10-12〜14: 公開範囲内で、中止したものは開催日(JST)が終わるまでのうち、絞り込み条件に該当するイベント件数を数える。
    async fn count_events(
        &self,
        viewer: &EventViewer,
        filter: &EventFilter,
        participating_only: bool,
        now: DateTime<Utc>,
    ) -> DomainResult<i64>;

    /// sd19-11〜18・sd22-21〜25: 指定ユーザーが主催または参加中(状態=参加・未削除)のイベントのうち、
    /// 閲覧者の公開範囲内で、中止したものは開催日(JST)が終わるまでのイベントを開始日時昇順で取得する。
    async fn list_user_events(
        &self,
        target_user_id: UserId,
        viewer: &EventViewer,
        now: DateTime<Utc>,
        limit: i64,
        offset: i64,
    ) -> DomainResult<Vec<StoredEventListItem>>;

    /// sd08-3〜14: 公開範囲内のイベント詳細(参加人数・自分の参加状況・お知らせ・質問/回答)を取得する。
    async fn find_visible_event_detail(
        &self,
        event_id: EventId,
        viewer: &EventViewer,
    ) -> DomainResult<Option<StoredEventDetail>>;

    /// sd07・sd08: 公開範囲内の未削除イベント最小メタ情報を取得する。範囲外・削除済みは None。
    async fn find_visible_event_meta(
        &self,
        event_id: EventId,
        viewer: &EventViewer,
    ) -> DomainResult<Option<VisibleEventMeta>>;

    /// sd09-36〜38: イベントと公開先学科を 1 Tx で新規登録する(ADR-0086 の形 1)。
    async fn create_event(
        &self,
        organizer_id: UserId,
        input: &CreateEventData,
        now: DateTime<Utc>,
    ) -> DomainResult<EventId>;

    /// sd08-28: 参加登録用の排他ロック付きトランザクションを開始する(ADR-0086 の形 2)。
    async fn begin_join(&self) -> DomainResult<Box<dyn EventJoinTx>>;

    /// sd09-48: 編集用の排他ロック付きトランザクションを開始する(ADR-0086 の形 2)。
    async fn begin_edit(&self) -> DomainResult<Box<dyn EventEditTx>>;

    /// sd08-56〜58: 中止していないイベントの、状態が「参加」の自分の行だけを「取消」にする。
    /// 戻り値は `(1 行更新できたか, 更新後の参加人数)`。
    async fn cancel_participation(
        &self,
        event_id: EventId,
        user_id: UserId,
    ) -> DomainResult<(bool, i64)>;

    /// sd07-42〜52: イベントへのいいねを切り替え、`like_count = like_count ± 1` を 1 Tx で更新する(ADR-0009・ADR-0011・ADR-0086)。
    async fn toggle_like(
        &self,
        user_id: UserId,
        event_id: EventId,
        now: DateTime<Utc>,
    ) -> DomainResult<EventLikeToggleOutcome>;

    /// sd07-59〜69: イベントの共有を切り替え、`share_count = share_count ± 1` を 1 Tx で更新する(ADR-0009・ADR-0011・ADR-0086)。
    async fn toggle_share(
        &self,
        user_id: UserId,
        event_id: EventId,
        now: DateTime<Utc>,
    ) -> DomainResult<EventShareToggleOutcome>;

    /// sd08-71〜73: お知らせを登録する。
    async fn create_announcement(
        &self,
        event_id: EventId,
        author_id: UserId,
        body: &str,
        now: DateTime<Utc>,
    ) -> DomainResult<EventAnnouncementItem>;

    /// sd08-74〜76・sd08-153〜155・sd09-56〜58・sd42-6〜8: 状態が「参加」かつ未削除の参加者 ID 一覧を取得する。
    async fn list_active_participant_ids(&self, event_id: EventId) -> DomainResult<Vec<UserId>>;

    /// sd08-93〜95・sd08-114〜116: 質問または回答を登録する。
    /// イベントが中止済み・削除済みなら何も書かず `Conflict`(回答なら「中止したイベントには返信できません」、
    /// 質問なら「中止したイベントには質問できません」)。
    async fn create_question(
        &self,
        event_id: EventId,
        author_id: UserId,
        reply_to_id: Option<EventQuestionId>,
        body: &str,
        now: DateTime<Utc>,
    ) -> DomainResult<StoredEventQuestion>;

    /// sd08-108〜110・sd08-132: 未削除の質問・回答の最小メタ情報を取得する。
    async fn find_question(
        &self,
        event_id: EventId,
        question_id: EventQuestionId,
    ) -> DomainResult<Option<EventQuestionMeta>>;

    /// sd08-132〜134: 質問・回答を論理削除する(質問なら配下の回答もまとめて削除)。
    async fn soft_delete_question(
        &self,
        event_id: EventId,
        question_id: EventQuestionId,
        deleted_at: DateTime<Utc>,
    ) -> DomainResult<bool>;

    /// sd08-150〜152: 主催者で、開始日時より前で、中止していない場合だけイベントを中止にする。
    async fn cancel_event(
        &self,
        event_id: EventId,
        organizer_id: UserId,
        cancel_reason: &str,
        canceled_at: DateTime<Utc>,
    ) -> DomainResult<bool>;

    /// sd40-3〜5: 削除可否判定に使う未削除イベントの最小情報を取得する。
    async fn find_event_for_delete(
        &self,
        event_id: EventId,
    ) -> DomainResult<Option<EventDeleteTarget>>;

    /// sd40-6〜32: イベント行をロックし、参加者一覧を取得したうえで
    /// イベント参加・お知らせ・質問/回答・いいね・共有・イベントを 1 Tx で論理削除する(ADR-0086 の形 1)。
    /// すでに削除済みなら `Ok(None)`、削除できたら `Ok(Some(削除時点の参加者ID一覧))`。
    async fn soft_delete_event(
        &self,
        event_id: EventId,
        deleted_at: DateTime<Utc>,
    ) -> DomainResult<Option<Vec<UserId>>>;

    /// sd42-3〜5: 翌日(JST)に開催する未削除・未中止のイベント一覧を取得する。
    async fn list_tomorrow_active_events(
        &self,
        now: DateTime<Utc>,
    ) -> DomainResult<Vec<TomorrowEventTarget>>;
}

/// 他機能(学内マップ sd13・管理イベント sd36/38・カレンダー sd11・検索 sd15)から
/// イベント(`events`・`event_participations`)を読み取る共通の読み取り専用 DM(ADR-0096)。
/// 実装は `infra::pg_events::PgEventRepo` に 1 本化する。
#[async_trait]
pub trait EventQueryRepo: Send + Sync {
    // --- 学内マップ(sd13) ---
    /// sd13-30〜32: その階のイベントを取得する(公開範囲内、学内のみ、中止は開催日当日まで)。
    async fn list_visible_by_floor(
        &self,
        building_id: BuildingId,
        floor_number: i32,
        viewer_id: UserId,
        now: DateTime<Utc>,
    ) -> DomainResult<Vec<FloorEventItem>>;

    /// C13(sd13・施設.md): 屋外のイベントを取得する(公開範囲内、学内のみ、中止は開催日当日まで)。
    async fn list_visible_outdoor(
        &self,
        viewer_id: UserId,
        now: DateTime<Utc>,
    ) -> DomainResult<Vec<FloorEventItem>>;

    // --- 管理者イベント照会(sd36・sd38) ---
    /// sd36-3〜11・15〜23: 削除済みを除く全イベントを参加人数・通報件数つきで取得する。
    async fn list_admin_events(
        &self,
        keyword: Option<&str>,
        status: AdminEventStatusFilter,
        now: DateTime<Utc>,
    ) -> DomainResult<Vec<AdminEventListItem>>;

    /// sd36-25〜26・sd38-21〜22: 管理者向けイベント詳細を 1 件取得する(削除済みは None)。
    async fn find_admin_event_detail(
        &self,
        event_id: AdminEventId,
        now: DateTime<Utc>,
    ) -> DomainResult<Option<AdminEventDetail>>;

    /// sd38-3〜8・12〜17: 指定期間に重なる削除済み以外の全イベント(学内・学外・オンライン)を通報件数つきで取得する。
    async fn list_admin_calendar_events(
        &self,
        range_start: DateTime<Utc>,
        range_end: DateTime<Utc>,
        now: DateTime<Utc>,
    ) -> DomainResult<Vec<AdminEventCalendarItem>>;

    // --- カレンダー(sd11) ---
    /// sd11-6〜8: 閲覧者が参加しているイベントID一覧(`participation_status = 1` かつ未削除)を取得する。
    async fn list_participating_event_ids(&self, user_id: UserId) -> DomainResult<Vec<i64>>;

    /// sd11-9〜11: 指定イベントID一覧のうち、期間内・公開範囲内・未削除で、中止は開催日(JST)当日までのイベントを取得する。
    async fn list_calendar_visible_by_ids_in_period(
        &self,
        event_ids: &[i64],
        viewer_id: UserId,
        period: CalendarPeriod,
        now: DateTime<Utc>,
    ) -> DomainResult<Vec<CalendarEventItem>>;

    /// sd11-15〜17・27〜29: 期間内・公開範囲内・未削除で、中止は開催日(JST)当日までの全イベントを取得する。
    async fn list_calendar_visible_in_period(
        &self,
        viewer_id: UserId,
        period: CalendarPeriod,
        now: DateTime<Utc>,
    ) -> DomainResult<Vec<CalendarEventItem>>;

    // --- 検索(sd15) ---
    /// product-specs/検索.md: 参加・主催する今後のイベント(中止・削除・範囲外を除く)を取得する。
    async fn list_upcoming_user_events(
        &self,
        viewer: &PostViewer,
        now: DateTime<Utc>,
    ) -> DomainResult<Vec<NextScheduleCandidate>>;

    /// sd15: 閲覧者の公開範囲内かつ削除済み・退会済み主催者を除くイベントをキーワードで検索する。
    async fn search_visible_events(
        &self,
        viewer: &PostViewer,
        keyword: &str,
        limit: i64,
        offset: i64,
    ) -> DomainResult<Vec<SearchEventItem>>;

    /// sd15-30: 検索に一致した施設の当日(JST)の開催予定イベント件数を数える(公開範囲内・中止/削除除く)。
    async fn count_today_visible_events_by_facility(
        &self,
        viewer: &PostViewer,
        facility_ids: &[FacilityId],
        day_start_utc: DateTime<Utc>,
        day_end_utc: DateTime<Utc>,
    ) -> DomainResult<HashMap<FacilityId, i64>>;
}

/// 相手別通知設定DM・通知DM のイベント関連通知(sd07・sd08・sd09・sd40・sd42)。
#[async_trait]
pub trait EventNotificationRepo: Send + Sync {
    /// sd09-39〜41: 自分の通知ベルをオンにしていて、かつ公開範囲内にいる利用中ユーザーID 一覧を取得する。
    async fn list_bell_subscribers_in_scope(
        &self,
        organizer_id: UserId,
        visibility: EventVisibility,
        target_department_ids: &[DepartmentId],
    ) -> DomainResult<Vec<UserId>>;

    /// 通知設定(全体オン・種別オフなし)と利用中状態を満たす宛先だけにイベント通知を INSERT する(種別 1〜8)。
    async fn notify_users_if_enabled(
        &self,
        recipient_ids: &[UserId],
        actor_user_id: Option<UserId>,
        event_id: EventId,
        kind: i32,
        detail: &str,
        created_at: DateTime<Utc>,
    ) -> DomainResult<u64>;

    /// 常にオンの通知(種別 10〜12)を利用中・未削除の宛先に INSERT する(product-specs/通知.md)。
    async fn notify_users_always(
        &self,
        recipient_ids: &[UserId],
        actor_user_id: Option<UserId>,
        event_id: EventId,
        kind: i32,
        detail: &str,
        created_at: DateTime<Utc>,
    ) -> DomainResult<u64>;

    /// sd42-9〜11: 通知設定がオンで、かつ当該イベントの前日のお知らせ(種別 8)をまだ送っていない宛先だけに INSERT する。
    /// イベント行のロック下で冪等に挿入する(ADR-0081)。
    async fn notify_day_before_if_unsent(
        &self,
        recipient_ids: &[UserId],
        event_id: EventId,
        detail: &str,
        created_at: DateTime<Utc>,
    ) -> DomainResult<u64>;
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn 公開範囲の判定は主催者と教職員と対象学科を正しく許す() {
        let dept_a = DepartmentId(1);
        let dept_b = DepartmentId(2);
        let student_a = EventViewer {
            user_id: UserId(10),
            user_type: UserType::Student,
            department_id: Some(dept_a),
            display_name: "学生A".into(),
        };
        let student_b = EventViewer {
            user_id: UserId(11),
            user_type: UserType::Student,
            department_id: Some(dept_b),
            display_name: "学生B".into(),
        };
        let staff = EventViewer {
            user_id: UserId(20),
            user_type: UserType::Staff,
            department_id: None,
            display_name: "教職員".into(),
        };

        assert!(student_b.can_view(UserId(10), EventVisibility::WholeCampus, &[]));
        assert!(student_a.can_view(UserId(99), EventVisibility::SelectedDepartments, &[dept_a]));
        assert!(!student_b.can_view(UserId(99), EventVisibility::SelectedDepartments, &[dept_a]));
        assert!(staff.can_view(UserId(99), EventVisibility::SelectedDepartments, &[dept_a]));
        // 主催者本人は対象学科に入っていなくても閲覧可
        assert!(student_b.can_view(UserId(11), EventVisibility::SelectedDepartments, &[dept_a]));
    }

    #[test]
    fn イベントの日時と場所と定員と公開範囲のバリデーションが仕様どおり動く() {
        let start = Utc.with_ymd_and_hms(2026, 12, 20, 8, 0, 0).single().expect("valid");
        let end = Utc.with_ymd_and_hms(2026, 12, 20, 10, 0, 0).single().expect("valid");
        let doors_ok = Utc.with_ymd_and_hms(2026, 12, 20, 7, 30, 0).single().expect("valid");
        let deadline_ok = Utc.with_ymd_and_hms(2026, 12, 19, 14, 59, 0).single().expect("valid");

        assert!(validate_event_times(start, end, Some(doors_ok), Some(deadline_ok)).is_ok());
        assert!(validate_event_times(start, start, None, None).is_err());
        assert!(validate_event_times(end, start, None, None).is_err());
        assert!(validate_event_times(start, end, Some(start), None).is_err());
        assert!(validate_event_times(start, end, None, Some(start)).is_err());

        // 開催形式と場所
        assert_eq!(
            validate_event_venue(EventVenueType::OnCampus, Some(FacilityId(5)), None)
                .expect("on campus"),
            (Some(FacilityId(5)), None)
        );
        assert!(validate_event_venue(EventVenueType::OnCampus, None, None).is_err());
        assert!(
            validate_event_venue(EventVenueType::OnCampus, Some(FacilityId(5)), Some("駅前"))
                .is_err()
        );
        assert_eq!(
            validate_event_venue(EventVenueType::Online, None, Some("  https://meet.example  "))
                .expect("online"),
            (None, Some("https://meet.example".into()))
        );
        assert!(
            validate_event_venue(EventVenueType::OffCampus, Some(FacilityId(5)), Some("駅前"))
                .is_err()
        );
        assert!(validate_event_venue(EventVenueType::OffCampus, None, Some("   ")).is_err());
        assert!(
            validate_event_venue(EventVenueType::Online, None, Some(&"a".repeat(501))).is_err()
        );

        // 定員
        assert_eq!(validate_event_capacity(false, None).expect("no cap"), None);
        assert!(validate_event_capacity(false, Some(10)).is_err());
        assert_eq!(validate_event_capacity(true, Some(1)).expect("cap 1"), Some(1));
        assert!(validate_event_capacity(true, None).is_err());
        assert!(validate_event_capacity(true, Some(0)).is_err());

        // 公開範囲
        assert!(
            validate_event_visibility(EventVisibility::WholeCampus, &[DepartmentId(1)]).is_err()
        );
        assert!(validate_event_visibility(EventVisibility::SelectedDepartments, &[]).is_err());
        assert_eq!(
            validate_event_visibility(
                EventVisibility::SelectedDepartments,
                &[DepartmentId(2), DepartmentId(2), DepartmentId(1)]
            )
            .expect("dedup"),
            vec![DepartmentId(2), DepartmentId(1)]
        );

        // 主催者表示名の補完
        assert_eq!(
            validate_organizer_display_name(None, "山田 太郎").expect("fallback"),
            "山田 太郎"
        );
        assert_eq!(
            validate_organizer_display_name(Some("  学生会  "), "山田 太郎").expect("custom"),
            "学生会"
        );
    }

    #[test]
    fn 申込締切と翌日jst日付の判定が正しく動く() {
        let start = Utc.with_ymd_and_hms(2026, 12, 20, 8, 0, 0).single().expect("valid");
        let deadline = Utc.with_ymd_and_hms(2026, 12, 19, 14, 0, 0).single().expect("valid");
        let before = Utc.with_ymd_and_hms(2026, 12, 19, 13, 59, 59).single().expect("valid");

        assert!(!is_entry_closed(start, Some(deadline), before));
        assert!(is_entry_closed(start, Some(deadline), deadline));
        assert!(!is_entry_closed(start, None, deadline));
        assert!(is_entry_closed(start, None, start));

        // 2026-12-17T16:00:00Z は JST では 2026-12-18 01:00 なので翌日は 2026-12-19
        let utc_late = Utc.with_ymd_and_hms(2026, 12, 17, 16, 0, 0).single().expect("valid");
        assert_eq!(jst_tomorrow_date_string(utc_late), "2026-12-19");
    }
}
