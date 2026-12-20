//! DM一覧画面ctl(sd17)と DMトーク画面ctl(sd18)。
//! - `list_rooms`: sd17-2〜9(ルーム一覧・未読件数・未読有無)
//! - `open_room`: sd18-1〜5(相手ユーザーとのルームを開く/初めての相手なら作成)
//! - `list_messages`: sd18-2・6〜12(メッセージ取得・相手の未読を既読化・差分ポーリング: ADR-0092)
//! - `issue_upload_urls`: sd18-16〜18(写真・動画の一時アップロード URL 発行: ADR-0069)
//! - `send_message`: sd18-20〜31(本文・添付 `stat` 検証・操作ログ 45 も含めたトランザクション登録: ADR-0086)
use std::sync::Arc;

use crate::domain::auto_login_token::TokenGenerator;
use crate::domain::clock::Clock;
use crate::domain::dm::{
    DEFAULT_DM_MESSAGES_LIMIT, DirectMessageId, DirectMessageRepo, DirectMessageRoomId,
    DirectMessageRoomRepo, DmMediaItem, DmMessageCursor, DmMessageItem, DmMessagesOutcome,
    DmRoomListOutcome, MAX_DM_MESSAGES_LIMIT, NewDmMedia, OpenDmRoomOutcome, RoomMembers,
    StoredDmMessage, validate_dm_body,
};
use crate::domain::error::{DomainError, DomainResult};
use crate::domain::media::{
    IssuedUploadUrl, MediaKind, MediaStorage, UploadFileSpec, is_profile_storage_path,
    validate_dm_media_paths, validate_stored_object, validate_upload_request,
};
use crate::domain::user::UserId;

/// DM(sd17・sd18)の依存まとめ(ADR-0085)。
#[derive(Clone)]
pub struct DmDeps {
    pub rooms: Arc<dyn DirectMessageRoomRepo>,
    pub messages: Arc<dyn DirectMessageRepo>,
    pub media_storage: Arc<dyn MediaStorage>,
    pub token_generator: Arc<dyn TokenGenerator>,
    pub clock: Arc<dyn Clock>,
}

/// sd18-20: DM 送信の入力。
#[derive(Debug, Clone)]
pub struct SendDmCommand {
    pub body: Option<String>,
    pub media: Option<NewDmMedia>,
}

/// sd17-2〜9: 自分のダイレクトメッセージルーム一覧と各ルームの未読件数を取得する。
pub async fn list_rooms(deps: &DmDeps, user_id: UserId) -> DomainResult<DmRoomListOutcome> {
    let mut rooms = deps.rooms.list_rooms_for_user(user_id).await?;
    sign_room_partner_icons(deps, &mut rooms).await;
    let has_unread_dm = rooms.iter().any(|r| r.unread_count > 0);
    Ok(DmRoomListOutcome { rooms, has_unread_dm })
}

/// sd18-1〜5: 相手ユーザー ID を指定してルームを開く(初めての相手なら作成する)。
pub async fn open_room(
    deps: &DmDeps,
    user_id: UserId,
    partner_user_id: UserId,
) -> DomainResult<OpenDmRoomOutcome> {
    // 自分自身とのルームは作れない(400)
    let members = RoomMembers::new(user_id, partner_user_id)?;

    // すでにルームがあれば、相手が後から退会・停止していても過去履歴の閲覧用に返す
    if let Some(mut existing) = deps.rooms.find_room_by_members(members, user_id).await? {
        sign_partner_icon(deps, &mut existing.partner).await;
        return Ok(OpenDmRoomOutcome {
            room_id: existing.room_id,
            partner: existing.partner,
            created: false,
        });
    }

    // 初めての相手: 存在しない・退会済み・利用停止中なら 404(仮仕様 #149)
    let partner =
        deps.rooms.find_partner_profile(partner_user_id).await?.ok_or(DomainError::NotFound)?;
    if !partner.can_send {
        return Err(DomainError::NotFound);
    }

    // sd18-3〜5: ダイレクトメッセージルームを作成する
    let now = deps.clock.now();
    let (mut access, created) = deps.rooms.create_room(members, user_id, now).await?;
    sign_partner_icon(deps, &mut access.partner).await;
    Ok(OpenDmRoomOutcome { room_id: access.room_id, partner: access.partner, created })
}

/// sd18-2・6〜12: ルーム内のメッセージ一覧を取得し、初期取得・新着ポーリング時は相手の未読を既読にする。
/// - `before_id` 指定時はさらに古いメッセージをさかのぼって取得する(ADR-0100)。既読更新と相手アイコン再署名は行わない。
/// - `after_id` と `before_id` の同時指定は 400。ルームの 2 人のメンバー以外は 404 を返す。
pub async fn list_messages(
    deps: &DmDeps,
    viewer_id: UserId,
    room_id: DirectMessageRoomId,
    after_id: Option<i64>,
    before_id: Option<i64>,
    limit: Option<i64>,
) -> DomainResult<DmMessagesOutcome> {
    let cursor = match (after_id, before_id) {
        (Some(_), Some(_)) => {
            return Err(DomainError::Invalid("after_id と before_id は同時に指定できない".into()));
        }
        (Some(v), None) if v < 0 => {
            return Err(DomainError::Invalid("after_id は 0 以上にする".into()));
        }
        (None, Some(v)) if v <= 0 => {
            return Err(DomainError::Invalid("before_id は 1 以上にする".into()));
        }
        (Some(v), None) => DmMessageCursor::After(DirectMessageId(v)),
        (None, Some(v)) => DmMessageCursor::Before(DirectMessageId(v)),
        (None, None) => DmMessageCursor::Latest,
    };
    let limit = match limit {
        None => DEFAULT_DM_MESSAGES_LIMIT,
        Some(v) if v <= 0 => {
            return Err(DomainError::Invalid("limit は 1 以上にする".into()));
        }
        Some(v) => v.min(MAX_DM_MESSAGES_LIMIT),
    };

    // ルームのメンバー外または不存在は 404
    let mut access =
        deps.rooms.find_room_for_member(room_id, viewer_id).await?.ok_or(DomainError::NotFound)?;

    // sd18-6〜8: ダイレクトメッセージを取得する
    let mut page = deps.messages.list_messages(room_id, cursor, limit).await?;

    // sd18-9〜11: 初期取得と新着ポーリング時のみ相手の未読メッセージを既読にする(ADR-0100: before_id では既読化しない)
    if !matches!(cursor, DmMessageCursor::Before(_)) {
        deps.messages.mark_partner_messages_read(room_id, viewer_id).await?;
        for msg in &mut page.messages {
            if msg.sender_id != viewer_id {
                msg.is_read = true;
            }
        }
    }

    // 差分ポーリング(after_id)と過去取得(before_id)では相手アイコンを再署名しない(アプリが前の iconUrl を保つ: ADR-0100)。
    // 退会済み・利用停止中の相手も署名せず None にする(product-specs/投稿とDM.md)。
    let partner_icon_slot = if !matches!(cursor, DmMessageCursor::Latest)
        || should_hide_partner_icon(&access.partner)
    {
        access.partner.icon_url = None;
        None
    } else {
        Some(&mut access.partner.icon_url)
    };

    let messages =
        sign_messages_and_partner_icon(deps, viewer_id, page.messages, partner_icon_slot).await;
    Ok(DmMessagesOutcome {
        room_id: access.room_id,
        partner: access.partner,
        messages,
        has_more: page.has_more,
    })
}

