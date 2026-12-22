//! イベント機能のユースケース(sd07 一覧・sd08 詳細/参加/お知らせ/質問/中止・sd09 投稿/編集・sd40 削除・sd42 前日のお知らせ)。
//! domain の trait だけに依存し、SQL や HTTP の詳細は持たない(ARCHITECTURE.md §2)。
use std::sync::Arc;

use chrono::{DateTime, Utc};

use crate::domain::admin_operation_log::{AdminOperation, AdminOperationLogRepo};
use crate::domain::auto_login_token::{Principal, TokenGenerator};
use crate::domain::clock::Clock;
use crate::domain::department::{DepartmentId, DepartmentRepo};
use crate::domain::error::{DomainError, DomainResult};
use crate::domain::event::{
    CreateEventData, DayBeforeRemindersOutcome, DeleteEventOutcome, DeleteEventQuestionOutcome,
    EventAnnouncementItem, EventCancelParticipationOutcome, EventCountOutcome, EventDetail,
    EventFilter, EventId, EventJoinOutcome, EventLikeToggleOutcome, EventListItem,
    EventListOutcome, EventNotificationRepo, EventParticipationStatus, EventQuestionId,
    EventQuestionItem, EventQuestionReplyItem, EventRepo, EventShareToggleOutcome, EventSort,
    EventStatus, EventVenueType, EventVisibility, NOTIFICATION_KIND_EVENT_CANCELED,
    NOTIFICATION_KIND_EVENT_CHAT, NOTIFICATION_KIND_EVENT_DELETED_BY_ADMIN,
    NOTIFICATION_KIND_EVENT_LIKE, NOTIFICATION_KIND_EVENT_PARTICIPATION,
    NOTIFICATION_KIND_EVENT_SCHEDULE_OR_VENUE_CHANGED, NOTIFICATION_KIND_EVENT_SHARE,
    NOTIFICATION_KIND_NEW_EVENT, StoredEventListItem, UpdateEventData, is_entry_closed,
    jst_tomorrow_date_string, normalize_event_list_limit_offset, remaining_capacity,
    validate_announcement_body, validate_cancel_reason, validate_event_capacity,
    validate_event_description, validate_event_times, validate_event_title, validate_event_venue,
    validate_event_visibility, validate_organizer_display_name, validate_question_body,
};
use crate::domain::facility::{FacilityId, FacilityRepo};
use crate::domain::media::{
    IssuedUploadUrl, MediaKind, MediaStorage, UploadFileSpec, is_event_cover_storage_path,
    validate_event_cover_path, validate_stored_object, validate_upload_request,
};
use crate::domain::user::UserId;
use crate::domain::user_operation_log::{UserOperation, UserOperationLogRepo};

/// sd07・08・09・40・42 の依存(entry で組み立て、`AppState` から `FromRef` で渡す: ADR-0085)。
#[derive(Clone)]
pub struct EventsDeps {
    pub events: Arc<dyn EventRepo>,
    pub facilities: Arc<dyn FacilityRepo>,
    pub departments: Arc<dyn DepartmentRepo>,
    pub notifications: Arc<dyn EventNotificationRepo>,
    pub media_storage: Arc<dyn MediaStorage>,
    pub token_generator: Arc<dyn TokenGenerator>,
    pub user_operation_logs: Arc<dyn UserOperationLogRepo>,
    pub admin_operation_logs: Arc<dyn AdminOperationLogRepo>,
    pub clock: Arc<dyn Clock>,
    /// sd42 定期実行エンドポイントの共有シークレット(ADR-0081)。未設定時は全拒否(fail-closed)。
    pub scheduler_secret: Option<String>,
}