/// sd18-16〜18: DM 添付の写真・動画の一時アップロード URL を発行する(ADR-0016・ADR-0069)。
pub async fn issue_upload_urls(
    deps: &DmDeps,
    user_id: UserId,
    file_kind: MediaKind,
    files: &[UploadFileSpec],
) -> DomainResult<Vec<IssuedUploadUrl>> {
    // sd18-17: 種類・件数・容量を確認する
    let extensions = validate_upload_request(file_kind, files)?;
    let max_bytes = file_kind.max_bytes();
    let mut issued = Vec::with_capacity(files.len());
    for (file, ext) in files.iter().zip(extensions) {
        let rand = deps.token_generator.generate()?;
        let key_token: String = rand.as_str().chars().take(32).collect();
        let storage_path = format!("dm/{}/{}.{}", user_id.0, key_token, ext);
        // sd18-18: 一時アップロード URL を発行する
        let url = deps
            .media_storage
            .issue_upload_url(&storage_path, file.content_type.trim(), max_bytes)
            .await?;
        issued.push(url);
    }
    Ok(issued)
}

/// sd18-20〜31: メッセージ(本文・写真/動画)を送信し、ユーザー操作ログ(45)を記録する。
/// DM は通知欄に出さず `notifications` にも登録しない(product-specs/通知.md・ADR-0018)。
pub async fn send_message(
    deps: &DmDeps,
    sender_id: UserId,
    room_id: DirectMessageRoomId,
    cmd: SendDmCommand,
) -> DomainResult<DmMessageItem> {
    // ルームのメンバー外または不存在は 404
    let access =
        deps.rooms.find_room_for_member(room_id, sender_id).await?.ok_or(DomainError::NotFound)?;

    // 相手が退会済み・利用停止中なら送信を断る(仮仕様 #149: product-specs/投稿とDM.md)
    if !access.partner.can_send {
        return Err(DomainError::Invalid("この相手にはメッセージを送信できない".into()));
    }

    let body = validate_dm_body(cmd.body.as_deref())?;
    let media = match cmd.media {
        Some(m) => {
            let paths = validate_dm_media_paths(sender_id, m.file_kind, &m.storage_paths)?;
            // ADR-0069・product-specs/投稿とDM.md: 置かれたファイルの存在・容量・形式を確かめる
            for path in &paths {
                let info = deps.media_storage.stat(path).await?.ok_or_else(|| {
                    DomainError::Invalid(format!("添付ファイルがアップロードされていない: {path}"))
                })?;
                validate_stored_object(m.file_kind, path, &info)?;
            }
            Some(NewDmMedia { file_kind: m.file_kind, storage_paths: paths })
        }
        None => None,
    };

    // sd18-31: メッセージも画像・動画もない場合は断る
    if body.is_none() && media.is_none() {
        return Err(DomainError::Invalid(
            "メッセージ本文か写真・動画のどちらかを入力してください".into(),
        ));
    }

    let now = deps.clock.now();
    // sd18-21〜29: メッセージ・添付ファイルの登録、ルームの最終日時の更新、ユーザー操作ログ(45)を
    // 1 トランザクションで行う(ADR-0086 形 1。図の sd18-27 は非同期の矢印だが、送信とログがずれないようにまとめる)
    let stored = deps
        .messages
        .create_message(room_id, sender_id, body.as_deref(), media.as_ref(), now)
        .await?;

    sign_messages_and_partner_icon(deps, sender_id, vec![stored], None)
        .await
        .pop()
        .ok_or_else(|| DomainError::Internal("署名したメッセージが空".into()))
}

/// 退会済み・利用停止中(送信できない相手)のアイコンは署名せず隠す(product-specs/投稿とDM.md)。
fn should_hide_partner_icon(partner: &crate::domain::dm::DmPartner) -> bool {
    partner.is_deleted || !partner.can_send
}

/// DM 一覧の相手アイコン(`profiles/...`)を 1 回の一括署名で URL に変換する(ADR-0069)。
/// 退会済み・利用停止中の相手は署名せず `None` にする。
/// 1 件の署名失敗で一覧全体を 500 にせず、そのアイコンだけ `None` にする。
async fn sign_room_partner_icons(deps: &DmDeps, rooms: &mut [crate::domain::dm::DmRoomSummary]) {
    let mut paths = Vec::new();
    let mut indices = Vec::new();
    for (idx, room) in rooms.iter_mut().enumerate() {
        if should_hide_partner_icon(&room.partner) {
            room.partner.icon_url = None;
            continue;
        }
        if let Some(icon) = room.partner.icon_url.as_deref()
            && is_profile_storage_path(icon)
        {
            indices.push(idx);
            paths.push(icon.to_string());
        } else {
            room.partner.icon_url = None;
        }
    }
    if paths.is_empty() {
        return;
    }
    let signed = match deps.media_storage.issue_download_urls(&paths).await {
        Ok(urls) if urls.len() == paths.len() => urls,
        _ => vec![None; paths.len()],
    };
    for (idx, url_opt) in indices.into_iter().zip(signed) {
        rooms[idx].partner.icon_url = url_opt;
    }
}

/// 相手 1 人分のプロフィールアイコン(`profiles/...`)を署名付き閲覧 URL に変換する。
/// 退会済み・利用停止中の相手は署名せず `None` にする(product-specs/投稿とDM.md)。
async fn sign_partner_icon(deps: &DmDeps, partner: &mut crate::domain::dm::DmPartner) {
    if should_hide_partner_icon(partner) {
        partner.icon_url = None;
        return;
    }
    let Some(raw) = partner.icon_url.as_deref() else {
        return;
    };
    if !is_profile_storage_path(raw) {
        partner.icon_url = None;
        return;
    }
    let resolved = deps
        .media_storage
        .issue_download_urls(&[raw.to_string()])
        .await
        .ok()
        .and_then(|mut v| v.pop())
        .flatten();
    partner.icon_url = resolved;
}

/// DM 一覧の添付と相手アイコン(`profiles/...`)を 1 回の一括署名で閲覧 URL に変換する(ADR-0069)。
/// 1 件または全体の署名失敗でトーク全体を 500 にせず、失敗した添付は外しアイコンは `None` で返す。
async fn sign_messages_and_partner_icon(
    deps: &DmDeps,
    viewer_id: UserId,
    stored_list: Vec<StoredDmMessage>,
    partner_icon_url: Option<&mut Option<String>>,
) -> Vec<DmMessageItem> {
    let mut paths: Vec<String> =
        stored_list.iter().flat_map(|m| m.media.iter().map(|f| f.storage_path.clone())).collect();
    let sign_partner =
        partner_icon_url.as_deref().and_then(Option::as_deref).is_some_and(is_profile_storage_path);
    if sign_partner && let Some(Some(raw)) = partner_icon_url.as_deref() {
        paths.push(raw.clone());
    }
    let urls = if paths.is_empty() {
        Vec::new()
    } else {
        match deps.media_storage.issue_download_urls(&paths).await {
            Ok(urls) if urls.len() == paths.len() => urls,
            _ => vec![None; paths.len()],
        }
    };
    let mut urls = urls.into_iter();
    let mut out = Vec::with_capacity(stored_list.len());
    for stored in stored_list {
        let mut media = Vec::with_capacity(stored.media.len());
        for item in &stored.media {
            if let Some(url) = urls.next().flatten() {
                media.push(DmMediaItem {
                    sort_order: item.sort_order,
                    file_kind: item.file_kind,
                    url,
                });
            }
        }
        out.push(stored.into_item(viewer_id, media));
    }
    if let Some(slot) = partner_icon_url {
        *slot = if sign_partner { urls.next().flatten() } else { None };
    }
    out
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use async_trait::async_trait;
    use chrono::{DateTime, TimeZone, Utc};

    use super::*;
    use crate::domain::auto_login_token::RawToken;
    use crate::domain::dm::{
        DmMessageCursor, DmPartner, DmRoomAccess, DmRoomSummary, StoredDmMedia,
        StoredDmMessagesPage, dm_send_log_detail,
    };
    use crate::domain::media::{MAX_PHOTO_BYTES, StoredObjectInfo, UPLOAD_URL_TTL_SECS};
    use crate::domain::user::UserType;
    use crate::domain::user_operation_log::UserOperation;

    fn utc(y: i32, m: u32, d: u32, h: u32, min: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(y, m, d, h, min, 0).single().expect("valid utc")
    }

    struct FixedClock(DateTime<Utc>);
    impl Clock for FixedClock {
        fn now(&self) -> DateTime<Utc> {
            self.0
        }
    }

    struct SeqTokenGen(Mutex<u64>);
    impl TokenGenerator for SeqTokenGen {
        fn generate(&self) -> DomainResult<RawToken> {
            let mut n = self.0.lock().expect("lock");
            *n += 1;
            RawToken::new(format!("{:064x}", *n))
        }
    }

    type LoggedOps = Arc<Mutex<Vec<(UserId, UserOperation, Option<String>)>>>;

    struct FakeMediaStorage {
        objects: HashMap<String, StoredObjectInfo>,
        missing_sign: Vec<String>,
        fail_download: bool,
        signed_calls: Mutex<Vec<Vec<String>>>,
    }

    impl FakeMediaStorage {
        fn new(objects: HashMap<String, StoredObjectInfo>, missing_sign: Vec<String>) -> Self {
            Self {
                objects,
                missing_sign,
                fail_download: false,
                signed_calls: Mutex::new(Vec::new()),
            }
        }
    }

    #[async_trait]
    impl MediaStorage for FakeMediaStorage {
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
                expires_in_secs: UPLOAD_URL_TTL_SECS,
            })
        }

        async fn issue_download_urls(
            &self,
            storage_paths: &[String],
        ) -> DomainResult<Vec<Option<String>>> {
            self.signed_calls.lock().expect("lock").push(storage_paths.to_vec());
            if self.fail_download {
                return Err(DomainError::Internal("storage unavailable".into()));
            }
            Ok(storage_paths
                .iter()
                .map(|p| {
                    if self.missing_sign.contains(p) {
                        None
                    } else {
                        Some(format!("https://signed.example/{p}"))
                    }
                })
                .collect())
        }

        async fn stat(&self, storage_path: &str) -> DomainResult<Option<StoredObjectInfo>> {
            Ok(self.objects.get(storage_path).cloned())
        }
    }

    #[derive(Clone)]
    struct FakeRoom {
        room_id: DirectMessageRoomId,
        members: RoomMembers,
        last_message_at: Option<DateTime<Utc>>,
    }

    struct FakeRoomRepo {
        partners: HashMap<UserId, DmPartner>,
        rooms: Mutex<Vec<FakeRoom>>,
        messages: Arc<Mutex<Vec<StoredDmMessage>>>,
    }

    impl FakeRoomRepo {
        fn access(&self, room: &FakeRoom, viewer_id: UserId) -> Option<DmRoomAccess> {
            let pid = room.members.partner_of(viewer_id)?;
            let partner = self.partners.get(&pid)?.clone();
            Some(DmRoomAccess { room_id: room.room_id, members: room.members, partner })
        }
    }

    #[async_trait]
    impl DirectMessageRoomRepo for FakeRoomRepo {
        async fn list_rooms_for_user(&self, user_id: UserId) -> DomainResult<Vec<DmRoomSummary>> {
            let rooms = self.rooms.lock().expect("lock").clone();
            let msgs = self.messages.lock().expect("lock").clone();
            let mut out = Vec::new();
            for room in rooms {
                let Some(access) = self.access(&room, user_id) else { continue };
                let room_msgs: Vec<_> =
                    msgs.iter().filter(|m| m.room_id == room.room_id).cloned().collect();
                let unread_count =
                    room_msgs.iter().filter(|m| m.sender_id != user_id && !m.is_read).count()
                        as i64;
                // 本物と同じく、メッセージが 1 件も無い部屋は出さない
                let Some(last) = room_msgs.last() else { continue };
                let last = Some(last);
                out.push(DmRoomSummary {
                    room_id: room.room_id,
                    partner: access.partner,
                    last_message_body: last.and_then(|m| m.body.clone()),
                    last_message_media_kind: last
                        .and_then(|m| m.media.first().map(|f| f.file_kind)),
                    last_message_at: last.map(|m| m.sent_at).or(room.last_message_at),
                    last_message_sender_id: last.map(|m| m.sender_id),
                    unread_count,
                });
            }
            out.sort_by_key(|a| std::cmp::Reverse(a.last_message_at));
            Ok(out)
        }

        async fn find_room_for_member(
            &self,
            room_id: DirectMessageRoomId,
            viewer_id: UserId,
        ) -> DomainResult<Option<DmRoomAccess>> {
            let rooms = self.rooms.lock().expect("lock");
            Ok(rooms
                .iter()
                .find(|r| r.room_id == room_id && r.members.contains(viewer_id))
                .and_then(|r| self.access(r, viewer_id)))
        }

        async fn find_room_by_members(
            &self,
            members: RoomMembers,
            viewer_id: UserId,
        ) -> DomainResult<Option<DmRoomAccess>> {
            let rooms = self.rooms.lock().expect("lock");
            Ok(rooms.iter().find(|r| r.members == members).and_then(|r| self.access(r, viewer_id)))
        }

        async fn find_partner_profile(
            &self,
            partner_id: UserId,
        ) -> DomainResult<Option<DmPartner>> {
            Ok(self.partners.get(&partner_id).cloned())
        }

        async fn create_room(
            &self,
            members: RoomMembers,
            viewer_id: UserId,
            _created_at: DateTime<Utc>,
        ) -> DomainResult<(DmRoomAccess, bool)> {
            let mut rooms = self.rooms.lock().expect("lock");
            if let Some(existing) = rooms.iter().find(|r| r.members == members) {
                let acc = self.access(existing, viewer_id).ok_or(DomainError::NotFound)?;
                return Ok((acc, false));
            }
            let next_id = DirectMessageRoomId((rooms.len() as i64) + 1);
            let room = FakeRoom { room_id: next_id, members, last_message_at: None };
            let acc = self.access(&room, viewer_id).ok_or(DomainError::NotFound)?;
            rooms.push(room);
            Ok((acc, true))
        }
    }

    struct FakeMessageRepo {
        messages: Arc<Mutex<Vec<StoredDmMessage>>>,
        /// 本物はメッセージと同じトランザクションでユーザー操作ログ(45)を書く(ADR-0086)
        logs: LoggedOps,
    }

    #[async_trait]
    impl DirectMessageRepo for FakeMessageRepo {
        async fn list_messages(
            &self,
            room_id: DirectMessageRoomId,
            cursor: DmMessageCursor,
            limit: i64,
        ) -> DomainResult<StoredDmMessagesPage> {
            let guard = self.messages.lock().expect("lock");
            let mut list: Vec<_> = guard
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
            let mut guard = self.messages.lock().expect("lock");
            let mut updated = 0u64;
            for m in guard.iter_mut() {
                if m.room_id == room_id && m.sender_id != reader_id && !m.is_read {
                    m.is_read = true;
                    updated += 1;
                }
            }
            Ok(updated)
        }

        async fn create_message(
            &self,
            room_id: DirectMessageRoomId,
            sender_id: UserId,
            body: Option<&str>,
            media: Option<&NewDmMedia>,
            sent_at: DateTime<Utc>,
        ) -> DomainResult<StoredDmMessage> {
            let mut guard = self.messages.lock().expect("lock");
            let next_id = DirectMessageId((guard.len() as i64) + 1);
            let media_items = media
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
            let stored = StoredDmMessage {
                message_id: next_id,
                room_id,
                sender_id,
                body: body.map(String::from),
                sent_at,
                is_read: false,
                media: media_items,
            };
            guard.push(stored.clone());
            self.logs.lock().expect("lock").push((
                sender_id,
                UserOperation::SendDirectMessage,
                Some(dm_send_log_detail(room_id, next_id)),
            ));
            Ok(stored)
        }
    }

    fn partner(id: i64, name: &str, deleted: bool, suspended: bool) -> DmPartner {
        DmPartner {
            user_id: UserId(id),
            display_name: name.into(),
            user_type: UserType::Student,
            icon_url: None,
            is_deleted: deleted,
            can_send: DmPartner::can_send_to(deleted, suspended),
        }
    }

    fn build_deps(
        objects: HashMap<String, StoredObjectInfo>,
        missing_sign: Vec<String>,
    ) -> (DmDeps, LoggedOps) {
        let now = utc(2026, 12, 17, 4, 0);
        let messages = Arc::new(Mutex::new(vec![StoredDmMessage {
            message_id: DirectMessageId(1),
            room_id: DirectMessageRoomId(1),
            sender_id: UserId(2),
            body: Some("図書館空いてますか？".into()),
            sent_at: utc(2026, 12, 17, 3, 50),
            is_read: false,
            media: vec![
                StoredDmMedia {
                    sort_order: 1,
                    file_kind: MediaKind::Photo,
                    storage_path: "dm/2/ok.jpg".into(),
                },
                StoredDmMedia {
                    sort_order: 2,
                    file_kind: MediaKind::Photo,
                    storage_path: "dm/2/missing.jpg".into(),
                },
            ],
        }]));
        let mut partners = HashMap::new();
        partners.insert(UserId(1), partner(1, "田中 太郎", false, false));
        partners.insert(UserId(2), partner(2, "山田 花子", false, false));
        partners.insert(UserId(3), partner(3, "退会 ユーザー", true, false));
        partners.insert(UserId(4), partner(4, "停止 ユーザー", false, true));
        partners.insert(UserId(5), partner(5, "新規 相手", false, false));

        let rooms = Arc::new(FakeRoomRepo {
            partners,
            rooms: Mutex::new(vec![
                FakeRoom {
                    room_id: DirectMessageRoomId(1),
                    members: RoomMembers::new(UserId(1), UserId(2)).expect("ordered"),
                    last_message_at: Some(utc(2026, 12, 17, 3, 50)),
                },
                FakeRoom {
                    room_id: DirectMessageRoomId(2),
                    members: RoomMembers::new(UserId(1), UserId(3)).expect("ordered"),
                    last_message_at: Some(utc(2026, 12, 16, 10, 0)),
                },
            ]),
            messages: messages.clone(),
        });
        let logs: LoggedOps = Arc::new(Mutex::new(Vec::new()));
        let deps = DmDeps {
            rooms,
            messages: Arc::new(FakeMessageRepo { messages, logs: logs.clone() }),
            media_storage: Arc::new(FakeMediaStorage::new(objects, missing_sign)),
            token_generator: Arc::new(SeqTokenGen(Mutex::new(0))),
            clock: Arc::new(FixedClock(now)),
        };
        (deps, logs)
    }

    #[tokio::test]
    async fn sd17_dm一覧は未読件数と未読有無を返す() {
        let (deps, _) = build_deps(HashMap::new(), vec![]);
        let list = list_rooms(&deps, UserId(1)).await.expect("list ok");
        assert!(list.has_unread_dm);
        // ルーム 2 はメッセージが無いので出ない(product-specs/投稿とDM.md)
        assert_eq!(list.rooms.len(), 1);
        assert_eq!(list.rooms[0].room_id, DirectMessageRoomId(1));
        assert_eq!(list.rooms[0].unread_count, 1);
    }

    #[tokio::test]
    async fn sd18_ルームメンバー以外は閲覧も送信も404になる() {
        let (deps, _) = build_deps(HashMap::new(), vec![]);
        let read_res =
            list_messages(&deps, UserId(5), DirectMessageRoomId(1), None, None, None).await;
        assert!(matches!(read_res, Err(DomainError::NotFound)));

        let send_res = send_message(
            &deps,
            UserId(5),
            DirectMessageRoomId(1),
            SendDmCommand { body: Some("侵入".into()), media: None },
        )
        .await;
        assert!(matches!(send_res, Err(DomainError::NotFound)));
    }

    #[tokio::test]
    async fn sd18_メッセージ取得で相手の未読が既読になり署名失敗の添付だけ外される() {
        let (deps, _) = build_deps(HashMap::new(), vec!["dm/2/missing.jpg".into()]);
        let out = list_messages(&deps, UserId(1), DirectMessageRoomId(1), None, None, None)
            .await
            .expect("list messages ok");
        assert_eq!(out.messages.len(), 1);
        assert!(out.messages[0].is_read);
        assert_eq!(out.messages[0].media.len(), 1);
        assert_eq!(out.messages[0].media[0].url, "https://signed.example/dm/2/ok.jpg");

        // 既読化したので未読件数は 0 になる
        let rooms = list_rooms(&deps, UserId(1)).await.expect("rooms ok");
        assert!(!rooms.has_unread_dm);
        assert_eq!(rooms.rooms[0].unread_count, 0);
    }

    #[tokio::test]
    async fn sd18_ルーム作成は自分自身を400で断り停止済み新規相手を404で断る() {
        let (deps, _) = build_deps(HashMap::new(), vec![]);
        assert!(matches!(
            open_room(&deps, UserId(1), UserId(1)).await,
            Err(DomainError::Invalid(_))
        ));
        assert!(matches!(open_room(&deps, UserId(1), UserId(4)).await, Err(DomainError::NotFound)));
        // 既に存在する退会済み相手(room 2)は過去閲覧用に開ける
        let existing = open_room(&deps, UserId(1), UserId(3)).await.expect("existing ok");
        assert!(!existing.created);
        assert_eq!(existing.room_id, DirectMessageRoomId(2));
        // 新規の通常相手(UserId 5)は新規ルームを作成できる
        let created = open_room(&deps, UserId(1), UserId(5)).await.expect("create ok");
        assert!(created.created);
        assert_eq!(created.partner.user_id, UserId(5));
    }

    #[tokio::test]
    async fn sd18_本文と添付が両方空や退会済み相手への送信や未アップロード添付は400で断る() {
        let mut objects = HashMap::new();
        objects.insert(
            "dm/1/big.jpg".into(),
            StoredObjectInfo {
                size_bytes: MAX_PHOTO_BYTES + 1,
                content_type: Some("image/jpeg".into()),
            },
        );
        let (deps, _) = build_deps(objects, vec![]);

        // 本文も添付も空
        let empty = send_message(
            &deps,
            UserId(1),
            DirectMessageRoomId(1),
            SendDmCommand { body: Some("  ".into()), media: None },
        )
        .await;
        assert!(matches!(empty, Err(DomainError::Invalid(_))));

        // 退会済み相手への新規送信は 400
        let to_deleted = send_message(
            &deps,
            UserId(1),
            DirectMessageRoomId(2),
            SendDmCommand { body: Some("こんにちは".into()), media: None },
        )
        .await;
        assert!(matches!(to_deleted, Err(DomainError::Invalid(_))));

        // ストレージに無い添付は 400
        let not_uploaded = send_message(
            &deps,
            UserId(1),
            DirectMessageRoomId(1),
            SendDmCommand {
                body: None,
                media: Some(NewDmMedia {
                    file_kind: MediaKind::Photo,
                    storage_paths: vec!["dm/1/none.jpg".into()],
                }),
            },
        )
        .await;
        assert!(matches!(not_uploaded, Err(DomainError::Invalid(_))));

        // 上限超過ファイルは 400
        let too_big = send_message(
            &deps,
            UserId(1),
            DirectMessageRoomId(1),
            SendDmCommand {
                body: None,
                media: Some(NewDmMedia {
                    file_kind: MediaKind::Photo,
                    storage_paths: vec!["dm/1/big.jpg".into()],
                }),
            },
        )
        .await;
        assert!(matches!(too_big, Err(DomainError::Invalid(_))));
    }

    #[tokio::test]
    async fn sd18_写真付きメッセージ送信で操作ログ45が記録され署名付きurlが返る() {
        let mut objects = HashMap::new();
        objects.insert(
            "dm/1/photo1.jpg".into(),
            StoredObjectInfo { size_bytes: 2048, content_type: Some("image/jpeg".into()) },
        );
        let (deps, logs) = build_deps(objects, vec![]);

        let issued = issue_upload_urls(
            &deps,
            UserId(1),
            MediaKind::Photo,
            &[UploadFileSpec { content_type: "image/jpeg".into(), size_bytes: 2048 }],
        )
        .await
        .expect("upload url ok");
        assert!(issued[0].storage_path.starts_with("dm/1/"));

        let sent = send_message(
            &deps,
            UserId(1),
            DirectMessageRoomId(1),
            SendDmCommand {
                body: Some("窓側が空いています".into()),
                media: Some(NewDmMedia {
                    file_kind: MediaKind::Photo,
                    storage_paths: vec!["dm/1/photo1.jpg".into()],
                }),
            },
        )
        .await
        .expect("send ok");

        assert!(sent.is_mine);
        assert_eq!(sent.body.as_deref(), Some("窓側が空いています"));
        assert_eq!(sent.media.len(), 1);
        assert_eq!(sent.media[0].url, "https://signed.example/dm/1/photo1.jpg");

        let recorded = logs.lock().expect("lock");
        assert_eq!(recorded.len(), 1);
        assert_eq!(recorded[0].1, UserOperation::SendDirectMessage);
        assert_eq!(recorded[0].2.as_deref(), Some("room_id=1,message_id=2"));
    }

    #[tokio::test]
    async fn sd17_sd18_相手アイコンの保存先パスを一括署名し1件失敗しても一覧とトークを返す() {
        let now = utc(2026, 12, 17, 4, 0);
        let messages = Arc::new(Mutex::new(vec![
            StoredDmMessage {
                message_id: DirectMessageId(1),
                room_id: DirectMessageRoomId(1),
                sender_id: UserId(2),
                body: Some("画像です".into()),
                sent_at: utc(2026, 12, 17, 3, 50),
                is_read: false,
                media: vec![StoredDmMedia {
                    sort_order: 1,
                    file_kind: MediaKind::Photo,
                    storage_path: "dm/2/ok.jpg".into(),
                }],
            },
            StoredDmMessage {
                message_id: DirectMessageId(2),
                room_id: DirectMessageRoomId(2),
                sender_id: UserId(6),
                body: Some("過去メッセージ".into()),
                sent_at: utc(2026, 12, 16, 10, 0),
                is_read: true,
                media: vec![],
            },
        ]));
        let mut p2 = partner(2, "山田 花子", false, false);
        p2.icon_url = Some("profiles/2/icon.png".into());
        let mut p6 = partner(6, "佐藤 健", false, false);
        p6.icon_url = Some("profiles/6/missing.png".into());
        let mut p5 = partner(5, "新規 相手", false, false);
        p5.icon_url = Some("profiles/5/icon.png".into());

        let mut partners = HashMap::new();
        partners.insert(UserId(1), partner(1, "田中 太郎", false, false));
        partners.insert(UserId(2), p2);
        partners.insert(UserId(6), p6);
        partners.insert(UserId(5), p5);

        let rooms = Arc::new(FakeRoomRepo {
            partners,
            rooms: Mutex::new(vec![
                FakeRoom {
                    room_id: DirectMessageRoomId(1),
                    members: RoomMembers::new(UserId(1), UserId(2)).expect("ordered"),
                    last_message_at: Some(utc(2026, 12, 17, 3, 50)),
                },
                FakeRoom {
                    room_id: DirectMessageRoomId(2),
                    members: RoomMembers::new(UserId(1), UserId(6)).expect("ordered"),
                    last_message_at: Some(utc(2026, 12, 16, 10, 0)),
                },
            ]),
            messages: messages.clone(),
        });
        let logs: LoggedOps = Arc::new(Mutex::new(Vec::new()));
        let deps = DmDeps {
            rooms,
            messages: Arc::new(FakeMessageRepo { messages, logs }),
            media_storage: Arc::new(FakeMediaStorage::new(
                HashMap::new(),
                vec!["profiles/6/missing.png".into()],
            )),
            token_generator: Arc::new(SeqTokenGen(Mutex::new(0))),
            clock: Arc::new(FixedClock(now)),
        };

        let listed = list_rooms(&deps, UserId(1)).await.expect("list_rooms ok");
        assert_eq!(listed.rooms.len(), 2);
        assert_eq!(
            listed.rooms[0].partner.icon_url.as_deref(),
            Some("https://signed.example/profiles/2/icon.png")
        );
        assert_eq!(listed.rooms[1].partner.icon_url, None, "署名失敗したアイコンだけ None");

        let opened = open_room(&deps, UserId(1), UserId(5)).await.expect("open_room ok");
        assert_eq!(
            opened.partner.icon_url.as_deref(),
            Some("https://signed.example/profiles/5/icon.png")
        );

        let talk = list_messages(&deps, UserId(1), DirectMessageRoomId(1), None, None, None)
            .await
            .expect("list_messages ok");
        assert_eq!(
            talk.partner.icon_url.as_deref(),
            Some("https://signed.example/profiles/2/icon.png")
        );
        assert_eq!(talk.messages[0].media[0].url, "https://signed.example/dm/2/ok.jpg");
    }

    #[tokio::test]
    async fn sd17_sd18_退会済みと利用停止中の相手アイコンは署名せずnoneを返す() {
        let now = utc(2026, 12, 17, 4, 0);
        let messages = Arc::new(Mutex::new(vec![
            StoredDmMessage {
                message_id: DirectMessageId(1),
                room_id: DirectMessageRoomId(1),
                sender_id: UserId(3),
                body: Some("退会前のメッセージ".into()),
                sent_at: utc(2026, 12, 16, 10, 0),
                is_read: true,
                media: vec![],
            },
            StoredDmMessage {
                message_id: DirectMessageId(2),
                room_id: DirectMessageRoomId(2),
                sender_id: UserId(4),
                body: Some("停止前のメッセージ".into()),
                sent_at: utc(2026, 12, 16, 11, 0),
                is_read: true,
                media: vec![],
            },
        ]));
        let mut p3 = partner(3, "退会 ユーザー", true, false);
        p3.icon_url = Some("profiles/3/icon.png".into());
        let mut p4 = partner(4, "停止 ユーザー", false, true);
        p4.icon_url = Some("profiles/4/icon.png".into());

        let mut partners = HashMap::new();
        partners.insert(UserId(1), partner(1, "田中 太郎", false, false));
        partners.insert(UserId(3), p3);
        partners.insert(UserId(4), p4);

        let rooms = Arc::new(FakeRoomRepo {
            partners,
            rooms: Mutex::new(vec![
                FakeRoom {
                    room_id: DirectMessageRoomId(1),
                    members: RoomMembers::new(UserId(1), UserId(3)).expect("ordered"),
                    last_message_at: Some(utc(2026, 12, 16, 10, 0)),
                },
                FakeRoom {
                    room_id: DirectMessageRoomId(2),
                    members: RoomMembers::new(UserId(1), UserId(4)).expect("ordered"),
                    last_message_at: Some(utc(2026, 12, 16, 11, 0)),
                },
            ]),
            messages: messages.clone(),
        });
        let storage = Arc::new(FakeMediaStorage::new(HashMap::new(), vec![]));
        let logs: LoggedOps = Arc::new(Mutex::new(Vec::new()));
        let deps = DmDeps {
            rooms,
            messages: Arc::new(FakeMessageRepo { messages, logs }),
            media_storage: storage.clone(),
            token_generator: Arc::new(SeqTokenGen(Mutex::new(0))),
            clock: Arc::new(FixedClock(now)),
        };

        // ルーム一覧
        let listed = list_rooms(&deps, UserId(1)).await.expect("list_rooms ok");
        assert_eq!(listed.rooms.len(), 2);
        assert!(listed.rooms.iter().all(|r| r.partner.icon_url.is_none()));

        // 既存ルームを開く(退会済み・利用停止中)
        let opened_deleted = open_room(&deps, UserId(1), UserId(3)).await.expect("open deleted ok");
        assert_eq!(opened_deleted.partner.icon_url, None);
        let opened_suspended =
            open_room(&deps, UserId(1), UserId(4)).await.expect("open suspended ok");
        assert_eq!(opened_suspended.partner.icon_url, None);

        // メッセージ取得(退会済み・利用停止中)
        let talk_deleted =
            list_messages(&deps, UserId(1), DirectMessageRoomId(1), None, None, None)
                .await
                .expect("talk deleted ok");
        assert_eq!(talk_deleted.partner.icon_url, None);
        let talk_suspended =
            list_messages(&deps, UserId(1), DirectMessageRoomId(2), None, None, None)
                .await
                .expect("talk suspended ok");
        assert_eq!(talk_suspended.partner.icon_url, None);

        assert!(
            storage.signed_calls.lock().expect("lock").is_empty(),
            "退会済み・利用停止中の相手アイコンは一度も署名しない"
        );
    }

    #[tokio::test]
    async fn sd18_差分ポーリングafter_idありでは相手アイコンを署名せずnoneを返す() {
        let now = utc(2026, 12, 17, 4, 0);
        let messages = Arc::new(Mutex::new(vec![StoredDmMessage {
            message_id: DirectMessageId(1),
            room_id: DirectMessageRoomId(1),
            sender_id: UserId(2),
            body: Some("最初のメッセージ".into()),
            sent_at: utc(2026, 12, 17, 3, 50),
            is_read: true,
            media: vec![],
        }]));
        let mut p2 = partner(2, "山田 花子", false, false);
        p2.icon_url = Some("profiles/2/icon.png".into());

        let mut partners = HashMap::new();
        partners.insert(UserId(1), partner(1, "田中 太郎", false, false));
        partners.insert(UserId(2), p2);

        let rooms = Arc::new(FakeRoomRepo {
            partners,
            rooms: Mutex::new(vec![FakeRoom {
                room_id: DirectMessageRoomId(1),
                members: RoomMembers::new(UserId(1), UserId(2)).expect("ordered"),
                last_message_at: Some(utc(2026, 12, 17, 3, 50)),
            }]),
            messages: messages.clone(),
        });
        let storage = Arc::new(FakeMediaStorage::new(HashMap::new(), vec![]));
        let logs: LoggedOps = Arc::new(Mutex::new(Vec::new()));
        let deps = DmDeps {
            rooms,
            messages: Arc::new(FakeMessageRepo { messages: messages.clone(), logs }),
            media_storage: storage.clone(),
            token_generator: Arc::new(SeqTokenGen(Mutex::new(0))),
            clock: Arc::new(FixedClock(now)),
        };

        // 新着なしのポーリング: 相手アイコンは None で、署名も一切呼ばれない
        let polled_empty =
            list_messages(&deps, UserId(1), DirectMessageRoomId(1), Some(1), None, None)
                .await
                .expect("poll empty ok");
        assert_eq!(polled_empty.partner.icon_url, None);
        assert!(polled_empty.messages.is_empty());
        assert!(storage.signed_calls.lock().expect("lock").is_empty());

        // 写真付き新着が届いたポーリング: 新着添付だけ署名し、相手アイコンは署名せず None
        messages.lock().expect("lock").push(StoredDmMessage {
            message_id: DirectMessageId(2),
            room_id: DirectMessageRoomId(1),
            sender_id: UserId(2),
            body: Some("新着です".into()),
            sent_at: utc(2026, 12, 17, 3, 55),
            is_read: false,
            media: vec![StoredDmMedia {
                sort_order: 1,
                file_kind: MediaKind::Photo,
                storage_path: "dm/2/new.jpg".into(),
            }],
        });
        let polled_new =
            list_messages(&deps, UserId(1), DirectMessageRoomId(1), Some(1), None, None)
                .await
                .expect("poll new ok");
        assert_eq!(polled_new.partner.icon_url, None);
        assert_eq!(polled_new.messages.len(), 1);
        assert_eq!(polled_new.messages[0].media[0].url, "https://signed.example/dm/2/new.jpg");
        assert_eq!(
            *storage.signed_calls.lock().expect("lock"),
            vec![vec!["dm/2/new.jpg".to_string()]]
        );
    }

    #[tokio::test]
    async fn sd18_before_idで過去メッセージをさかのぼりhas_moreとアイコン非再署名と既読非更新を確認できる()
     {
        let now = utc(2026, 12, 17, 4, 0);
        let messages = Arc::new(Mutex::new(vec![
            StoredDmMessage {
                message_id: DirectMessageId(1),
                room_id: DirectMessageRoomId(1),
                sender_id: UserId(2),
                body: Some("1通目".into()),
                sent_at: utc(2026, 12, 17, 3, 10),
                is_read: true,
                media: vec![StoredDmMedia {
                    sort_order: 1,
                    file_kind: MediaKind::Photo,
                    storage_path: "dm/2/old.jpg".into(),
                }],
            },
            StoredDmMessage {
                message_id: DirectMessageId(2),
                room_id: DirectMessageRoomId(1),
                sender_id: UserId(1),
                body: Some("2通目".into()),
                sent_at: utc(2026, 12, 17, 3, 20),
                is_read: true,
                media: vec![],
            },
            StoredDmMessage {
                message_id: DirectMessageId(3),
                room_id: DirectMessageRoomId(1),
                sender_id: UserId(2),
                body: Some("3通目".into()),
                sent_at: utc(2026, 12, 17, 3, 30),
                is_read: true,
                media: vec![],
            },
            StoredDmMessage {
                message_id: DirectMessageId(4),
                room_id: DirectMessageRoomId(1),
                sender_id: UserId(2),
                body: Some("4通目".into()),
                sent_at: utc(2026, 12, 17, 3, 40),
                is_read: true,
                media: vec![],
            },
            StoredDmMessage {
                message_id: DirectMessageId(5),
                room_id: DirectMessageRoomId(1),
                sender_id: UserId(2),
                body: Some("5通目(最新)".into()),
                sent_at: utc(2026, 12, 17, 3, 50),
                is_read: false,
                media: vec![],
            },
        ]));
        let mut p2 = partner(2, "山田 花子", false, false);
        p2.icon_url = Some("profiles/2/icon.png".into());
        let mut partners = HashMap::new();
        partners.insert(UserId(1), partner(1, "田中 太郎", false, false));
        partners.insert(UserId(2), p2);

        let rooms = Arc::new(FakeRoomRepo {
            partners,
            rooms: Mutex::new(vec![FakeRoom {
                room_id: DirectMessageRoomId(1),
                members: RoomMembers::new(UserId(1), UserId(2)).expect("ordered"),
                last_message_at: Some(utc(2026, 12, 17, 3, 50)),
            }]),
            messages: messages.clone(),
        });
        let storage = Arc::new(FakeMediaStorage::new(HashMap::new(), vec![]));
        let logs: LoggedOps = Arc::new(Mutex::new(Vec::new()));
        let deps = DmDeps {
            rooms,
            messages: Arc::new(FakeMessageRepo { messages: messages.clone(), logs }),
            media_storage: storage.clone(),
            token_generator: Arc::new(SeqTokenGen(Mutex::new(0))),
            clock: Arc::new(FixedClock(now)),
        };

        // 同時指定・before_id 0 以下は 400
        assert!(matches!(
            list_messages(&deps, UserId(1), DirectMessageRoomId(1), Some(1), Some(5), None).await,
            Err(DomainError::Invalid(_))
        ));
        assert!(matches!(
            list_messages(&deps, UserId(1), DirectMessageRoomId(1), None, Some(0), None).await,
            Err(DomainError::Invalid(_))
        ));

        // 初期取得(limit=2): 最新 2 件 [4, 5]、has_more=true、相手アイコン署名あり・未読 5 通目を既読化
        let first = list_messages(&deps, UserId(1), DirectMessageRoomId(1), None, None, Some(2))
            .await
            .expect("first page");
        assert_eq!(first.messages.iter().map(|m| m.message_id.0).collect::<Vec<_>>(), vec![4, 5]);
        assert!(first.has_more);
        assert_eq!(
            first.partner.icon_url.as_deref(),
            Some("https://signed.example/profiles/2/icon.png")
        );
        assert!(first.messages[1].is_read);

        // 末尾に相手から未読 6 通目が届いた状態で、過去ページ(before_id=4, limit=2)を読む
        messages.lock().expect("lock").push(StoredDmMessage {
            message_id: DirectMessageId(6),
            room_id: DirectMessageRoomId(1),
            sender_id: UserId(2),
            body: Some("6通目(未読)".into()),
            sent_at: utc(2026, 12, 17, 3, 55),
            is_read: false,
            media: vec![],
        });
        storage.signed_calls.lock().expect("lock").clear();

        let second =
            list_messages(&deps, UserId(1), DirectMessageRoomId(1), None, Some(4), Some(2))
                .await
                .expect("second page");
        assert_eq!(second.messages.iter().map(|m| m.message_id.0).collect::<Vec<_>>(), vec![2, 3]);
        assert!(second.has_more);
        assert_eq!(second.partner.icon_url, None, "before_id では相手アイコンを再署名しない");
        assert!(storage.signed_calls.lock().expect("lock").is_empty());
        // 末尾の未読 6 通目は before_id では既読化されない
        assert!(
            !messages.lock().expect("lock").last().expect("msg 6").is_read,
            "before_id では末尾の新着未読を既読にしない"
        );

        // さらに古いページ(before_id=2, limit=2): [1]、has_more=false、添付だけ署名し相手アイコンは署名しない
        let third = list_messages(&deps, UserId(1), DirectMessageRoomId(1), None, Some(2), Some(2))
            .await
            .expect("third page");
        assert_eq!(third.messages.iter().map(|m| m.message_id.0).collect::<Vec<_>>(), vec![1]);
        assert!(!third.has_more);
        assert_eq!(third.partner.icon_url, None);
        assert_eq!(third.messages[0].media[0].url, "https://signed.example/dm/2/old.jpg");
        assert_eq!(
            *storage.signed_calls.lock().expect("lock"),
            vec![vec!["dm/2/old.jpg".to_string()]]
        );
    }

    #[tokio::test]
    async fn sd18_空ルームの差分ポーリングafter_id_0でも相手アイコンを署名せず新着取得できる() {
        let now = utc(2026, 12, 17, 4, 0);
        let messages = Arc::new(Mutex::new(Vec::new()));
        let mut p2 = partner(2, "山田 花子", false, false);
        p2.icon_url = Some("profiles/2/icon.png".into());

        let mut partners = HashMap::new();
        partners.insert(UserId(1), partner(1, "田中 太郎", false, false));
        partners.insert(UserId(2), p2);

        let rooms = Arc::new(FakeRoomRepo {
            partners,
            rooms: Mutex::new(vec![FakeRoom {
                room_id: DirectMessageRoomId(1),
                members: RoomMembers::new(UserId(1), UserId(2)).expect("ordered"),
                last_message_at: None,
            }]),
            messages: messages.clone(),
        });
        let storage = Arc::new(FakeMediaStorage::new(HashMap::new(), vec![]));
        let logs: LoggedOps = Arc::new(Mutex::new(Vec::new()));
        let deps = DmDeps {
            rooms,
            messages: Arc::new(FakeMessageRepo { messages: messages.clone(), logs }),
            media_storage: storage.clone(),
            token_generator: Arc::new(SeqTokenGen(Mutex::new(0))),
            clock: Arc::new(FixedClock(now)),
        };

        // 負の after_id は 400
        assert!(matches!(
            list_messages(&deps, UserId(1), DirectMessageRoomId(1), Some(-1), None, None).await,
            Err(DomainError::Invalid(_))
        ));

        // 空ルームの after_id=0 ポーリング: メッセージ 0 件・相手アイコンは None・署名も呼ばれない
        let polled_empty =
            list_messages(&deps, UserId(1), DirectMessageRoomId(1), Some(0), None, None)
                .await
                .expect("poll after_id=0 empty ok");
        assert!(polled_empty.messages.is_empty());
        assert_eq!(polled_empty.partner.icon_url, None);
        assert!(storage.signed_calls.lock().expect("lock").is_empty());

        // 最初のメッセージ(ID=1)が届いたら after_id=0 で取得でき、相手アイコンは署名しない
        messages.lock().expect("lock").push(StoredDmMessage {
            message_id: DirectMessageId(1),
            room_id: DirectMessageRoomId(1),
            sender_id: UserId(2),
            body: Some("はじめまして".into()),
            sent_at: utc(2026, 12, 17, 4, 1),
            is_read: false,
            media: vec![StoredDmMedia {
                sort_order: 1,
                file_kind: MediaKind::Photo,
                storage_path: "dm/2/first.jpg".into(),
            }],
        });
        let polled_first =
            list_messages(&deps, UserId(1), DirectMessageRoomId(1), Some(0), None, None)
                .await
                .expect("poll after_id=0 first ok");
        assert_eq!(polled_first.partner.icon_url, None);
        assert_eq!(polled_first.messages.len(), 1);
        assert_eq!(polled_first.messages[0].message_id, DirectMessageId(1));
        assert_eq!(polled_first.messages[0].media[0].url, "https://signed.example/dm/2/first.jpg");
        assert_eq!(
            *storage.signed_calls.lock().expect("lock"),
            vec![vec!["dm/2/first.jpg".to_string()]]
        );
    }

    #[tokio::test]
    async fn sd17_sd18_一括署名自体が失敗しても一覧とトークと送信を500にせず画像なしで返す() {
        let now = utc(2026, 12, 17, 4, 0);
        let messages = Arc::new(Mutex::new(vec![StoredDmMessage {
            message_id: DirectMessageId(1),
            room_id: DirectMessageRoomId(1),
            sender_id: UserId(2),
            body: Some("写真送ります".into()),
            sent_at: utc(2026, 12, 17, 3, 50),
            is_read: false,
            media: vec![StoredDmMedia {
                sort_order: 1,
                file_kind: MediaKind::Photo,
                storage_path: "dm/2/ok.jpg".into(),
            }],
        }]));
        let mut p2 = partner(2, "山田 花子", false, false);
        p2.icon_url = Some("profiles/2/icon.png".into());

        let mut partners = HashMap::new();
        partners.insert(UserId(1), partner(1, "田中 太郎", false, false));
        partners.insert(UserId(2), p2);

        let rooms = Arc::new(FakeRoomRepo {
            partners,
            rooms: Mutex::new(vec![FakeRoom {
                room_id: DirectMessageRoomId(1),
                members: RoomMembers::new(UserId(1), UserId(2)).expect("ordered"),
                last_message_at: Some(utc(2026, 12, 17, 3, 50)),
            }]),
            messages: messages.clone(),
        });
        let mut objects = HashMap::new();
        objects.insert(
            "dm/1/photo1.jpg".into(),
            StoredObjectInfo { size_bytes: 2048, content_type: Some("image/jpeg".into()) },
        );
        let mut storage = FakeMediaStorage::new(objects, vec![]);
        storage.fail_download = true;
        let logs: LoggedOps = Arc::new(Mutex::new(Vec::new()));
        let deps = DmDeps {
            rooms,
            messages: Arc::new(FakeMessageRepo { messages, logs }),
            media_storage: Arc::new(storage),
            token_generator: Arc::new(SeqTokenGen(Mutex::new(0))),
            clock: Arc::new(FixedClock(now)),
        };

        let listed = list_rooms(&deps, UserId(1)).await.expect("list_rooms falls back");
        assert_eq!(listed.rooms.len(), 1);
        assert_eq!(listed.rooms[0].partner.icon_url, None);

        let opened = open_room(&deps, UserId(1), UserId(2)).await.expect("open_room falls back");
        assert_eq!(opened.partner.icon_url, None);

        let talk = list_messages(&deps, UserId(1), DirectMessageRoomId(1), None, None, None)
            .await
            .expect("list_messages falls back");
        assert_eq!(talk.partner.icon_url, None);
        assert_eq!(talk.messages.len(), 1);
        assert!(talk.messages[0].media.is_empty());

        let sent = send_message(
            &deps,
            UserId(1),
            DirectMessageRoomId(1),
            SendDmCommand {
                body: None,
                media: Some(NewDmMedia {
                    file_kind: MediaKind::Photo,
                    storage_paths: vec!["dm/1/photo1.jpg".into()],
                }),
            },
        )
        .await
        .expect("send_message falls back");
        assert!(sent.media.is_empty());
    }

    #[tokio::test]
    async fn sd17_sd18_profiles配下以外の相手アイコン値はそのまま返さずnoneにする() {
        let now = utc(2026, 12, 17, 4, 0);
        let messages = Arc::new(Mutex::new(vec![StoredDmMessage {
            message_id: DirectMessageId(1),
            room_id: DirectMessageRoomId(1),
            sender_id: UserId(2),
            body: Some("こんにちは".into()),
            sent_at: utc(2026, 12, 17, 3, 50),
            is_read: true,
            media: vec![],
        }]));
        let mut p2 = partner(2, "山田 花子", false, false);
        p2.icon_url = Some("https://example.com/external-icon.png".into());
        let mut p5 = partner(5, "別プレフィックス", false, false);
        p5.icon_url = Some("posts/5/icon.png".into());

        let mut partners = HashMap::new();
        partners.insert(UserId(1), partner(1, "田中 太郎", false, false));
        partners.insert(UserId(2), p2);
        partners.insert(UserId(5), p5);

        let rooms = Arc::new(FakeRoomRepo {
            partners,
            rooms: Mutex::new(vec![FakeRoom {
                room_id: DirectMessageRoomId(1),
                members: RoomMembers::new(UserId(1), UserId(2)).expect("ordered"),
                last_message_at: Some(utc(2026, 12, 17, 3, 50)),
            }]),
            messages: messages.clone(),
        });
        let storage = Arc::new(FakeMediaStorage::new(HashMap::new(), vec![]));
        let logs: LoggedOps = Arc::new(Mutex::new(Vec::new()));
        let deps = DmDeps {
            rooms,
            messages: Arc::new(FakeMessageRepo { messages, logs }),
            media_storage: storage.clone(),
            token_generator: Arc::new(SeqTokenGen(Mutex::new(0))),
            clock: Arc::new(FixedClock(now)),
        };

        let listed = list_rooms(&deps, UserId(1)).await.expect("list_rooms ok");
        assert_eq!(listed.rooms[0].partner.icon_url, None);

        let opened_existing = open_room(&deps, UserId(1), UserId(2)).await.expect("open 2 ok");
        assert_eq!(opened_existing.partner.icon_url, None);

        let opened_new = open_room(&deps, UserId(1), UserId(5)).await.expect("open 5 ok");
        assert_eq!(opened_new.partner.icon_url, None);

        let talk = list_messages(&deps, UserId(1), DirectMessageRoomId(1), None, None, None)
            .await
            .expect("list_messages ok");
        assert_eq!(talk.partner.icon_url, None);

        assert!(
            storage.signed_calls.lock().expect("lock").is_empty(),
            "profiles/ 配下以外の値は署名対象にしない"
        );
    }
}