/// sd09-33: イベント新規投稿コマンド。
#[derive(Debug, Clone)]
pub struct CreateEventCommand {
    pub title: String,
    pub organizer_display_name: Option<String>,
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

/// sd09-33: イベント編集コマンド(`has_capacity` は既存のまま変更不可)。
#[derive(Debug, Clone)]
pub struct UpdateEventCommand {
    pub title: String,
    pub organizer_display_name: Option<String>,
    /// 新しくアップロードしたカバー画像の保存先。`None` なら既存維持(`clear_cover_image = true` で解除)。
    pub cover_image_path: Option<String>,
    pub clear_cover_image: bool,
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

/// sd07-2〜39: 公開範囲内のイベント一覧を取得する(並び順・参加中・絞り込み条件対応)。
#[allow(clippy::too_many_arguments)]
pub async fn list_events(
    deps: &EventsDeps,
    viewer_id: UserId,
    filter: EventFilter,
    sort: EventSort,
    participating_only: bool,
    limit: Option<i64>,
    offset: Option<i64>,
) -> DomainResult<EventListOutcome> {
    let (limit, offset) = normalize_event_list_limit_offset(limit, offset)?;
    let viewer = deps.events.find_viewer(viewer_id).await?.ok_or(DomainError::Unauthorized)?;
    let now = deps.clock.now();
    // sd07-3〜8・12〜17・21〜26・33〜38
    let stored = deps
        .events
        .list_events(&viewer, &filter, sort, participating_only, now, limit, offset)
        .await?;
    let events = sign_event_list(deps, viewer_id, stored, now).await;
    Ok(EventListOutcome { events })
}

/// sd10-8・12〜14: イベント一覧からの絞り込み条件に該当する公開範囲内のイベント件数を数える。
pub async fn count_events(
    deps: &EventsDeps,
    viewer_id: UserId,
    filter: EventFilter,
    participating_only: bool,
) -> DomainResult<EventCountOutcome> {
    let viewer = deps.events.find_viewer(viewer_id).await?.ok_or(DomainError::Unauthorized)?;
    let now = deps.clock.now();
    // sd10-12〜14: 公開範囲内で中止は開催日当日までのイベント件数を取得する
    let count = deps.events.count_events(&viewer, &filter, participating_only, now).await?;
    Ok(EventCountOutcome { count })
}

/// sd19-10〜18: 自分のプロフィールのイベントタブ(主催・参加中イベントを開催中・未来昇順、過去降順で取得する)。
pub async fn list_own_events(
    deps: &EventsDeps,
    user_id: UserId,
    limit: Option<i64>,
    offset: Option<i64>,
) -> DomainResult<EventListOutcome> {
    let (limit, offset) = normalize_event_list_limit_offset(limit, offset)?;
    let viewer = deps.events.find_viewer(user_id).await?.ok_or(DomainError::Unauthorized)?;
    let now = deps.clock.now();
    // sd19-12〜17: 参加するイベントと自分が投稿したイベントを取得する
    let stored = deps.events.list_user_events(user_id, &viewer, now, limit, offset).await?;
    let events = sign_event_list(deps, user_id, stored, now).await;
    Ok(EventListOutcome { events })
}

/// sd22-20〜25: 指定ユーザーのイベントタブ(公開範囲内の主催・参加中イベントを開催中・未来昇順、過去降順で取得する)。
/// 対象ユーザーが存在しない・削除済み・利用停止中なら 404。
pub async fn list_user_events(
    deps: &EventsDeps,
    viewer_id: UserId,
    target_user_id: UserId,
    limit: Option<i64>,
    offset: Option<i64>,
) -> DomainResult<EventListOutcome> {
    let (limit, offset) = normalize_event_list_limit_offset(limit, offset)?;
    let viewer = deps.events.find_viewer(viewer_id).await?.ok_or(DomainError::Unauthorized)?;
    if !deps.events.is_active_user(target_user_id).await? {
        return Err(DomainError::NotFound);
    }
    let now = deps.clock.now();
    // sd22-22〜24: 公開範囲内のイベントだけを取得する
    let stored = deps.events.list_user_events(target_user_id, &viewer, now, limit, offset).await?;
    let events = sign_event_list(deps, viewer_id, stored, now).await;
    Ok(EventListOutcome { events })
}

/// sd08-2〜25: イベント詳細(参加状況・お知らせ・質問/回答)を取得する。範囲外・削除済みは 404。
pub async fn get_event_detail(
    deps: &EventsDeps,
    viewer_id: UserId,
    event_id: EventId,
) -> DomainResult<EventDetail> {
    let viewer = deps.events.find_viewer(viewer_id).await?.ok_or(DomainError::Unauthorized)?;
    let now = deps.clock.now();
    let stored = deps
        .events
        .find_visible_event_detail(event_id, &viewer)
        .await?
        .ok_or(DomainError::NotFound)?;
    let cover_url = sign_single_cover(deps, stored.event.cover_image_path.as_deref()).await;
    Ok(stored.into_detail(viewer_id, cover_url, now))
}

/// sd09-29〜31: カバー画像の一時アップロード URL を発行する(写真 1 枚・写真と同じ容量の上限: product-specs/投稿とDM.md)。
pub async fn issue_cover_upload_url(
    deps: &EventsDeps,
    user_id: UserId,
    file: &UploadFileSpec,
) -> DomainResult<IssuedUploadUrl> {
    // sd09-30: 種類・容量を確認する
    let extensions = validate_upload_request(MediaKind::Photo, std::slice::from_ref(file))?;
    let ext = extensions[0];
    let rand = deps.token_generator.generate()?;
    let key_token: String = rand.as_str().chars().take(32).collect();
    let storage_path = format!("events/{}/{}.{}", user_id.0, key_token, ext);
    // sd09-31: 一時アップロード URL を発行する
    deps.media_storage
        .issue_upload_url(&storage_path, file.content_type.trim(), MediaKind::Photo.max_bytes())
        .await
}

/// sd09-33〜47: イベントを新規投稿し、ベル通知登録者(公開範囲内)に通知して操作ログを記録する。
pub async fn create_event(
    deps: &EventsDeps,
    user_id: UserId,
    cmd: CreateEventCommand,
) -> DomainResult<EventDetail> {
    let viewer = deps.events.find_viewer(user_id).await?.ok_or(DomainError::Unauthorized)?;
    // sd09-34〜35: 必須項目・主催者表示名補完・日時・場所・公開範囲・定員・説明を検証する
    let title = validate_event_title(&cmd.title)?;
    let organizer_display_name = validate_organizer_display_name(
        cmd.organizer_display_name.as_deref(),
        &viewer.display_name,
    )?;
    validate_event_times(cmd.starts_at, cmd.ends_at, cmd.doors_open_at, cmd.entry_deadline)?;
    let (facility_id, place) =
        validate_event_venue(cmd.venue_type, cmd.facility_id, cmd.place.as_deref())?;
    let department_ids = validate_event_visibility(cmd.visibility, &cmd.department_ids)?;
    let capacity = validate_event_capacity(cmd.has_capacity, cmd.capacity)?;
    let description = validate_event_description(cmd.description.as_deref())?;

    ensure_departments_exist(deps, &department_ids).await?;
    if let Some(fid) = facility_id {
        ensure_facility_exists(deps, fid).await?;
    }
    let cover_image_path = match cmd.cover_image_path.as_deref() {
        Some(raw) => Some(validate_and_stat_cover(deps, user_id, raw).await?),
        None => None,
    };

    let data = CreateEventData {
        title: title.clone(),
        organizer_display_name,
        cover_image_path,
        starts_at: cmd.starts_at,
        ends_at: cmd.ends_at,
        doors_open_at: cmd.doors_open_at,
        venue_type: cmd.venue_type,
        facility_id,
        place,
        visibility: cmd.visibility,
        department_ids: department_ids.clone(),
        has_capacity: cmd.has_capacity,
        capacity,
        entry_deadline: cmd.entry_deadline,
        description,
    };
    let now = deps.clock.now();

    // sd09-36〜38: イベントと公開先学科を 1 Tx で登録する
    let event_id = deps.events.create_event(user_id, &data, now).await?;

    // sd09-39〜44: ベルをオンにしている公開範囲内のユーザーに新しいイベントを通知する(種別 5)
    let recipients = deps
        .notifications
        .list_bell_subscribers_in_scope(user_id, cmd.visibility, &department_ids)
        .await?;
    if !recipients.is_empty() {
        let detail = notification_preview("新しいイベント: ", &title);
        deps.notifications
            .notify_users_if_enabled(
                &recipients,
                Some(user_id),
                event_id,
                NOTIFICATION_KIND_NEW_EVENT,
                &detail,
                now,
            )
            .await?;
    }

    // sd09-45〜47: イベントの投稿を記録する
    let log_detail = format!("event_id={}", event_id.0);
    deps.user_operation_logs
        .record(user_id, UserOperation::CreateEvent, Some(&log_detail), now)
        .await?;

    get_event_detail(deps, user_id, event_id).await
}

/// sd09-33〜35・48〜64: イベントを排他ロック付きで編集し、日時・場所が変われば参加者へ通知する。
pub async fn update_event(
    deps: &EventsDeps,
    user_id: UserId,
    event_id: EventId,
    cmd: UpdateEventCommand,
) -> DomainResult<EventDetail> {
    let viewer = deps.events.find_viewer(user_id).await?.ok_or(DomainError::Unauthorized)?;
    // sd09-34〜35: 入力を検証する
    let title = validate_event_title(&cmd.title)?;
    let organizer_display_name = validate_organizer_display_name(
        cmd.organizer_display_name.as_deref(),
        &viewer.display_name,
    )?;
    validate_event_times(cmd.starts_at, cmd.ends_at, cmd.doors_open_at, cmd.entry_deadline)?;
    let (facility_id, place) =
        validate_event_venue(cmd.venue_type, cmd.facility_id, cmd.place.as_deref())?;
    let department_ids = validate_event_visibility(cmd.visibility, &cmd.department_ids)?;
    let description = validate_event_description(cmd.description.as_deref())?;

    ensure_departments_exist(deps, &department_ids).await?;
    if let Some(fid) = facility_id {
        ensure_facility_exists(deps, fid).await?;
    }
    let uploaded_cover = if cmd.clear_cover_image {
        None
    } else {
        match cmd.cover_image_path.as_deref() {
            Some(raw) => Some(validate_and_stat_cover(deps, user_id, raw).await?),
            None => None,
        }
    };

    // sd09-48〜55: 行ロック付きトランザクションで参加人数下限を確認して更新する(ADR-0086 の形 2)
    let mut tx = deps.events.begin_edit().await?;
    let locked = tx.lock_event_for_edit(event_id).await?.ok_or(DomainError::NotFound)?;

    if locked.organizer_id != user_id {
        // 公開範囲外なら存在を漏らさず 404(product-specs/イベント.md)
        if !viewer.can_view(
            locked.organizer_id,
            locked.visibility,
            &locked.visibility_department_ids,
        ) {
            return Err(DomainError::NotFound);
        }
        return Err(DomainError::Forbidden);
    }
    if locked.event_status == EventStatus::Canceled {
        return Err(DomainError::Conflict("中止したイベントは編集できません".into()));
    }

    // 人数制限のあり・なしは変更不可。ありなら現在の参加人数以上が必須(product-specs/イベント.md)
    let capacity = validate_event_capacity(locked.has_capacity, cmd.capacity)?;
    if let Some(new_cap) = capacity {
        // sd09-50〜52: 現在の参加人数を取得する
        let current_count = tx.count_participants(event_id).await?;
        if i64::from(new_cap) < current_count {
            return Err(DomainError::Conflict(format!(
                "定員は現在の参加人数({current_count}人)より少なくできません"
            )));
        }
    }

    let next_cover = if cmd.clear_cover_image {
        None
    } else if uploaded_cover.is_some() {
        uploaded_cover
    } else {
        locked.cover_image_path.clone()
    };

    let schedule_or_venue_changed = cmd.starts_at != locked.starts_at
        || cmd.ends_at != locked.ends_at
        || cmd.doors_open_at != locked.doors_open_at
        || cmd.venue_type != locked.venue_type
        || facility_id != locked.facility_id
        || place != locked.place;

    let update_data = UpdateEventData {
        title: title.clone(),
        organizer_display_name,
        cover_image_path: next_cover,
        starts_at: cmd.starts_at,
        ends_at: cmd.ends_at,
        doors_open_at: cmd.doors_open_at,
        venue_type: cmd.venue_type,
        facility_id,
        place,
        visibility: cmd.visibility,
        department_ids,
        capacity,
        entry_deadline: cmd.entry_deadline,
        description,
    };

    // sd09-53〜55: イベント本体と公開先学科を更新する
    let updated = tx.update_event(event_id, user_id, &update_data).await?;
    if !updated {
        return Err(DomainError::Conflict("イベントを更新できませんでした".into()));
    }
    tx.commit().await?;

    let now = deps.clock.now();
    // sd09-56〜61: 日時・場所が変わった場合は参加者全員へ常に通知する(種別 11)
    if schedule_or_venue_changed {
        let participants = deps.events.list_active_participant_ids(event_id).await?;
        if !participants.is_empty() {
            let detail = notification_preview("イベントの日時・場所が変更されました: ", &title);
            deps.notifications
                .notify_users_always(
                    &participants,
                    Some(user_id),
                    event_id,
                    NOTIFICATION_KIND_EVENT_SCHEDULE_OR_VENUE_CHANGED,
                    &detail,
                    now,
                )
                .await?;
        }
    }

    // sd09-62〜64: イベントの編集を記録する
    let log_detail = format!("event_id={}", event_id.0);
    deps.user_operation_logs
        .record(user_id, UserOperation::UpdateEvent, Some(&log_detail), now)
        .await?;

    get_event_detail(deps, user_id, event_id).await
}

/// sd08-27〜51: イベントに参加登録する(排他ロック・締切・定員・再参加上書き・通知・操作ログ)。
pub async fn join_event(
    deps: &EventsDeps,
    user_id: UserId,
    event_id: EventId,
) -> DomainResult<EventJoinOutcome> {
    let viewer = deps.events.find_viewer(user_id).await?.ok_or(DomainError::Unauthorized)?;
    let now = deps.clock.now();

    // sd08-28〜47: 排他ロック付きトランザクション(ADR-0086 の形 2)
    let mut tx = deps.events.begin_join().await?;
    let locked = tx.lock_visible_event(event_id, &viewer).await?.ok_or(DomainError::NotFound)?;

    if locked.event_status == EventStatus::Canceled {
        return Err(DomainError::Conflict("中止したイベントには参加できません".into()));
    }
    if is_entry_closed(locked.starts_at, locked.entry_deadline, now) {
        return Err(DomainError::Conflict("申込締切を過ぎているため参加できません".into()));
    }

    // product-specs/イベント.md: すでに参加なら書き込みも通知もせず参加済みを返す
    if tx.find_my_participation(event_id, user_id).await?
        == Some(EventParticipationStatus::Participating)
    {
        let count = tx.count_participants(event_id).await?;
        tx.commit().await?;
        return Ok(EventJoinOutcome {
            event_id,
            joined: true,
            already_joined: true,
            participant_count: count,
            remaining_capacity: remaining_capacity(locked.has_capacity, locked.capacity, count),
        });
    }

    // sd08-31〜33: 人数制限ありなら参加人数を確認する
    let current_count = tx.count_participants(event_id).await?;
    if locked.has_capacity
        && let Some(cap) = locked.capacity
        && current_count >= i64::from(cap)
    {
        return Err(DomainError::Conflict("定員に達しています".into()));
    }

    // sd08-34〜36: なければ INSERT、取消行なら参加に戻す UPDATE(ON CONFLICT DO UPDATE)
    let changed = tx.upsert_participation(event_id, user_id, now).await?;
    let new_count = if changed { current_count + 1 } else { current_count };
    // sd08-46〜47: 確定してロックを解除する
    tx.commit().await?;

    if changed {
        // sd08-37〜39: 主催者に参加を通知する(種別 6)
        if locked.organizer_id != user_id {
            let detail = notification_preview("イベントに参加希望がありました: ", &locked.title);
            deps.notifications
                .notify_users_if_enabled(
                    &[locked.organizer_id],
                    Some(user_id),
                    event_id,
                    NOTIFICATION_KIND_EVENT_PARTICIPATION,
                    &detail,
                    now,
                )
                .await?;
            // sd08-40〜42: 人数制限ありで、この参加で定員に達した場合は主催者へ追加通知
            if locked.has_capacity && locked.capacity.is_some_and(|c| new_count >= i64::from(c)) {
                let full_detail =
                    notification_preview("イベントが定員に達しました: ", &locked.title);
                deps.notifications
                    .notify_users_if_enabled(
                        &[locked.organizer_id],
                        Some(user_id),
                        event_id,
                        NOTIFICATION_KIND_EVENT_PARTICIPATION,
                        &full_detail,
                        now,
                    )
                    .await?;
            }
        }
        // sd08-43〜45: 参加を記録する
        let detail = format!("join:event_id={}", event_id.0);
        deps.user_operation_logs
            .record(user_id, UserOperation::ToggleEventParticipation, Some(&detail), now)
            .await?;
    }

    Ok(EventJoinOutcome {
        event_id,
        joined: true,
        already_joined: !changed,
        participant_count: new_count,
        remaining_capacity: remaining_capacity(locked.has_capacity, locked.capacity, new_count),
    })
}

/// sd08-55〜65: イベント参加を取り消す(申込締切の後でも取り消せる。中止済みは不可)。
pub async fn cancel_participation(
    deps: &EventsDeps,
    user_id: UserId,
    event_id: EventId,
) -> DomainResult<EventCancelParticipationOutcome> {
    let viewer = deps.events.find_viewer(user_id).await?.ok_or(DomainError::Unauthorized)?;
    let meta = deps
        .events
        .find_visible_event_meta(event_id, &viewer)
        .await?
        .ok_or(DomainError::NotFound)?;
    if meta.event_status == EventStatus::Canceled {
        return Err(DomainError::Conflict("中止したイベントの参加は取り消せません".into()));
    }

    let now = deps.clock.now();
    // sd08-56〜58: 状態が参加の自分の行だけを取消に更新する
    let (updated, participant_count) = deps.events.cancel_participation(event_id, user_id).await?;
    if updated {
        // sd08-59〜61: 主催者に参加の取り消しを通知する(種別 6)
        if meta.organizer_id != user_id {
            let detail = notification_preview("イベントの参加が取り消されました: ", &meta.title);
            deps.notifications
                .notify_users_if_enabled(
                    &[meta.organizer_id],
                    Some(user_id),
                    event_id,
                    NOTIFICATION_KIND_EVENT_PARTICIPATION,
                    &detail,
                    now,
                )
                .await?;
        }
        // sd08-62〜64: 参加の取り消しを記録する
        let detail = format!("cancel:event_id={}", event_id.0);
        deps.user_operation_logs
            .record(user_id, UserOperation::ToggleEventParticipation, Some(&detail), now)
            .await?;
    }

    Ok(EventCancelParticipationOutcome {
        event_id,
        canceled: updated,
        participant_count,
        remaining_capacity: remaining_capacity(meta.has_capacity, meta.capacity, participant_count),
    })
}

/// sd07-41〜56: イベントへのいいねを切り替える(範囲外は 404)。
pub async fn toggle_like(
    deps: &EventsDeps,
    user_id: UserId,
    event_id: EventId,
) -> DomainResult<EventLikeToggleOutcome> {
    let viewer = deps.events.find_viewer(user_id).await?.ok_or(DomainError::Unauthorized)?;
    let meta = deps
        .events
        .find_visible_event_meta(event_id, &viewer)
        .await?
        .ok_or(DomainError::NotFound)?;
    let now = deps.clock.now();

    // sd07-42〜52: いいね登録/物理削除 + いいね数 ± 1(1 Tx)
    let outcome = deps.events.toggle_like(user_id, event_id, now).await?;

    // sd07-45〜47: いいね登録時のみ主催者に通知する(種別 1)
    if outcome.liked && meta.organizer_id != user_id {
        let detail = notification_preview("イベントにいいねしました: ", &meta.title);
        deps.notifications
            .notify_users_if_enabled(
                &[meta.organizer_id],
                Some(user_id),
                event_id,
                NOTIFICATION_KIND_EVENT_LIKE,
                &detail,
                now,
            )
            .await?;
    }

    // sd07-53〜55: いいね・取り消しを記録する
    let log_detail =
        format!("{}:event_id={}", if outcome.liked { "like" } else { "unlike" }, event_id.0);
    deps.user_operation_logs
        .record(user_id, UserOperation::ToggleEventLike, Some(&log_detail), now)
        .await?;
    Ok(outcome)
}

/// sd07-58〜73: イベントの共有を切り替える(範囲外は 404)。
pub async fn toggle_share(
    deps: &EventsDeps,
    user_id: UserId,
    event_id: EventId,
) -> DomainResult<EventShareToggleOutcome> {
    let viewer = deps.events.find_viewer(user_id).await?.ok_or(DomainError::Unauthorized)?;
    let meta = deps
        .events
        .find_visible_event_meta(event_id, &viewer)
        .await?
        .ok_or(DomainError::NotFound)?;
    let now = deps.clock.now();

    // sd07-59〜69: 共有登録/物理削除 + 共有数 ± 1(1 Tx)
    let outcome = deps.events.toggle_share(user_id, event_id, now).await?;

    // sd07-62〜64: 共有登録時のみ主催者に通知する(種別 2)
    if outcome.shared && meta.organizer_id != user_id {
        let detail = notification_preview("イベントを共有しました: ", &meta.title);
        deps.notifications
            .notify_users_if_enabled(
                &[meta.organizer_id],
                Some(user_id),
                event_id,
                NOTIFICATION_KIND_EVENT_SHARE,
                &detail,
                now,
            )
            .await?;
    }

    // sd07-70〜72: 共有・取り消しを記録する
    let log_detail =
        format!("{}:event_id={}", if outcome.shared { "share" } else { "unshare" }, event_id.0);
    deps.user_operation_logs
        .record(user_id, UserOperation::ToggleEventShare, Some(&log_detail), now)
        .await?;
    Ok(outcome)
}

/// sd08-67〜85: 主催者がお知らせを投稿し、参加者全員へ通知する(種別 7)。
pub async fn create_announcement(
    deps: &EventsDeps,
    user_id: UserId,
    event_id: EventId,
    raw_body: &str,
) -> DomainResult<EventAnnouncementItem> {
    let body = validate_announcement_body(raw_body)?;
    let viewer = deps.events.find_viewer(user_id).await?.ok_or(DomainError::Unauthorized)?;
    let meta = deps
        .events
        .find_visible_event_meta(event_id, &viewer)
        .await?
        .ok_or(DomainError::NotFound)?;
    if meta.organizer_id != user_id {
        return Err(DomainError::Forbidden);
    }
    if meta.event_status == EventStatus::Canceled {
        return Err(DomainError::Conflict("中止したイベントにはお知らせを投稿できません".into()));
    }

    let now = deps.clock.now();
    // sd08-71〜73: お知らせを登録する
    let created = deps.events.create_announcement(event_id, user_id, &body, now).await?;

    // sd08-74〜79: 参加者全員にお知らせを通知する(種別 7)
    let participants = deps.events.list_active_participant_ids(event_id).await?;
    if !participants.is_empty() {
        let detail = notification_preview("イベントのお知らせ: ", &body);
        deps.notifications
            .notify_users_if_enabled(
                &participants,
                Some(user_id),
                event_id,
                NOTIFICATION_KIND_EVENT_CHAT,
                &detail,
                now,
            )
            .await?;
    }

    // sd08-80〜82: お知らせの投稿を記録する
    let log_detail =
        format!("announcement_id={},event_id={}", created.announcement_id.0, event_id.0);
    deps.user_operation_logs
        .record(user_id, UserOperation::CreateEventAnnouncement, Some(&log_detail), now)
        .await?;
    Ok(created)
}

/// sd08-89〜105: 主催者以外が質問を投稿し、主催者へ通知する(種別 7)。
pub async fn create_question(
    deps: &EventsDeps,
    user_id: UserId,
    event_id: EventId,
    raw_body: &str,
) -> DomainResult<EventQuestionItem> {
    let body = validate_question_body(raw_body)?;
    let viewer = deps.events.find_viewer(user_id).await?.ok_or(DomainError::Unauthorized)?;
    let meta = deps
        .events
        .find_visible_event_meta(event_id, &viewer)
        .await?
        .ok_or(DomainError::NotFound)?;
    if meta.organizer_id == user_id {
        return Err(DomainError::Forbidden);
    }
    if meta.event_status == EventStatus::Canceled {
        return Err(DomainError::Conflict("中止したイベントには質問できません".into()));
    }

    let now = deps.clock.now();
    // sd08-93〜95: 質問を登録する(返信先なし)
    let created = deps.events.create_question(event_id, user_id, None, &body, now).await?;

    // sd08-96〜98: 主催者に質問を通知する(種別 7)
    let detail = notification_preview("イベントへの質問: ", &body);
    deps.notifications
        .notify_users_if_enabled(
            &[meta.organizer_id],
            Some(user_id),
            event_id,
            NOTIFICATION_KIND_EVENT_CHAT,
            &detail,
            now,
        )
        .await?;

    // sd08-99〜101: 質問の投稿を記録する
    let log_detail = format!("question_id={},event_id={}", created.question_id.0, event_id.0);
    deps.user_operation_logs
        .record(user_id, UserOperation::CreateEventQuestion, Some(&log_detail), now)
        .await?;

    Ok(EventQuestionItem {
        question_id: created.question_id,
        event_id: created.event_id,
        author_id: created.author_id,
        author_display_name: created.author_display_name,
        is_mine: true,
        body: created.body,
        posted_at: created.posted_at,
        can_delete: true,
        can_reply: true,
        replies: Vec::new(),
    })
}

/// sd08-107〜125: 主催者または質問者が質問に返信し、相手へ通知する(種別 7)。
pub async fn create_question_reply(
    deps: &EventsDeps,
    user_id: UserId,
    event_id: EventId,
    question_id: EventQuestionId,
    raw_body: &str,
) -> DomainResult<EventQuestionReplyItem> {
    let body = validate_question_body(raw_body)?;
    let viewer = deps.events.find_viewer(user_id).await?.ok_or(DomainError::Unauthorized)?;
    let meta = deps
        .events
        .find_visible_event_meta(event_id, &viewer)
        .await?
        .ok_or(DomainError::NotFound)?;
    if meta.event_status == EventStatus::Canceled {
        return Err(DomainError::Conflict("中止したイベントには返信できません".into()));
    }

    // sd08-108〜110: 質問の投稿者を取得する
    let parent =
        deps.events.find_question(event_id, question_id).await?.ok_or(DomainError::NotFound)?;
    // 返信は 1 段のみ(product-specs/イベント.md)
    if parent.reply_to_id.is_some() {
        return Err(DomainError::Invalid("回答には返信できません".into()));
    }
    if user_id != meta.organizer_id && user_id != parent.author_id {
        return Err(DomainError::Forbidden);
    }

    let now = deps.clock.now();
    // sd08-114〜116: 回答を登録する
    let created =
        deps.events.create_question(event_id, user_id, Some(question_id), &body, now).await?;

    // sd08-117〜119: 相手(主催者なら質問者、質問者なら主催者)に返信を通知する(種別 7)
    let recipient = if user_id == meta.organizer_id { parent.author_id } else { meta.organizer_id };
    if recipient != user_id {
        let detail = notification_preview("イベント質問への返信: ", &body);
        deps.notifications
            .notify_users_if_enabled(
                &[recipient],
                Some(user_id),
                event_id,
                NOTIFICATION_KIND_EVENT_CHAT,
                &detail,
                now,
            )
            .await?;
    }

    // sd08-120〜122: 返信を記録する
    let log_detail = format!(
        "question_id={},reply_to_id={},event_id={}",
        created.question_id.0, question_id.0, event_id.0
    );
    deps.user_operation_logs
        .record(user_id, UserOperation::CreateEventQuestion, Some(&log_detail), now)
        .await?;

    Ok(EventQuestionReplyItem {
        question_id: created.question_id,
        event_id: created.event_id,
        reply_to_id: question_id,
        author_id: created.author_id,
        author_display_name: created.author_display_name,
        is_organizer: created.author_id == meta.organizer_id,
        is_mine: true,
        body: created.body,
        posted_at: created.posted_at,
        can_delete: true,
    })
}

/// sd08-131〜138: 投稿した本人または主催者が質問・回答を論理削除する(質問なら配下の回答も削除)。
pub async fn delete_question(
    deps: &EventsDeps,
    user_id: UserId,
    event_id: EventId,
    question_id: EventQuestionId,
) -> DomainResult<DeleteEventQuestionOutcome> {
    let viewer = deps.events.find_viewer(user_id).await?.ok_or(DomainError::Unauthorized)?;
    let meta = deps
        .events
        .find_visible_event_meta(event_id, &viewer)
        .await?
        .ok_or(DomainError::NotFound)?;
    let target =
        deps.events.find_question(event_id, question_id).await?.ok_or(DomainError::NotFound)?;
    if user_id != target.author_id && user_id != meta.organizer_id {
        return Err(DomainError::Forbidden);
    }

    let now = deps.clock.now();
    // sd08-132〜134: 質問・回答を論理削除する
    let deleted = deps.events.soft_delete_question(event_id, question_id, now).await?;
    if !deleted {
        return Err(DomainError::NotFound);
    }

    // sd08-135〜137: 質問・回答の削除を記録する
    let log_detail = format!("question_id={},event_id={}", question_id.0, event_id.0);
    deps.user_operation_logs
        .record(user_id, UserOperation::DeleteEventQuestion, Some(&log_detail), now)
        .await?;
    Ok(DeleteEventQuestionOutcome { question_id, status: "deleted" })
}

/// sd08-148〜164: 主催者が開始前のイベントを中止にし、参加者へ常に通知する(種別 10)。
pub async fn cancel_event(
    deps: &EventsDeps,
    user_id: UserId,
    event_id: EventId,
    raw_reason: &str,
) -> DomainResult<EventDetail> {
    // sd08-149: 中止理由が空でないことを確認する
    let reason = validate_cancel_reason(raw_reason)?;
    let viewer = deps.events.find_viewer(user_id).await?.ok_or(DomainError::Unauthorized)?;
    let meta = deps
        .events
        .find_visible_event_meta(event_id, &viewer)
        .await?
        .ok_or(DomainError::NotFound)?;
    if meta.organizer_id != user_id {
        return Err(DomainError::Forbidden);
    }
    if meta.event_status == EventStatus::Canceled {
        return Err(DomainError::Conflict("このイベントはすでに中止しています".into()));
    }
    let now = deps.clock.now();
    if now >= meta.starts_at {
        return Err(DomainError::Conflict("開始日時を過ぎたイベントは中止できません".into()));
    }

    // sd08-150〜152: 条件付き UPDATE でイベントを中止にする
    let updated = deps.events.cancel_event(event_id, user_id, &reason, now).await?;
    if !updated {
        return Err(DomainError::Conflict("このイベントは中止できませんでした".into()));
    }

    // sd08-153〜158: 参加者にイベントの中止を通知する(種別 10・常に通知)
    let participants = deps.events.list_active_participant_ids(event_id).await?;
    if !participants.is_empty() {
        let prefix = format!("「{}」は中止しました: ", meta.title);
        let detail = notification_preview(&prefix, &reason);
        deps.notifications
            .notify_users_always(
                &participants,
                Some(user_id),
                event_id,
                NOTIFICATION_KIND_EVENT_CANCELED,
                &detail,
                now,
            )
            .await?;
    }

    // sd08-159〜161: イベントの中止を記録する
    let log_detail = format!("event_id={}", event_id.0);
    deps.user_operation_logs
        .record(user_id, UserOperation::CancelEvent, Some(&log_detail), now)
        .await?;

    get_event_detail(deps, user_id, event_id).await
}

/// sd40-2〜40: イベントを論理削除する(主催者または管理者。sd26・sd36 からも再利用可能)。
pub async fn delete_event(
    deps: &EventsDeps,
    caller: Principal,
    event_id: EventId,
) -> DomainResult<DeleteEventOutcome> {
    // sd40-3〜5: 削除できるか確認する
    let target = deps.events.find_event_for_delete(event_id).await?.ok_or(DomainError::NotFound)?;

    match caller {
        Principal::User(uid) => {
            if target.organizer_id != uid {
                // 公開範囲外のイベントは存在を漏らさず 404(product-specs/イベント.md)
                let viewer =
                    deps.events.find_viewer(uid).await?.ok_or(DomainError::Unauthorized)?;
                if !viewer.can_view(
                    target.organizer_id,
                    target.visibility,
                    &target.visibility_department_ids,
                ) {
                    return Err(DomainError::NotFound);
                }
                return Err(DomainError::Forbidden);
            }
        }
        Principal::Admin(_) => {
            // 管理者は任意の未削除イベントを削除できる(sd26・sd36)
        }
    }

    let now = deps.clock.now();
    // sd40-6〜32: 参加者取得・参加/お知らせ/質問/いいね/共有/イベントを 1 Tx で論理削除する(ADR-0086)
    let participants =
        deps.events.soft_delete_event(event_id, now).await?.ok_or(DomainError::NotFound)?;

    // sd40-9〜11: 開催前で、まだ中止していない場合は参加者へ中止通知(種別 10・常に通知)
    if now < target.starts_at
        && target.event_status == EventStatus::Scheduled
        && !participants.is_empty()
    {
        let actor = match caller {
            Principal::User(uid) => Some(uid),
            Principal::Admin(_) => None,
        };
        let detail = notification_preview("イベントは削除(中止)されました: ", &target.title);
        deps.notifications
            .notify_users_always(
                &participants,
                actor,
                event_id,
                NOTIFICATION_KIND_EVENT_CANCELED,
                &detail,
                now,
            )
            .await?;
    }

    // sd40-12〜14: 管理者が削除した場合は主催者へ削除通知(種別 12・常に通知)
    if matches!(caller, Principal::Admin(_)) {
        let detail = notification_preview("管理者によりイベントが削除されました: ", &target.title);
        deps.notifications
            .notify_users_always(
                &[target.organizer_id],
                None,
                event_id,
                NOTIFICATION_KIND_EVENT_DELETED_BY_ADMIN,
                &detail,
                now,
            )
            .await?;
    }

    // sd40-33〜38: 操作ログを記録する
    match caller {
        Principal::User(uid) => {
            let detail = format!("event_id={}", event_id.0);
            deps.user_operation_logs
                .record(uid, UserOperation::DeleteEvent, Some(&detail), now)
                .await?;
        }
        Principal::Admin(admin_id) => {
            deps.admin_operation_logs
                .record(admin_id, AdminOperation::DeleteEvent, event_id.0, None, now)
                .await?;
        }
    }

    Ok(DeleteEventOutcome { event_id, status: "deleted" })
}

/// sd42-1〜11: 翌日(JST)開催の未削除・未中止イベントの参加者へ前日のお知らせを冪等に登録する(ADR-0081)。
pub async fn send_day_before_reminders(
    deps: &EventsDeps,
    provided_secret: Option<&str>,
) -> DomainResult<DayBeforeRemindersOutcome> {
    // sd42-2: 呼び出し元が定期実行であることを共有シークレットの定数時間比較で確認する(ADR-0081)
    if !verify_scheduler_secret(deps.scheduler_secret.as_deref(), provided_secret) {
        return Err(DomainError::Unauthorized);
    }

    let now = deps.clock.now();
    let target_date_jst = jst_tomorrow_date_string(now);
    // sd42-3〜5: 翌日に開催する未削除・未中止イベントを取得する
    let events = deps.events.list_tomorrow_active_events(now).await?;
    let mut notified_count = 0u64;

    for ev in &events {
        // sd42-6〜8: 状態が参加の参加者を取得する
        let participants = deps.events.list_active_participant_ids(ev.event_id).await?;
        if participants.is_empty() {
            continue;
        }
        // sd42-9〜11: 通知設定がオンで、まだ送っていない宛先だけに前日のお知らせを登録する(種別 8)
        let detail = notification_preview("明日のイベントのお知らせ: ", &ev.title);
        notified_count += deps
            .notifications
            .notify_day_before_if_unsent(&participants, ev.event_id, &detail, now)
            .await?;
    }

    Ok(DayBeforeRemindersOutcome {
        target_date_jst,
        event_count: events.len() as i64,
        notified_count,
    })
}

/// 定数時間比較で共有シークレットを検証する(未設定・空は常に拒否: ADR-0081)。
pub fn verify_scheduler_secret(configured: Option<&str>, provided: Option<&str>) -> bool {
    let Some(expected) = configured.map(str::trim).filter(|s| !s.is_empty()) else {
        return false;
    };
    let Some(actual) = provided else {
        return false;
    };
    constant_time_eq(expected.as_bytes(), actual.as_bytes())
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    let mut diff = a.len() ^ b.len();
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= usize::from(x ^ y);
    }
    diff == 0
}

async fn ensure_departments_exist(deps: &EventsDeps, ids: &[DepartmentId]) -> DomainResult<()> {
    if ids.is_empty() {
        return Ok(());
    }
    let existing = deps.departments.existing_ids(ids).await?;
    if existing.len() != ids.len() {
        return Err(DomainError::Invalid("存在しない学科が含まれています".into()));
    }
    Ok(())
}

async fn ensure_facility_exists(deps: &EventsDeps, facility_id: FacilityId) -> DomainResult<()> {
    if deps.facilities.find_facility(facility_id).await?.is_none() {
        return Err(DomainError::Invalid("指定した施設が見つかりません".into()));
    }
    Ok(())
}

async fn validate_and_stat_cover(
    deps: &EventsDeps,
    user_id: UserId,
    raw_path: &str,
) -> DomainResult<String> {
    let path = validate_event_cover_path(user_id, raw_path)?;
    let info = deps.media_storage.stat(&path).await?.ok_or_else(|| {
        DomainError::Invalid(format!("カバー画像がアップロードされていません: {path}"))
    })?;
    validate_stored_object(MediaKind::Photo, &path, &info)?;
    Ok(path)
}

/// イベント一覧のカバー画像(`events/...`)をまとめて 1 回で署名する。
/// `events/` 配下以外の値(外部 URL 等)はそのまま返さず `None` に落とす。
/// 1 件または全体の署名に失敗しても一覧全体を 500 にせず、そのカバー画像だけ None で返す(ADR-0069)。
async fn sign_event_list(
    deps: &EventsDeps,
    viewer_id: UserId,
    stored_list: Vec<StoredEventListItem>,
    now: DateTime<Utc>,
) -> Vec<EventListItem> {
    let paths: Vec<String> = stored_list
        .iter()
        .filter_map(|s| {
            s.cover_image_path
                .as_deref()
                .filter(|p| is_event_cover_storage_path(p))
                .map(String::from)
        })
        .collect();
    let urls = if paths.is_empty() {
        Vec::new()
    } else {
        match deps.media_storage.issue_download_urls(&paths).await {
            Ok(list) if list.len() == paths.len() => list,
            _ => vec![None; paths.len()],
        }
    };
    let mut urls = urls.into_iter();
    stored_list
        .into_iter()
        .map(|stored| {
            let signed =
                if stored.cover_image_path.as_deref().is_some_and(is_event_cover_storage_path) {
                    urls.next().flatten()
                } else {
                    None
                };
            stored.into_list_item(viewer_id, signed, now)
        })
        .collect()
}

async fn sign_single_cover(deps: &EventsDeps, path: Option<&str>) -> Option<String> {
    let p = path.filter(|s| is_event_cover_storage_path(s))?;
    deps.media_storage
        .issue_download_urls(&[p.to_string()])
        .await
        .ok()
        .and_then(|mut v| v.pop())
        .flatten()
}

fn notification_preview(prefix: &str, text: &str) -> String {
    let mut out = String::from(prefix);
    let remain = 500usize.saturating_sub(out.chars().count());
    let body: String = text.chars().take(remain).collect();
    out.push_str(&body);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{HashMap, HashSet};
    use std::sync::Mutex;

    use async_trait::async_trait;
    use chrono::{TimeDelta, TimeZone};

    use crate::domain::admin_operation_log::AdminOperationLogEntry;
    use crate::domain::auto_login_token::{AdminId, RawToken};
    use crate::domain::department::Department;
    use crate::domain::event::{
        EventAnnouncementId, EventDeleteTarget, EventEditTx, EventJoinTx, EventQuestionMeta,
        EventViewer, LockedEventForEdit, LockedEventForJoin, StoredEventDetail,
        StoredEventQuestion, TomorrowEventTarget, VisibleEventMeta,
    };
    use crate::domain::facility::{Building, BuildingId, Facility};
    use crate::domain::media::StoredObjectInfo;
    use crate::domain::user::UserType;
    use crate::domain::user_operation_log::UserOperationLogEntry;

    fn now_t() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 17, 6, 0, 0).single().expect("valid")
    }

    struct FixedClock(DateTime<Utc>);
    impl Clock for FixedClock {
        fn now(&self) -> DateTime<Utc> {
            self.0
        }
    }

    struct FixedTokenGen;
    impl TokenGenerator for FixedTokenGen {
        fn generate(&self) -> DomainResult<RawToken> {
            RawToken::new("a".repeat(64))
        }
    }

    #[derive(Clone)]
    struct FakeEvent {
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

    #[derive(Default)]
    struct FakeState {
        viewers: HashMap<UserId, EventViewer>,
        inactive_users: HashSet<UserId>,
        departments: Vec<Department>,
        facilities: HashMap<FacilityId, Facility>,
        events: Vec<FakeEvent>,
        participations: HashMap<(UserId, EventId), EventParticipationStatus>,
        likes: HashSet<(UserId, EventId)>,
        shares: HashSet<(UserId, EventId)>,
        announcements: Vec<EventAnnouncementItem>,
        questions: Vec<(StoredEventQuestion, bool)>, // (item, is_deleted)
        bell_subscribers: HashMap<UserId, Vec<UserId>>,
        notifications: Vec<(UserId, Option<UserId>, EventId, i32, String, bool)>, // last bool = always
        sent_reminders: HashSet<(UserId, EventId)>,
        user_logs: Vec<(UserId, UserOperation, Option<String>)>,
        admin_logs: Vec<(AdminId, AdminOperation, i64)>,
        stored_media: HashMap<String, StoredObjectInfo>,
        broken_sign_paths: HashSet<String>,
        next_event_id: i64,
        next_announcement_id: i64,
        next_question_id: i64,
    }

    #[derive(Clone)]
    struct FakeRepos(Arc<Mutex<FakeState>>);

    impl FakeRepos {
        fn new() -> Self {
            let mut st = FakeState {
                next_event_id: 1,
                next_announcement_id: 1,
                next_question_id: 1,
                ..Default::default()
            };
            st.departments.push(Department {
                department_id: DepartmentId(1),
                college: "ITカレッジ".into(),
                department_name: "ITスペシャリスト科".into(),
            });
            st.departments.push(Department {
                department_id: DepartmentId(2),
                college: "デザインカレッジ".into(),
                department_name: "グラフィックデザイン科".into(),
            });
            st.facilities.insert(
                FacilityId(10),
                Facility {
                    facility_id: FacilityId(10),
                    building_id: Some(BuildingId(1)),
                    floor_number: Some(3),
                    facility_name: "305教室".into(),
                    facility_kind: 1,
                },
            );
            st.viewers.insert(
                UserId(1),
                EventViewer {
                    user_id: UserId(1),
                    user_type: UserType::Student,
                    department_id: Some(DepartmentId(1)),
                    display_name: "主催 太郎".into(),
                },
            );
            st.viewers.insert(
                UserId(2),
                EventViewer {
                    user_id: UserId(2),
                    user_type: UserType::Student,
                    department_id: Some(DepartmentId(1)),
                    display_name: "参加 花子".into(),
                },
            );
            st.viewers.insert(
                UserId(3),
                EventViewer {
                    user_id: UserId(3),
                    user_type: UserType::Student,
                    department_id: Some(DepartmentId(2)),
                    display_name: "他学科 次郎".into(),
                },
            );
            st.viewers.insert(
                UserId(4),
                EventViewer {
                    user_id: UserId(4),
                    user_type: UserType::Staff,
                    department_id: None,
                    display_name: "教職員 先生".into(),
                },
            );
            Self(Arc::new(Mutex::new(st)))
        }

        fn to_stored_item(
            st: &FakeState,
            ev: &FakeEvent,
            viewer_id: UserId,
        ) -> StoredEventListItem {
            let participant_count = st
                .participations
                .iter()
                .filter(|((_, eid), status)| {
                    *eid == ev.id && **status == EventParticipationStatus::Participating
                })
                .count() as i64;
            let my_participation_status = st.participations.get(&(viewer_id, ev.id)).copied();
            let fac = ev.facility_id.and_then(|fid| st.facilities.get(&fid));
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
                liked_by_me: st.likes.contains(&(viewer_id, ev.id)),
                shared_by_me: st.shares.contains(&(viewer_id, ev.id)),
                participant_count,
                my_participation_status,
                posted_at: ev.posted_at,
            }
        }
    }

    struct FakeJoinTx(Arc<Mutex<FakeState>>);

    #[async_trait]
    impl EventJoinTx for FakeJoinTx {
        async fn lock_visible_event(
            &mut self,
            event_id: EventId,
            viewer: &EventViewer,
        ) -> DomainResult<Option<LockedEventForJoin>> {
            let st = self.0.lock().expect("lock");
            Ok(st.events.iter().find(|e| e.id == event_id && !e.is_deleted).and_then(|e| {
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
            let st = self.0.lock().expect("lock");
            Ok(st.participations.get(&(user_id, event_id)).copied())
        }

        async fn count_participants(&mut self, event_id: EventId) -> DomainResult<i64> {
            let st = self.0.lock().expect("lock");
            Ok(st
                .participations
                .iter()
                .filter(|((_, eid), s)| {
                    *eid == event_id && **s == EventParticipationStatus::Participating
                })
                .count() as i64)
        }

        async fn upsert_participation(
            &mut self,
            event_id: EventId,
            user_id: UserId,
            _applied_at: DateTime<Utc>,
        ) -> DomainResult<bool> {
            let mut st = self.0.lock().expect("lock");
            let prev = st.participations.get(&(user_id, event_id)).copied();
            if prev == Some(EventParticipationStatus::Participating) {
                return Ok(false);
            }
            st.participations.insert((user_id, event_id), EventParticipationStatus::Participating);
            Ok(true)
        }

        async fn commit(self: Box<Self>) -> DomainResult<()> {
            Ok(())
        }
    }

    struct FakeEditTx(Arc<Mutex<FakeState>>);

    #[async_trait]
    impl EventEditTx for FakeEditTx {
        async fn lock_event_for_edit(
            &mut self,
            event_id: EventId,
        ) -> DomainResult<Option<LockedEventForEdit>> {
            let st = self.0.lock().expect("lock");
            Ok(st.events.iter().find(|e| e.id == event_id && !e.is_deleted).map(|e| {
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
            let st = self.0.lock().expect("lock");
            Ok(st
                .participations
                .iter()
                .filter(|((_, eid), s)| {
                    *eid == event_id && **s == EventParticipationStatus::Participating
                })
                .count() as i64)
        }

        async fn update_event(
            &mut self,
            event_id: EventId,
            organizer_id: UserId,
            input: &UpdateEventData,
        ) -> DomainResult<bool> {
            let mut st = self.0.lock().expect("lock");
            // 本物の UPDATE と同じ条件(主催者・未中止・未削除)
            let Some(ev) = st.events.iter_mut().find(|e| {
                e.id == event_id
                    && !e.is_deleted
                    && e.organizer_id == organizer_id
                    && e.status == EventStatus::Scheduled
            }) else {
                return Ok(false);
            };
            ev.title = input.title.clone();
            ev.organizer_display_name = input.organizer_display_name.clone();
            ev.cover_image_path = input.cover_image_path.clone();
            ev.starts_at = input.starts_at;
            ev.ends_at = input.ends_at;
            ev.doors_open_at = input.doors_open_at;
            ev.venue_type = input.venue_type;
            ev.facility_id = input.facility_id;
            ev.place = input.place.clone();
            ev.visibility = input.visibility;
            ev.dept_ids = input.department_ids.clone();
            ev.capacity = input.capacity;
            ev.entry_deadline = input.entry_deadline;
            ev.description = input.description.clone();
            Ok(true)
        }

        async fn commit(self: Box<Self>) -> DomainResult<()> {
            Ok(())
        }
    }

    #[async_trait]
    impl EventRepo for FakeRepos {
        async fn find_viewer(&self, user_id: UserId) -> DomainResult<Option<EventViewer>> {
            Ok(self.0.lock().expect("lock").viewers.get(&user_id).cloned())
        }

        async fn is_active_user(&self, user_id: UserId) -> DomainResult<bool> {
            let st = self.0.lock().expect("lock");
            Ok(st.viewers.contains_key(&user_id) && !st.inactive_users.contains(&user_id))
        }

        async fn list_events(
            &self,
            viewer: &EventViewer,
            _filter: &EventFilter,
            sort: EventSort,
            participating_only: bool,
            now: DateTime<Utc>,
            limit: i64,
            offset: i64,
        ) -> DomainResult<Vec<StoredEventListItem>> {
            let st = self.0.lock().expect("lock");
            let jst_today = (now + TimeDelta::hours(9)).date_naive();
            let mut out: Vec<StoredEventListItem> = st
                .events
                .iter()
                .filter(|e| !e.is_deleted)
                .filter(|e| viewer.can_view(e.organizer_id, e.visibility, &e.dept_ids))
                .filter(|e| {
                    e.status == EventStatus::Scheduled
                        || (e.starts_at + TimeDelta::hours(9)).date_naive() >= jst_today
                })
                .filter(|e| {
                    !participating_only
                        || st.participations.get(&(viewer.user_id, e.id))
                            == Some(&EventParticipationStatus::Participating)
                })
                .map(|e| Self::to_stored_item(&st, e, viewer.user_id))
                .collect();
            match sort {
                EventSort::Soonest => out.sort_by_key(|a| a.starts_at),
                EventSort::Popular => out.sort_by(|a, b| {
                    (b.participant_count + i64::from(b.like_count))
                        .cmp(&(a.participant_count + i64::from(a.like_count)))
                        .then_with(|| a.starts_at.cmp(&b.starts_at))
                }),
            }
            Ok(out.into_iter().skip(offset as usize).take(limit as usize).collect())
        }

        async fn count_events(
            &self,
            viewer: &EventViewer,
            filter: &EventFilter,
            participating_only: bool,
            now: DateTime<Utc>,
        ) -> DomainResult<i64> {
            let st = self.0.lock().expect("lock");
            let jst_today = (now + TimeDelta::hours(9)).date_naive();
            let count = st
                .events
                .iter()
                .filter(|e| !e.is_deleted)
                .filter(|e| viewer.can_view(e.organizer_id, e.visibility, &e.dept_ids))
                .filter(|e| {
                    e.status == EventStatus::Scheduled
                        || (e.starts_at + TimeDelta::hours(9)).date_naive() >= jst_today
                })
                .filter(|e| {
                    !participating_only
                        || st.participations.get(&(viewer.user_id, e.id))
                            == Some(&EventParticipationStatus::Participating)
                })
                .filter(|e| match filter.department_id {
                    None => true,
                    Some(dept_id) => {
                        st.viewers.get(&e.organizer_id).and_then(|v| v.department_id)
                            == Some(dept_id)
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
            let st = self.0.lock().expect("lock");
            let jst_today = (now + TimeDelta::hours(9)).date_naive();
            let mut out: Vec<StoredEventListItem> = st
                .events
                .iter()
                .filter(|e| !e.is_deleted)
                .filter(|e| viewer.can_view(e.organizer_id, e.visibility, &e.dept_ids))
                .filter(|e| {
                    e.status == EventStatus::Scheduled
                        || (e.starts_at + TimeDelta::hours(9)).date_naive() >= jst_today
                })
                .filter(|e| {
                    e.organizer_id == target_user_id
                        || st.participations.get(&(target_user_id, e.id))
                            == Some(&EventParticipationStatus::Participating)
                })
                .map(|e| Self::to_stored_item(&st, e, viewer.user_id))
                .collect();
            out.sort_by(|a, b| {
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
            Ok(out.into_iter().skip(offset as usize).take(limit as usize).collect())
        }

        async fn find_visible_event_detail(
            &self,
            event_id: EventId,
            viewer: &EventViewer,
        ) -> DomainResult<Option<StoredEventDetail>> {
            let st = self.0.lock().expect("lock");
            let Some(ev) = st.events.iter().find(|e| e.id == event_id && !e.is_deleted) else {
                return Ok(None);
            };
            if !viewer.can_view(ev.organizer_id, ev.visibility, &ev.dept_ids) {
                return Ok(None);
            }
            let announcements: Vec<_> =
                st.announcements.iter().filter(|a| a.event_id == event_id).cloned().collect();
            let questions: Vec<_> = st
                .questions
                .iter()
                .filter(|(q, del)| q.event_id == event_id && !*del)
                .map(|(q, _)| q.clone())
                .collect();
            Ok(Some(StoredEventDetail {
                event: Self::to_stored_item(&st, ev, viewer.user_id),
                announcements,
                questions,
            }))
        }

        async fn find_visible_event_meta(
            &self,
            event_id: EventId,
            viewer: &EventViewer,
        ) -> DomainResult<Option<VisibleEventMeta>> {
            let st = self.0.lock().expect("lock");
            Ok(st.events.iter().find(|e| e.id == event_id && !e.is_deleted).and_then(|e| {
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
            let mut st = self.0.lock().expect("lock");
            let id = EventId(st.next_event_id);
            st.next_event_id += 1;
            st.events.push(FakeEvent {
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
            Ok(Box::new(FakeJoinTx(self.0.clone())))
        }

        async fn begin_edit(&self) -> DomainResult<Box<dyn EventEditTx>> {
            Ok(Box::new(FakeEditTx(self.0.clone())))
        }

        async fn cancel_participation(
            &self,
            event_id: EventId,
            user_id: UserId,
        ) -> DomainResult<(bool, i64)> {
            let mut st = self.0.lock().expect("lock");
            let updated = if st.participations.get(&(user_id, event_id))
                == Some(&EventParticipationStatus::Participating)
            {
                st.participations.insert((user_id, event_id), EventParticipationStatus::Canceled);
                true
            } else {
                false
            };
            let count = st
                .participations
                .iter()
                .filter(|((_, eid), s)| {
                    *eid == event_id && **s == EventParticipationStatus::Participating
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
            let mut st = self.0.lock().expect("lock");
            let liked = if st.likes.remove(&(user_id, event_id)) {
                false
            } else {
                st.likes.insert((user_id, event_id));
                true
            };
            let ev = st.events.iter_mut().find(|e| e.id == event_id).expect("event");
            ev.like_count = if liked { ev.like_count + 1 } else { (ev.like_count - 1).max(0) };
            Ok(EventLikeToggleOutcome { event_id, liked, like_count: ev.like_count })
        }

        async fn toggle_share(
            &self,
            user_id: UserId,
            event_id: EventId,
            _now: DateTime<Utc>,
        ) -> DomainResult<EventShareToggleOutcome> {
            let mut st = self.0.lock().expect("lock");
            let shared = if st.shares.remove(&(user_id, event_id)) {
                false
            } else {
                st.shares.insert((user_id, event_id));
                true
            };
            let ev = st.events.iter_mut().find(|e| e.id == event_id).expect("event");
            ev.share_count = if shared { ev.share_count + 1 } else { (ev.share_count - 1).max(0) };
            Ok(EventShareToggleOutcome { event_id, shared, share_count: ev.share_count })
        }

        async fn create_announcement(
            &self,
            event_id: EventId,
            author_id: UserId,
            body: &str,
            now: DateTime<Utc>,
        ) -> DomainResult<EventAnnouncementItem> {
            let mut st = self.0.lock().expect("lock");
            let id = EventAnnouncementId(st.next_announcement_id);
            st.next_announcement_id += 1;
            let name =
                st.viewers.get(&author_id).map(|v| v.display_name.clone()).unwrap_or_default();
            let item = EventAnnouncementItem {
                announcement_id: id,
                event_id,
                author_id,
                author_display_name: name,
                body: body.into(),
                posted_at: now,
            };
            st.announcements.insert(0, item.clone());
            Ok(item)
        }

        async fn list_active_participant_ids(
            &self,
            event_id: EventId,
        ) -> DomainResult<Vec<UserId>> {
            let st = self.0.lock().expect("lock");
            Ok(st
                .participations
                .iter()
                .filter(|((_, eid), s)| {
                    *eid == event_id && **s == EventParticipationStatus::Participating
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
            let mut st = self.0.lock().expect("lock");
            let id = EventQuestionId(st.next_question_id);
            st.next_question_id += 1;
            let name =
                st.viewers.get(&author_id).map(|v| v.display_name.clone()).unwrap_or_default();
            let item = StoredEventQuestion {
                question_id: id,
                event_id,
                reply_to_id,
                author_id,
                author_display_name: name,
                body: body.into(),
                posted_at: now,
            };
            st.questions.push((item.clone(), false));
            Ok(item)
        }

        async fn find_question(
            &self,
            event_id: EventId,
            question_id: EventQuestionId,
        ) -> DomainResult<Option<EventQuestionMeta>> {
            let st = self.0.lock().expect("lock");
            Ok(st
                .questions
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
            let mut st = self.0.lock().expect("lock");
            let mut hit = false;
            for (q, del) in &mut st.questions {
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
            let mut st = self.0.lock().expect("lock");
            let Some(ev) = st.events.iter_mut().find(|e| {
                e.id == event_id
                    && e.organizer_id == organizer_id
                    && !e.is_deleted
                    && e.status == EventStatus::Scheduled
                    && canceled_at < e.starts_at
            }) else {
                return Ok(false);
            };
            ev.status = EventStatus::Canceled;
            ev.cancel_reason = Some(cancel_reason.into());
            ev.canceled_at = Some(canceled_at);
            Ok(true)
        }

        async fn find_event_for_delete(
            &self,
            event_id: EventId,
        ) -> DomainResult<Option<EventDeleteTarget>> {
            let st = self.0.lock().expect("lock");
            Ok(st.events.iter().find(|e| e.id == event_id && !e.is_deleted).map(|e| {
                EventDeleteTarget {
                    event_id: e.id,
                    organizer_id: e.organizer_id,
                    title: e.title.clone(),
                    starts_at: e.starts_at,
                    event_status: e.status,
                    visibility: e.visibility,
                    visibility_department_ids: e.dept_ids.clone(),
                }
            }))
        }

        async fn soft_delete_event(
            &self,
            event_id: EventId,
            _deleted_at: DateTime<Utc>,
        ) -> DomainResult<Option<Vec<UserId>>> {
            let mut st = self.0.lock().expect("lock");
            let Some(pos) = st.events.iter().position(|e| e.id == event_id && !e.is_deleted) else {
                return Ok(None);
            };
            let participants: Vec<UserId> = st
                .participations
                .iter()
                .filter(|((_, eid), s)| {
                    *eid == event_id && **s == EventParticipationStatus::Participating
                })
                .map(|((uid, _), _)| *uid)
                .collect();
            st.events[pos].is_deleted = true;
            st.participations.retain(|(_, eid), _| *eid != event_id);
            Ok(Some(participants))
        }

        async fn list_tomorrow_active_events(
            &self,
            now: DateTime<Utc>,
        ) -> DomainResult<Vec<TomorrowEventTarget>> {
            let st = self.0.lock().expect("lock");
            let jst_tomorrow = (now + TimeDelta::hours(9)).date_naive() + TimeDelta::days(1);
            Ok(st
                .events
                .iter()
                .filter(|e| {
                    !e.is_deleted
                        && e.status == EventStatus::Scheduled
                        && (e.starts_at + TimeDelta::hours(9)).date_naive() == jst_tomorrow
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
    impl FacilityRepo for FakeRepos {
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
    impl DepartmentRepo for FakeRepos {
        async fn find_by_student_number(
            &self,
            _student_number: &str,
        ) -> DomainResult<Option<DepartmentId>> {
            Ok(None)
        }
        async fn list_all(&self) -> DomainResult<Vec<Department>> {
            Ok(self.0.lock().expect("lock").departments.clone())
        }
        async fn existing_ids(&self, ids: &[DepartmentId]) -> DomainResult<Vec<DepartmentId>> {
            let st = self.0.lock().expect("lock");
            Ok(ids
                .iter()
                .copied()
                .filter(|id| st.departments.iter().any(|d| d.department_id == *id))
                .collect())
        }
    }

    #[async_trait]
    impl EventNotificationRepo for FakeRepos {
        async fn list_bell_subscribers_in_scope(
            &self,
            organizer_id: UserId,
            visibility: EventVisibility,
            target_department_ids: &[DepartmentId],
        ) -> DomainResult<Vec<UserId>> {
            let st = self.0.lock().expect("lock");
            let subs = st.bell_subscribers.get(&organizer_id).cloned().unwrap_or_default();
            Ok(subs
                .into_iter()
                .filter(|uid| {
                    st.viewers.get(uid).is_some_and(|v| {
                        v.can_view(organizer_id, visibility, target_department_ids)
                    })
                })
                .collect())
        }

        async fn notify_users_if_enabled(
            &self,
            recipient_ids: &[UserId],
            actor_user_id: Option<UserId>,
            event_id: EventId,
            kind: i32,
            detail: &str,
            _created_at: DateTime<Utc>,
        ) -> DomainResult<u64> {
            let mut st = self.0.lock().expect("lock");
            let mut count = 0;
            for &r in recipient_ids {
                if actor_user_id == Some(r) {
                    continue;
                }
                st.notifications.push((r, actor_user_id, event_id, kind, detail.into(), false));
                count += 1;
            }
            Ok(count)
        }

        async fn notify_users_always(
            &self,
            recipient_ids: &[UserId],
            actor_user_id: Option<UserId>,
            event_id: EventId,
            kind: i32,
            detail: &str,
            _created_at: DateTime<Utc>,
        ) -> DomainResult<u64> {
            let mut st = self.0.lock().expect("lock");
            let mut count = 0;
            for &r in recipient_ids {
                if actor_user_id == Some(r) {
                    continue;
                }
                st.notifications.push((r, actor_user_id, event_id, kind, detail.into(), true));
                count += 1;
            }
            Ok(count)
        }

        async fn notify_day_before_if_unsent(
            &self,
            recipient_ids: &[UserId],
            event_id: EventId,
            detail: &str,
            _created_at: DateTime<Utc>,
        ) -> DomainResult<u64> {
            let mut st = self.0.lock().expect("lock");
            let mut count = 0;
            for &r in recipient_ids {
                if st.sent_reminders.insert((r, event_id)) {
                    st.notifications.push((
                        r,
                        None,
                        event_id,
                        crate::domain::event::NOTIFICATION_KIND_EVENT_REMINDER,
                        detail.into(),
                        false,
                    ));
                    count += 1;
                }
            }
            Ok(count)
        }
    }

    #[async_trait]
    impl MediaStorage for FakeRepos {
        async fn issue_upload_url(
            &self,
            storage_path: &str,
            content_type: &str,
            _max_bytes: u64,
        ) -> DomainResult<IssuedUploadUrl> {
            Ok(IssuedUploadUrl {
                upload_url: format!("https://upload.example/{storage_path}"),
                storage_path: storage_path.into(),
                method: "PUT".into(),
                content_type: content_type.into(),
                expires_in_secs: 300,
            })
        }

        async fn issue_download_urls(
            &self,
            storage_paths: &[String],
        ) -> DomainResult<Vec<Option<String>>> {
            let st = self.0.lock().expect("lock");
            Ok(storage_paths
                .iter()
                .map(|p| {
                    if st.broken_sign_paths.contains(p) {
                        None
                    } else {
                        Some(format!("https://cdn.example/{p}"))
                    }
                })
                .collect())
        }

        async fn stat(&self, storage_path: &str) -> DomainResult<Option<StoredObjectInfo>> {
            Ok(self.0.lock().expect("lock").stored_media.get(storage_path).cloned())
        }
    }

    #[async_trait]
    impl UserOperationLogRepo for FakeRepos {
        async fn record(
            &self,
            user_id: UserId,
            operation: UserOperation,
            detail: Option<&str>,
            _logged_at: DateTime<Utc>,
        ) -> DomainResult<()> {
            self.0.lock().expect("lock").user_logs.push((
                user_id,
                operation,
                detail.map(String::from),
            ));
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
    impl AdminOperationLogRepo for FakeRepos {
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
        async fn list_recent(
            &self,
            _limit: i64,
            _offset: i64,
        ) -> DomainResult<Vec<AdminOperationLogEntry>> {
            Ok(vec![])
        }
    }

    fn make_deps(repos: &FakeRepos, clock: DateTime<Utc>, secret: Option<&str>) -> EventsDeps {
        let r = Arc::new(repos.clone());
        EventsDeps {
            events: r.clone(),
            facilities: r.clone(),
            departments: r.clone(),
            notifications: r.clone(),
            media_storage: r.clone(),
            token_generator: Arc::new(FixedTokenGen),
            user_operation_logs: r.clone(),
            admin_operation_logs: r,
            clock: Arc::new(FixedClock(clock)),
            scheduler_secret: secret.map(String::from),
        }
    }

    fn sample_create_cmd() -> CreateEventCommand {
        let start = now_t() + TimeDelta::days(1);
        CreateEventCommand {
            title: "新歓交流会".into(),
            organizer_display_name: None,
            cover_image_path: None,
            starts_at: start,
            ends_at: start + TimeDelta::hours(2),
            doors_open_at: Some(start - TimeDelta::minutes(30)),
            venue_type: EventVenueType::OnCampus,
            facility_id: Some(FacilityId(10)),
            place: None,
            visibility: EventVisibility::SelectedDepartments,
            department_ids: vec![DepartmentId(1)],
            has_capacity: true,
            capacity: Some(1),
            entry_deadline: Some(start - TimeDelta::hours(1)),
            description: Some("軽食あり".into()),
        }
    }

    #[tokio::test]
    async fn sd09_イベント投稿は主催者名補完とベル通知と公開範囲404と操作ログが動く() {
        let repos = FakeRepos::new();
        repos
            .0
            .lock()
            .expect("lock")
            .bell_subscribers
            .insert(UserId(1), vec![UserId(2), UserId(3)]);
        let deps = make_deps(&repos, now_t(), None);

        let created = create_event(&deps, UserId(1), sample_create_cmd()).await.expect("create");
        assert_eq!(created.organizer_display_name, "主催 太郎");
        assert_eq!(created.facility_name.as_deref(), Some("305教室"));

        // 公開範囲内の UserId(2) だけベル通知(種別 5)が届き、範囲外の UserId(3) には届かない
        {
            let st = repos.0.lock().expect("lock");
            assert_eq!(st.notifications.len(), 1);
            assert_eq!(st.notifications[0].0, UserId(2));
            assert_eq!(st.notifications[0].3, NOTIFICATION_KIND_NEW_EVENT);
            assert_eq!(st.user_logs.len(), 1);
            assert_eq!(st.user_logs[0].1, UserOperation::CreateEvent);
        }

        // 範囲外の UserId(3) は詳細も参加も 404、教職員 UserId(4) は見られる
        assert!(matches!(
            get_event_detail(&deps, UserId(3), created.event_id).await,
            Err(DomainError::NotFound)
        ));
        assert!(matches!(
            join_event(&deps, UserId(3), created.event_id).await,
            Err(DomainError::NotFound)
        ));
        assert!(get_event_detail(&deps, UserId(4), created.event_id).await.is_ok());
    }

    #[tokio::test]
    async fn 公開範囲外の人はお知らせ質問返信削除取消中止編集削除がすべて404で何も書かない() {
        let repos = FakeRepos::new();
        let deps = make_deps(&repos, now_t(), None);
        // 学科 1 だけに公開。UserId(3) は学科 2 なので範囲外(product-specs/イベント.md)
        let created = create_event(&deps, UserId(1), sample_create_cmd()).await.expect("create");
        let eid = created.event_id;
        let q = create_question(&deps, UserId(2), eid, "持ち物は？").await.expect("question");
        let (notif_before, logs_before) = {
            let st = repos.0.lock().expect("lock");
            (st.notifications.len(), st.user_logs.len())
        };

        let outsider = UserId(3);
        let cmd = sample_create_cmd();
        let update_cmd = UpdateEventCommand {
            title: cmd.title.clone(),
            organizer_display_name: None,
            cover_image_path: None,
            clear_cover_image: false,
            starts_at: cmd.starts_at,
            ends_at: cmd.ends_at,
            doors_open_at: cmd.doors_open_at,
            venue_type: cmd.venue_type,
            facility_id: cmd.facility_id,
            place: None,
            visibility: cmd.visibility,
            department_ids: cmd.department_ids.clone(),
            capacity: cmd.capacity,
            entry_deadline: cmd.entry_deadline,
            description: None,
        };
        assert!(matches!(
            cancel_participation(&deps, outsider, eid).await,
            Err(DomainError::NotFound)
        ));
        assert!(matches!(toggle_like(&deps, outsider, eid).await, Err(DomainError::NotFound)));
        assert!(matches!(toggle_share(&deps, outsider, eid).await, Err(DomainError::NotFound)));
        assert!(matches!(
            create_announcement(&deps, outsider, eid, "お知らせ").await,
            Err(DomainError::NotFound)
        ));
        assert!(matches!(
            create_question(&deps, outsider, eid, "質問").await,
            Err(DomainError::NotFound)
        ));
        assert!(matches!(
            create_question_reply(&deps, outsider, eid, q.question_id, "返信").await,
            Err(DomainError::NotFound)
        ));
        assert!(matches!(
            delete_question(&deps, outsider, eid, q.question_id).await,
            Err(DomainError::NotFound)
        ));
        assert!(matches!(
            cancel_event(&deps, outsider, eid, "理由").await,
            Err(DomainError::NotFound)
        ));
        assert!(matches!(
            update_event(&deps, outsider, eid, update_cmd).await,
            Err(DomainError::NotFound)
        ));
        assert!(matches!(
            delete_event(&deps, Principal::User(outsider), eid).await,
            Err(DomainError::NotFound)
        ));

        let st = repos.0.lock().expect("lock");
        assert_eq!(st.notifications.len(), notif_before);
        assert_eq!(st.user_logs.len(), logs_before);
    }

    #[tokio::test]
    async fn sd09_カバー画像の署名url発行と未アップロード拒否と一覧での署名失敗耐性() {
        let repos = FakeRepos::new();
        let deps = make_deps(&repos, now_t(), None);

        let issued = issue_cover_upload_url(
            &deps,
            UserId(1),
            &UploadFileSpec { content_type: "image/png".into(), size_bytes: 1024 },
        )
        .await
        .expect("issue");
        assert!(issued.storage_path.starts_with("events/1/"));

        // 未アップロードのまま登録は 400
        let mut cmd = sample_create_cmd();
        cmd.cover_image_path = Some(issued.storage_path.clone());
        assert!(matches!(
            create_event(&deps, UserId(1), cmd.clone()).await,
            Err(DomainError::Invalid(_))
        ));

        // アップロード済みなら登録でき、一覧で 1 件署名が落ちても全体は 500 にならない
        repos.0.lock().expect("lock").stored_media.insert(
            issued.storage_path.clone(),
            StoredObjectInfo { size_bytes: 1024, content_type: Some("image/png".into()) },
        );
        let ev = create_event(&deps, UserId(1), cmd).await.expect("created");
        assert!(ev.cover_image_url.is_some());

        repos.0.lock().expect("lock").broken_sign_paths.insert(issued.storage_path);
        let list = list_events(
            &deps,
            UserId(1),
            EventFilter::default(),
            EventSort::Soonest,
            false,
            None,
            None,
        )
        .await
        .expect("list ok despite broken cover");
        assert_eq!(list.events.len(), 1);
        assert!(list.events[0].cover_image_url.is_none());
    }

    #[tokio::test]
    async fn sd08_参加と定員到達通知と重複参加と締切後拒否と締切後取消が仕様どおり動く() {
        let repos = FakeRepos::new();
        let deps = make_deps(&repos, now_t(), None);
        let ev = create_event(&deps, UserId(1), sample_create_cmd()).await.expect("create");

        // 定員 1 名に UserId(2) が参加 → 参加通知 + 定員到達通知の 2 件
        let j1 = join_event(&deps, UserId(2), ev.event_id).await.expect("join");
        assert!(j1.joined && !j1.already_joined);
        assert_eq!(j1.participant_count, 1);
        assert_eq!(j1.remaining_capacity, Some(0));

        // 同じ人がもう 1 回押しても書き込み・通知なしで already_joined
        let notif_before = repos.0.lock().expect("lock").notifications.len();
        let j_dup = join_event(&deps, UserId(2), ev.event_id).await.expect("dup join");
        assert!(j_dup.already_joined);
        assert_eq!(repos.0.lock().expect("lock").notifications.len(), notif_before);

        // 教職員 UserId(4) が満員イベントに参加 → 409 定員超過
        assert!(matches!(
            join_event(&deps, UserId(4), ev.event_id).await,
            Err(DomainError::Conflict(_))
        ));

        // 申込締切を過ぎた時刻では参加不可、取り消しは可能
        let after_deadline = ev.entry_deadline.expect("deadline") + TimeDelta::minutes(1);
        let late_deps = make_deps(&repos, after_deadline, None);
        assert!(matches!(
            join_event(&late_deps, UserId(4), ev.event_id).await,
            Err(DomainError::Conflict(_))
        ));
        let cancel_res = cancel_participation(&late_deps, UserId(2), ev.event_id)
            .await
            .expect("cancel after deadline");
        assert!(cancel_res.canceled);
        assert_eq!(cancel_res.participant_count, 0);
    }

    #[tokio::test]
    async fn sd09_編集は定員下限チェックと日時場所変更時の常にオン通知が動く() {
        let repos = FakeRepos::new();
        let deps = make_deps(&repos, now_t(), None);
        let mut cmd = sample_create_cmd();
        cmd.capacity = Some(2);
        let ev = create_event(&deps, UserId(1), cmd).await.expect("create");
        join_event(&deps, UserId(2), ev.event_id).await.expect("join 2");
        join_event(&deps, UserId(4), ev.event_id).await.expect("join 4");

        // 現在 2 人参加中に定員 1 へ減らすのは 409
        let bad_edit = UpdateEventCommand {
            title: "変更後".into(),
            organizer_display_name: None,
            cover_image_path: None,
            clear_cover_image: false,
            starts_at: ev.starts_at,
            ends_at: ev.ends_at,
            doors_open_at: ev.doors_open_at,
            venue_type: EventVenueType::OnCampus,
            facility_id: Some(FacilityId(10)),
            place: None,
            visibility: EventVisibility::SelectedDepartments,
            department_ids: vec![DepartmentId(1)],
            capacity: Some(1),
            entry_deadline: ev.entry_deadline,
            description: ev.description.clone(),
        };
        assert!(matches!(
            update_event(&deps, UserId(1), ev.event_id, bad_edit.clone()).await,
            Err(DomainError::Conflict(_))
        ));

        // 開始日時と場所を学外に変更 → 参加者 2 人に種別 11(常にオン)通知
        let ok_edit = UpdateEventCommand {
            starts_at: ev.starts_at + TimeDelta::hours(1),
            ends_at: ev.ends_at + TimeDelta::hours(1),
            venue_type: EventVenueType::OffCampus,
            facility_id: None,
            place: Some("蒲田駅前ホール".into()),
            capacity: Some(5),
            ..bad_edit
        };
        let updated = update_event(&deps, UserId(1), ev.event_id, ok_edit).await.expect("updated");
        assert_eq!(updated.place.as_deref(), Some("蒲田駅前ホール"));
        let st = repos.0.lock().expect("lock");
        let kind11: Vec<_> = st
            .notifications
            .iter()
            .filter(|n| n.3 == NOTIFICATION_KIND_EVENT_SCHEDULE_OR_VENUE_CHANGED && n.5)
            .collect();
        assert_eq!(kind11.len(), 2);
    }

    #[tokio::test]
    async fn sd08_お知らせと質問返信削除と中止が権限と中止状態を守って動く() {
        let repos = FakeRepos::new();
        let deps = make_deps(&repos, now_t(), None);
        let mut cmd = sample_create_cmd();
        cmd.visibility = EventVisibility::WholeCampus;
        cmd.department_ids = vec![];
        cmd.capacity = Some(10);
        let ev = create_event(&deps, UserId(1), cmd).await.expect("create");
        join_event(&deps, UserId(2), ev.event_id).await.expect("join");

        // 主催者以外はお知らせ不可(403)
        assert!(matches!(
            create_announcement(&deps, UserId(2), ev.event_id, "連絡").await,
            Err(DomainError::Forbidden)
        ));
        let ann =
            create_announcement(&deps, UserId(1), ev.event_id, "雨天決行").await.expect("ann");
        assert_eq!(ann.body, "雨天決行");

        // 主催者は質問不可(403)、主催者以外は質問可
        assert!(matches!(
            create_question(&deps, UserId(1), ev.event_id, "自分の質問").await,
            Err(DomainError::Forbidden)
        ));
        let q = create_question(&deps, UserId(2), ev.event_id, "持ち物は？").await.expect("q");

        // 第三者 UserId(3) は返信不可(403)
        assert!(matches!(
            create_question_reply(&deps, UserId(3), ev.event_id, q.question_id, "横入り").await,
            Err(DomainError::Forbidden)
        ));
        // 主催者が返信
        let r = create_question_reply(&deps, UserId(1), ev.event_id, q.question_id, "不要です")
            .await
            .expect("reply");
        assert!(r.is_organizer);
        // 回答への返信(2 段目)は 400
        assert!(matches!(
            create_question_reply(&deps, UserId(2), ev.event_id, r.question_id, "2段目").await,
            Err(DomainError::Invalid(_))
        ));

        // 質問の削除(主催者・本人なら可、第三者は 403)
        assert!(matches!(
            delete_question(&deps, UserId(3), ev.event_id, q.question_id).await,
            Err(DomainError::Forbidden)
        ));
        delete_question(&deps, UserId(2), ev.event_id, q.question_id).await.expect("del q");

        // 中止 → 参加者へ種別 10(常にオン)通知、中止後は参加・お知らせ・質問すべて 409
        let canceled =
            cancel_event(&deps, UserId(1), ev.event_id, "台風のため").await.expect("cancel");
        assert_eq!(canceled.event_status, EventStatus::Canceled);
        assert!(matches!(
            join_event(&deps, UserId(3), ev.event_id).await,
            Err(DomainError::Conflict(_))
        ));
        assert!(matches!(
            create_announcement(&deps, UserId(1), ev.event_id, "中止後").await,
            Err(DomainError::Conflict(_))
        ));
        assert!(matches!(
            create_question(&deps, UserId(3), ev.event_id, "中止後").await,
            Err(DomainError::Conflict(_))
        ));
    }

    #[tokio::test]
    async fn sd40_管理者削除は参加者へ中止通知と主催者へ削除通知と管理者ログを残す() {
        let repos = FakeRepos::new();
        let deps = make_deps(&repos, now_t(), None);
        let ev = create_event(&deps, UserId(1), sample_create_cmd()).await.expect("create");
        join_event(&deps, UserId(2), ev.event_id).await.expect("join");

        // 範囲外の一般ユーザーは 404、範囲内の非主催者は 403
        assert!(matches!(
            delete_event(&deps, Principal::User(UserId(3)), ev.event_id).await,
            Err(DomainError::NotFound)
        ));
        assert!(matches!(
            delete_event(&deps, Principal::User(UserId(2)), ev.event_id).await,
            Err(DomainError::Forbidden)
        ));

        // 管理者による削除
        let res = delete_event(&deps, Principal::Admin(AdminId(99)), ev.event_id)
            .await
            .expect("admin delete");
        assert_eq!(res.status, "deleted");

        let st = repos.0.lock().expect("lock");
        assert!(
            st.notifications
                .iter()
                .any(|n| { n.0 == UserId(2) && n.3 == NOTIFICATION_KIND_EVENT_CANCELED && n.5 })
        );
        assert!(st.notifications.iter().any(|n| {
            n.0 == UserId(1) && n.3 == NOTIFICATION_KIND_EVENT_DELETED_BY_ADMIN && n.5
        }));
        assert_eq!(st.admin_logs, vec![(AdminId(99), AdminOperation::DeleteEvent, ev.event_id.0)]);
    }

    #[tokio::test]
    async fn sd42_前日のお知らせはシークレット未一致を拒否し翌日開催のみ冪等に通知する() {
        let repos = FakeRepos::new();
        let deps_unset = make_deps(&repos, now_t(), None);
        assert!(matches!(
            send_day_before_reminders(&deps_unset, Some("any")).await,
            Err(DomainError::Unauthorized)
        ));

        let deps = make_deps(&repos, now_t(), Some("top-secret-123"));
        assert!(matches!(
            send_day_before_reminders(&deps, Some("wrong")).await,
            Err(DomainError::Unauthorized)
        ));
        assert!(matches!(
            send_day_before_reminders(&deps, None).await,
            Err(DomainError::Unauthorized)
        ));

        // 翌日開催のイベントを作成し UserId(2) が参加
        let ev = create_event(&deps, UserId(1), sample_create_cmd()).await.expect("create");
        join_event(&deps, UserId(2), ev.event_id).await.expect("join");

        // 1 回目: 1 件通知
        let first = send_day_before_reminders(&deps, Some("top-secret-123")).await.expect("run 1");
        assert_eq!(first.target_date_jst, "2026-12-18");
        assert_eq!(first.event_count, 1);
        assert_eq!(first.notified_count, 1);

        // 2 回目: 冪等なので 0 件
        let second = send_day_before_reminders(&deps, Some("top-secret-123")).await.expect("run 2");
        assert_eq!(second.event_count, 1);
        assert_eq!(second.notified_count, 0);
    }

    #[tokio::test]
    async fn sd07_いいね共有の切り替えと参加中と人気順と範囲外404が動く() {
        let repos = FakeRepos::new();
        let deps = make_deps(&repos, now_t(), None);
        let mut cmd1 = sample_create_cmd();
        cmd1.visibility = EventVisibility::WholeCampus;
        cmd1.department_ids = vec![];
        cmd1.capacity = Some(5);
        let ev1 = create_event(&deps, UserId(1), cmd1.clone()).await.expect("ev1");

        let mut cmd2 = cmd1;
        cmd2.title = "人気イベント".into();
        cmd2.starts_at = now_t() + TimeDelta::days(3);
        cmd2.ends_at = cmd2.starts_at + TimeDelta::hours(2);
        cmd2.doors_open_at = None;
        cmd2.entry_deadline = None;
        let ev2 = create_event(&deps, UserId(1), cmd2).await.expect("ev2");

        // ev2 にいいね・共有・参加
        let l1 = toggle_like(&deps, UserId(2), ev2.event_id).await.expect("like");
        assert!(l1.liked && l1.like_count == 1);
        let s1 = toggle_share(&deps, UserId(2), ev2.event_id).await.expect("share");
        assert!(s1.shared && s1.share_count == 1);
        join_event(&deps, UserId(2), ev2.event_id).await.expect("join ev2");

        // 開催が近い順は ev1 → ev2、人気順は ev2 → ev1、参加中は ev2 のみ
        let soonest = list_events(
            &deps,
            UserId(2),
            EventFilter::default(),
            EventSort::Soonest,
            false,
            None,
            None,
        )
        .await
        .expect("soonest");
        assert_eq!(soonest.events[0].event_id, ev1.event_id);
        let popular = list_events(
            &deps,
            UserId(2),
            EventFilter::default(),
            EventSort::Popular,
            false,
            None,
            None,
        )
        .await
        .expect("popular");
        assert_eq!(popular.events[0].event_id, ev2.event_id);
        let joined = list_events(
            &deps,
            UserId(2),
            EventFilter::default(),
            EventSort::Soonest,
            true,
            None,
            None,
        )
        .await
        .expect("joined");
        assert_eq!(joined.events.len(), 1);
        assert_eq!(joined.events[0].event_id, ev2.event_id);

        // いいね・共有取り消し
        let l2 = toggle_like(&deps, UserId(2), ev2.event_id).await.expect("unlike");
        assert!(!l2.liked && l2.like_count == 0);
        let s2 = toggle_share(&deps, UserId(2), ev2.event_id).await.expect("unshare");
        assert!(!s2.shared && s2.share_count == 0);
    }

    #[tokio::test]
    async fn sd40_主催者削除は開催前未中止なら参加者へ中止通知しログを記録する() {
        let repos = FakeRepos::new();
        let deps = make_deps(&repos, now_t(), None);
        let ev = create_event(&deps, UserId(1), sample_create_cmd()).await.expect("create");
        join_event(&deps, UserId(2), ev.event_id).await.expect("join");

        let out = delete_event(&deps, Principal::User(UserId(1)), ev.event_id)
            .await
            .expect("host delete");
        assert_eq!(out.status, "deleted");

        let st = repos.0.lock().expect("lock");
        assert!(
            st.notifications
                .iter()
                .any(|n| { n.0 == UserId(2) && n.3 == NOTIFICATION_KIND_EVENT_CANCELED && n.5 })
        );
        assert!(!st.notifications.iter().any(|n| n.3 == NOTIFICATION_KIND_EVENT_DELETED_BY_ADMIN));
        assert!(st.user_logs.iter().any(|l| l.0 == UserId(1) && l.1 == UserOperation::DeleteEvent));
    }

    // ---- ガードごとのテスト(レビュー対応): ほかの条件はすべて満たした状態で、そのガードだけで断られることを見る ----

    /// エラーの種類と文言をまとめて比べるための文字列。成功なら panic。
    fn err_of<T>(res: DomainResult<T>) -> String {
        match res {
            Ok(_) => panic!("エラーになるはずが成功した"),
            Err(e) => format!("{e:?}"),
        }
    }

    fn update_cmd_from(cmd: &CreateEventCommand, title: &str) -> UpdateEventCommand {
        UpdateEventCommand {
            title: title.into(),
            organizer_display_name: None,
            cover_image_path: None,
            clear_cover_image: false,
            starts_at: cmd.starts_at,
            ends_at: cmd.ends_at,
            doors_open_at: cmd.doors_open_at,
            venue_type: cmd.venue_type,
            facility_id: cmd.facility_id,
            place: None,
            visibility: cmd.visibility,
            department_ids: cmd.department_ids.clone(),
            capacity: cmd.capacity,
            entry_deadline: cmd.entry_deadline,
            description: cmd.description.clone(),
        }
    }

    fn count_kind(repos: &FakeRepos, kind: i32) -> usize {
        repos.0.lock().expect("lock").notifications.iter().filter(|n| n.3 == kind).count()
    }

    #[tokio::test]
    async fn sd08_申込締切は定員に空きがあっても締切後の参加を断る() {
        let repos = FakeRepos::new();
        let deps = make_deps(&repos, now_t(), None);
        let mut cmd = sample_create_cmd();
        cmd.capacity = Some(10); // 定員には十分な空きがある
        let ev = create_event(&deps, UserId(1), cmd).await.expect("create");
        let deadline = ev.entry_deadline.expect("deadline");

        // 締切 1 分後: 範囲内・未中止・定員に空きありでも締切だけで 409
        let late = make_deps(&repos, deadline + TimeDelta::minutes(1), None);
        assert_eq!(
            err_of(join_event(&late, UserId(2), ev.event_id).await),
            r#"Conflict("申込締切を過ぎているため参加できません")"#
        );
        assert!(repos.0.lock().expect("lock").participations.is_empty());

        // 同じ人が締切 1 分前なら参加できる(締切以外の条件は満たしている)
        let early = make_deps(&repos, deadline - TimeDelta::minutes(1), None);
        let ok = join_event(&early, UserId(2), ev.event_id).await.expect("join before deadline");
        assert!(ok.joined && !ok.already_joined);
    }

    #[tokio::test]
    async fn sd09_範囲内の主催者以外の編集は403で何も変えない() {
        let repos = FakeRepos::new();
        let deps = make_deps(&repos, now_t(), None);
        let cmd = sample_create_cmd();
        let ev = create_event(&deps, UserId(1), cmd.clone()).await.expect("create");
        let logs_before = repos.0.lock().expect("lock").user_logs.len();

        // UserId(2) は同じ学科(範囲内)で、入力も正しい。主催者でないことだけで 403
        assert_eq!(
            err_of(
                update_event(&deps, UserId(2), ev.event_id, update_cmd_from(&cmd, "乗っ取り"))
                    .await
            ),
            "Forbidden"
        );
        {
            let st = repos.0.lock().expect("lock");
            let stored = st.events.iter().find(|e| e.id == ev.event_id).expect("event");
            assert_eq!(stored.title, "新歓交流会");
            assert_eq!(st.user_logs.len(), logs_before);
        }

        // 同じ入力で主催者なら更新できる
        let updated = update_event(&deps, UserId(1), ev.event_id, update_cmd_from(&cmd, "改題"))
            .await
            .expect("organizer edit");
        assert_eq!(updated.title, "改題");
    }

    #[tokio::test]
    async fn sd40_中止済みのイベントの削除では種別10を送らない() {
        for caller in [Principal::User(UserId(1)), Principal::Admin(AdminId(99))] {
            let repos = FakeRepos::new();
            let deps = make_deps(&repos, now_t(), None);
            let ev = create_event(&deps, UserId(1), sample_create_cmd()).await.expect("create");
            join_event(&deps, UserId(2), ev.event_id).await.expect("join");
            cancel_event(&deps, UserId(1), ev.event_id, "雨天").await.expect("cancel");
            // 中止そのものの種別 10 が 1 件
            assert_eq!(count_kind(&repos, NOTIFICATION_KIND_EVENT_CANCELED), 1);

            // 開催前・参加者ありで、中止済みであることだけが違う → 削除で種別 10 は増えない
            delete_event(&deps, caller, ev.event_id).await.expect("delete");
            assert_eq!(count_kind(&repos, NOTIFICATION_KIND_EVENT_CANCELED), 1);
        }
    }

    #[tokio::test]
    async fn sd40_開始後のイベントの削除では種別10を送らない() {
        for caller in [Principal::User(UserId(1)), Principal::Admin(AdminId(99))] {
            let repos = FakeRepos::new();
            let deps = make_deps(&repos, now_t(), None);
            let ev = create_event(&deps, UserId(1), sample_create_cmd()).await.expect("create");
            join_event(&deps, UserId(2), ev.event_id).await.expect("join");

            // 未中止・参加者ありで、開始を過ぎていることだけが違う → 種別 10 は 0 件
            let after_start = make_deps(&repos, ev.starts_at + TimeDelta::minutes(1), None);
            delete_event(&after_start, caller, ev.event_id).await.expect("delete");
            assert_eq!(count_kind(&repos, NOTIFICATION_KIND_EVENT_CANCELED), 0);
        }
    }

    #[tokio::test]
    async fn sd08_中止の前後で中止返信取消編集をガードごとに文言まで断る() {
        let repos = FakeRepos::new();
        let deps = make_deps(&repos, now_t(), None);
        let mut cmd = sample_create_cmd();
        cmd.capacity = Some(10);
        let ev = create_event(&deps, UserId(1), cmd.clone()).await.expect("create");
        join_event(&deps, UserId(2), ev.event_id).await.expect("join");
        let q = create_question(&deps, UserId(2), ev.event_id, "持ち物は？").await.expect("q");

        // 主催者以外の中止: 範囲内・未中止・開始前で、主催者でないことだけで 403
        assert_eq!(
            err_of(cancel_event(&deps, UserId(2), ev.event_id, "勝手に").await),
            "Forbidden"
        );
        assert_eq!(repos.0.lock().expect("lock").events[0].status, EventStatus::Scheduled);

        cancel_event(&deps, UserId(1), ev.event_id, "台風のため").await.expect("cancel");
        let questions_before = repos.0.lock().expect("lock").questions.len();

        // 中止後の返信: 主催者が自分のイベントの 1 段目の質問へ返す(ほかは満たす)
        assert_eq!(
            err_of(
                create_question_reply(&deps, UserId(1), ev.event_id, q.question_id, "不要です")
                    .await
            ),
            r#"Conflict("中止したイベントには返信できません")"#
        );
        // 質問者からの返信も同じ
        assert_eq!(
            err_of(
                create_question_reply(&deps, UserId(2), ev.event_id, q.question_id, "追記").await
            ),
            r#"Conflict("中止したイベントには返信できません")"#
        );
        assert_eq!(repos.0.lock().expect("lock").questions.len(), questions_before);

        // 中止後の参加取消: 参加中の本人でも 409、参加は残る
        assert_eq!(
            err_of(cancel_participation(&deps, UserId(2), ev.event_id).await),
            r#"Conflict("中止したイベントの参加は取り消せません")"#
        );
        assert_eq!(
            repos.0.lock().expect("lock").participations.get(&(UserId(2), ev.event_id)),
            Some(&EventParticipationStatus::Participating)
        );

        // 中止後の編集: 主催者・正しい入力でも 409、題名は変わらない
        assert_eq!(
            err_of(
                update_event(&deps, UserId(1), ev.event_id, update_cmd_from(&cmd, "改題")).await
            ),
            r#"Conflict("中止したイベントは編集できません")"#
        );
        assert_eq!(repos.0.lock().expect("lock").events[0].title, "新歓交流会");

        // 二重の中止: 主催者・開始前でも 409、種別 10 は増えない
        let kind10 = count_kind(&repos, NOTIFICATION_KIND_EVENT_CANCELED);
        assert_eq!(
            err_of(cancel_event(&deps, UserId(1), ev.event_id, "再度").await),
            r#"Conflict("このイベントはすでに中止しています")"#
        );
        assert_eq!(count_kind(&repos, NOTIFICATION_KIND_EVENT_CANCELED), kind10);
    }

    #[tokio::test]
    async fn sd08_開始後の中止は主催者でも断る() {
        let repos = FakeRepos::new();
        let deps = make_deps(&repos, now_t(), None);
        let ev = create_event(&deps, UserId(1), sample_create_cmd()).await.expect("create");
        let after_start = make_deps(&repos, ev.starts_at + TimeDelta::minutes(1), None);
        assert_eq!(
            err_of(cancel_event(&after_start, UserId(1), ev.event_id, "遅すぎ").await),
            r#"Conflict("開始日時を過ぎたイベントは中止できません")"#
        );
        assert_eq!(repos.0.lock().expect("lock").events[0].status, EventStatus::Scheduled);
    }

    #[tokio::test]
    async fn sd08_定員到達の通知は最後の1人が参加したときだけ主催者へ送る() {
        let repos = FakeRepos::new();
        let deps = make_deps(&repos, now_t(), None);
        let mut cmd = sample_create_cmd();
        cmd.capacity = Some(2);
        let ev = create_event(&deps, UserId(1), cmd).await.expect("create");
        let full_count = |repos: &FakeRepos| {
            repos
                .0
                .lock()
                .expect("lock")
                .notifications
                .iter()
                .filter(|n| {
                    n.0 == UserId(1)
                        && n.3 == NOTIFICATION_KIND_EVENT_PARTICIPATION
                        && n.4.starts_with("イベントが定員に達しました")
                })
                .count()
        };

        // 1 人目(残り 1): 参加の通知だけで、定員到達は出ない
        join_event(&deps, UserId(2), ev.event_id).await.expect("join 2");
        assert_eq!(full_count(&repos), 0);
        // 2 人目で定員に達する → 定員到達を 1 件
        join_event(&deps, UserId(4), ev.event_id).await.expect("join 4");
        assert_eq!(full_count(&repos), 1);
    }

    #[tokio::test]
    async fn sd19_自分のイベント一覧は主催と参加中を日付順で返し削除と開催日過ぎの中止を除く() {
        let repos = FakeRepos::new();
        let deps = make_deps(&repos, now_t(), None);

        // User 1 が主催するイベント(2 日後)
        let mut cmd_org = sample_create_cmd();
        cmd_org.title = "自分の主催イベント".into();
        cmd_org.starts_at = now_t() + TimeDelta::days(2);
        cmd_org.ends_at = cmd_org.starts_at + TimeDelta::hours(2);
        cmd_org.doors_open_at = None;
        cmd_org.entry_deadline = None;
        let ev_org = create_event(&deps, UserId(1), cmd_org).await.expect("org");

        // User 2 が主催し、User 1 が参加するイベント(1 日後 → 先に並ぶ)
        let mut cmd_join = sample_create_cmd();
        cmd_join.title = "参加するイベント".into();
        cmd_join.starts_at = now_t() + TimeDelta::days(1);
        cmd_join.ends_at = cmd_join.starts_at + TimeDelta::hours(2);
        cmd_join.doors_open_at = None;
        cmd_join.entry_deadline = None;
        let ev_join = create_event(&deps, UserId(2), cmd_join).await.expect("joinable");
        join_event(&deps, UserId(1), ev_join.event_id).await.expect("join");

        // User 2 が主催し、User 1 は参加していないイベント → 出ない
        let mut cmd_other = sample_create_cmd();
        cmd_other.title = "無関係イベント".into();
        create_event(&deps, UserId(2), cmd_other).await.expect("other");

        // User 1 が主催して中止したイベント(今日開催) → 開催日が終わるまでは残る
        let mut cmd_canceled = sample_create_cmd();
        cmd_canceled.title = "中止した今日イベント".into();
        cmd_canceled.starts_at = now_t() + TimeDelta::hours(3);
        cmd_canceled.ends_at = cmd_canceled.starts_at + TimeDelta::hours(1);
        cmd_canceled.doors_open_at = None;
        cmd_canceled.entry_deadline = None;
        let ev_canceled = create_event(&deps, UserId(1), cmd_canceled).await.expect("canceled");
        cancel_event(&deps, UserId(1), ev_canceled.event_id, "雨天中止").await.expect("cancel");

        let out = list_own_events(&deps, UserId(1), None, None).await.expect("list own");
        let ids: Vec<EventId> = out.events.iter().map(|e| e.event_id).collect();
        assert_eq!(ids, vec![ev_canceled.event_id, ev_join.event_id, ev_org.event_id]);
        assert!(out.events[0].is_organizer);
        assert_eq!(out.events[0].event_status, EventStatus::Canceled);
        assert!(!out.events[1].is_organizer);
        assert!(out.events[2].is_organizer);

        // 翌日になると中止イベントは消える
        let next_day_deps = make_deps(&repos, now_t() + TimeDelta::days(1), None);
        let out_next =
            list_own_events(&next_day_deps, UserId(1), None, None).await.expect("list next day");
        let ids_next: Vec<EventId> = out_next.events.iter().map(|e| e.event_id).collect();
        assert_eq!(ids_next, vec![ev_join.event_id, ev_org.event_id]);
    }

    #[tokio::test]
    async fn sd22_他ユーザーのイベント一覧は公開範囲内のみ返し存在しないや停止ユーザーは404にする()
    {
        let repos = FakeRepos::new();
        let deps = make_deps(&repos, now_t(), None);

        // User 1(学科1)が学内全体のイベントと学科1限定イベントを作成
        let mut cmd_public = sample_create_cmd();
        cmd_public.title = "全体公開イベント".into();
        cmd_public.visibility = EventVisibility::WholeCampus;
        cmd_public.department_ids = vec![];
        let ev_public = create_event(&deps, UserId(1), cmd_public).await.expect("public");

        let mut cmd_dept1 = sample_create_cmd();
        cmd_dept1.title = "学科1限定イベント".into();
        cmd_dept1.visibility = EventVisibility::SelectedDepartments;
        cmd_dept1.department_ids = vec![DepartmentId(1)];
        let ev_dept1 = create_event(&deps, UserId(1), cmd_dept1).await.expect("dept1");

        // User 3(学科2)から User 1 を見ると、学科1限定イベントは見えない
        let out_dept2 =
            list_user_events(&deps, UserId(3), UserId(1), None, None).await.expect("dept2 view");
        assert_eq!(
            out_dept2.events.iter().map(|e| e.event_id).collect::<Vec<_>>(),
            vec![ev_public.event_id]
        );

        // User 2(学科1)と User 4(教職員)からは両方見える
        let out_dept1 =
            list_user_events(&deps, UserId(2), UserId(1), None, None).await.expect("dept1 view");
        assert_eq!(
            out_dept1.events.iter().map(|e| e.event_id).collect::<Vec<_>>(),
            vec![ev_public.event_id, ev_dept1.event_id]
        );
        let out_staff =
            list_user_events(&deps, UserId(4), UserId(1), None, None).await.expect("staff view");
        assert_eq!(
            out_staff.events.iter().map(|e| e.event_id).collect::<Vec<_>>(),
            vec![ev_public.event_id, ev_dept1.event_id]
        );

        // 存在しないユーザー・停止/削除済みユーザーは 404
        assert_eq!(
            err_of(list_user_events(&deps, UserId(2), UserId(999), None, None).await),
            "NotFound"
        );
        repos.0.lock().expect("lock").inactive_users.insert(UserId(1));
        assert_eq!(
            err_of(list_user_events(&deps, UserId(2), UserId(1), None, None).await),
            "NotFound"
        );
    }

    #[tokio::test]
    async fn sd19_sd22_不正なlimit_offsetは400かつ署名1件失敗で一覧全体を落とさない() {
        let repos = FakeRepos::new();
        let deps = make_deps(&repos, now_t(), None);
        assert!(matches!(
            list_own_events(&deps, UserId(1), Some(0), None).await,
            Err(DomainError::Invalid(_))
        ));
        assert!(matches!(
            list_user_events(&deps, UserId(2), UserId(1), None, Some(-1)).await,
            Err(DomainError::Invalid(_))
        ));

        // 1 件のカバー画像署名が壊れていても、一覧全体は 200 で返る(ADR-0069)
        let broken_path = "events/1/broken.jpg";
        repos.0.lock().expect("lock").stored_media.insert(
            broken_path.into(),
            StoredObjectInfo { content_type: Some("image/jpeg".into()), size_bytes: 100 },
        );
        let mut cmd = sample_create_cmd();
        cmd.cover_image_path = Some(broken_path.into());
        let ev = create_event(&deps, UserId(1), cmd).await.expect("with cover");
        repos.0.lock().expect("lock").broken_sign_paths.insert(broken_path.into());

        let out =
            list_own_events(&deps, UserId(1), None, None).await.expect("survives broken sign");
        assert_eq!(out.events.len(), 1);
        assert_eq!(out.events[0].event_id, ev.event_id);
        assert!(out.events[0].cover_image_url.is_none());
    }

    #[tokio::test]
    async fn sd10_イベント件数は公開範囲と中止期限と参加中条件と絞り込みを反映して数える() {
        let repos = FakeRepos::new();
        let deps = make_deps(&repos, now_t(), None);

        // User 1(学科1)が全体イベントと学科1限定イベントを作成
        let mut pub_cmd = sample_create_cmd();
        pub_cmd.visibility = EventVisibility::WholeCampus;
        pub_cmd.department_ids = vec![];
        let ev_public = create_event(&deps, UserId(1), pub_cmd).await.expect("pub");
        let mut dept1_cmd = sample_create_cmd();
        dept1_cmd.title = "学科1限定".into();
        let _ev_dept1 = create_event(&deps, UserId(1), dept1_cmd).await.expect("dept1");

        // User 3(学科2)には全体イベント 1 件だけが見える
        let c_u3 = count_events(&deps, UserId(3), EventFilter::default(), false).await.expect("u3");
        assert_eq!(c_u3.count, 1);
        // User 1(主催者)・User 2(学科1)・User 4(教職員)には 2 件とも見える
        let c_u1 = count_events(&deps, UserId(1), EventFilter::default(), false).await.expect("u1");
        assert_eq!(c_u1.count, 2);
        let c_u2 = count_events(&deps, UserId(2), EventFilter::default(), false).await.expect("u2");
        assert_eq!(c_u2.count, 2);
        let c_staff =
            count_events(&deps, UserId(4), EventFilter::default(), false).await.expect("staff");
        assert_eq!(c_staff.count, 2);

        // 参加中フィルタ: User 3 が参加する前は 0、参加後は 1
        let c_part_before =
            count_events(&deps, UserId(3), EventFilter::default(), true).await.expect("part 0");
        assert_eq!(c_part_before.count, 0);
        join_event(&deps, UserId(3), ev_public.event_id).await.expect("join");
        let c_part_after =
            count_events(&deps, UserId(3), EventFilter::default(), true).await.expect("part 1");
        assert_eq!(c_part_after.count, 1);

        // 主催者学科フィルタ(学科1=1件、学科2=0件)
        let f_dept1 = EventFilter::normalized(None, Some(1), None).expect("f1");
        let f_dept2 = EventFilter::normalized(None, Some(2), None).expect("f2");
        assert_eq!(count_events(&deps, UserId(3), f_dept1, false).await.expect("d1").count, 1);
        assert_eq!(count_events(&deps, UserId(3), f_dept2, false).await.expect("d2").count, 0);
    }

    #[tokio::test]
    async fn sd07_sd08_events配下以外のカバー画像値はそのまま返さずnoneにする() {
        let repos = FakeRepos::new();
        let deps = make_deps(&repos, now_t(), None);
        let ev = create_event(&deps, UserId(1), sample_create_cmd()).await.expect("create");
        // 古い行や不正な値(外部 URL)が DB に入っていた場合を想定
        if let Some(stored) =
            repos.0.lock().expect("lock").events.iter_mut().find(|e| e.id == ev.event_id)
        {
            stored.cover_image_path = Some("https://example.com/external-cover.png".into());
        }

        let listed = list_events(
            &deps,
            UserId(1),
            EventFilter::default(),
            EventSort::Soonest,
            false,
            None,
            None,
        )
        .await
        .expect("list ok");
        assert_eq!(listed.events.len(), 1);
        assert_eq!(listed.events[0].cover_image_url, None);

        let detail = get_event_detail(&deps, UserId(1), ev.event_id).await.expect("detail ok");
        assert_eq!(detail.cover_image_url, None);
    }
}
