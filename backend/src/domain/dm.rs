//! ダイレクトメッセージ(sd17 DM一覧・sd18 DMトーク)のドメイン型・不変条件・DM の trait。
//! - ルームの正規化(`member1_id < member2_id`、自分自身は不可)
//! - 写真 4 枚/動画 1 本の上限は `domain::media`(ADR-0069・product-specs/投稿とDM.md)を再利用
//! - メッセージ送信の複数表更新は 1 トランザクションにまとめる(ADR-0086 形 1)
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::domain::error::{DomainError, DomainResult};
use crate::domain::media::MediaKind;
use crate::domain::user::{UserId, UserType};

/// DM 本文の最大文字数(`direct_messages.message_body VARCHAR(300)`)。
pub const MAX_DM_BODY_CHARS: usize = 300;
/// DM メッセージ一覧の既定取得件数。
pub const DEFAULT_DM_MESSAGES_LIMIT: i64 = 50;
/// DM メッセージ一覧の最大取得件数。
pub const MAX_DM_MESSAGES_LIMIT: i64 = 100;

/// ダイレクトメッセージルームID(`direct_message_rooms.direct_message_room_id`)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct DirectMessageRoomId(pub i64);

/// ダイレクトメッセージID(`direct_messages.direct_message_id`)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct DirectMessageId(pub i64);

/// 1 対 1 ルームのメンバー組(`ck_direct_message_rooms_member_order`: `member1_id < member2_id`)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RoomMembers {
    pub member1_id: UserId,
    pub member2_id: UserId,
}

impl RoomMembers {
    pub fn new(a: UserId, b: UserId) -> DomainResult<Self> {
        if a == b {
            return Err(DomainError::Invalid(
                "自分自身とのダイレクトメッセージルームは作れない".into(),
            ));
        }
        if a.0 < b.0 {
            Ok(Self { member1_id: a, member2_id: b })
        } else {
            Ok(Self { member1_id: b, member2_id: a })
        }
    }

    pub fn contains(&self, user_id: UserId) -> bool {
        self.member1_id == user_id || self.member2_id == user_id
    }

    pub fn partner_of(&self, user_id: UserId) -> Option<UserId> {
        if self.member1_id == user_id {
            Some(self.member2_id)
        } else if self.member2_id == user_id {
            Some(self.member1_id)
        } else {
            None
        }
    }
}

/// sd18-20: DM 本文を正規化・検証する。空なら `Ok(None)`(添付があれば送信可)。
pub fn validate_dm_body(raw: Option<&str>) -> DomainResult<Option<String>> {
    let Some(s) = raw else {
        return Ok(None);
    };
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if trimmed.chars().count() > MAX_DM_BODY_CHARS {
        return Err(DomainError::Invalid(format!(
            "メッセージ本文は {MAX_DM_BODY_CHARS} 文字以内で入力してください"
        )));
    }
    Ok(Some(trimmed.to_string()))
}

/// DM 送信のユーザー操作ログ(種別 45)の `operation_detail`(`docs/design-docs/user-operation-types.md`)。
pub fn dm_send_log_detail(room_id: DirectMessageRoomId, message_id: DirectMessageId) -> String {
    format!("room_id={},message_id={}", room_id.0, message_id.0)
}

/// DM の相手ユーザー情報。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DmPartner {
    pub user_id: UserId,
    pub display_name: String,
    pub user_type: UserType,
    pub icon_url: Option<String>,
    pub is_deleted: bool,
    /// 新しいルームの作成・新しいメッセージの送信ができる相手か(退会済み・利用停止中なら false。仮仕様 #149)。
    /// 利用停止中であること自体は、管理者の処分なので他の利用者には見せない(product-specs/投稿とDM.md)。
    pub can_send: bool,
}

impl DmPartner {
    /// `users.is_deleted` と Googleアカウント の利用停止から、送信できる相手かを決める。
    pub fn can_send_to(is_deleted: bool, is_suspended: bool) -> bool {
        !is_deleted && !is_suspended
    }
}

/// sd17-3〜9: DM 一覧の 1 ルーム分。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DmRoomSummary {
    pub room_id: DirectMessageRoomId,
    pub partner: DmPartner,
    pub last_message_body: Option<String>,
    pub last_message_media_kind: Option<MediaKind>,
    pub last_message_at: Option<DateTime<Utc>>,
    pub last_message_sender_id: Option<UserId>,
    pub unread_count: i64,
}

/// sd17-2〜9: DM 一覧の応答。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DmRoomListOutcome {
    pub rooms: Vec<DmRoomSummary>,
    pub has_unread_dm: bool,
}

/// ルームの所属確認と相手情報。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DmRoomAccess {
    pub room_id: DirectMessageRoomId,
    pub members: RoomMembers,
    pub partner: DmPartner,
}

/// sd18-1〜5: 相手ユーザー ID を指定してルームを開く(未作成なら作る)応答。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OpenDmRoomOutcome {
    pub room_id: DirectMessageRoomId,
    pub partner: DmPartner,
    pub created: bool,
}

/// sd18-20: DM に添付する検証済みの写真・動画。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewDmMedia {
    pub file_kind: MediaKind,
    pub storage_paths: Vec<String>,
}

/// DB に保存された DM 添付ファイル(署名付き閲覧 URL に変換する前)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredDmMedia {
    pub sort_order: i32,
    pub file_kind: MediaKind,
    pub storage_path: String,
}

/// API 応答の DM 添付ファイル(署名付き閲覧 URL 変換後)。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DmMediaItem {
    pub sort_order: i32,
    pub file_kind: MediaKind,
    pub url: String,
}

/// DB から取得した DM 1 件(メディア署名変換前)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredDmMessage {
    pub message_id: DirectMessageId,
    pub room_id: DirectMessageRoomId,
    pub sender_id: UserId,
    pub body: Option<String>,
    pub sent_at: DateTime<Utc>,
    pub is_read: bool,
    pub media: Vec<StoredDmMedia>,
}

/// API 応答の DM 1 件。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DmMessageItem {
    pub message_id: DirectMessageId,
    pub room_id: DirectMessageRoomId,
    pub sender_id: UserId,
    pub is_mine: bool,
    pub body: Option<String>,
    pub sent_at: DateTime<Utc>,
    pub is_read: bool,
    pub media: Vec<DmMediaItem>,
}

impl StoredDmMessage {
    pub fn into_item(self, viewer_id: UserId, media: Vec<DmMediaItem>) -> DmMessageItem {
        let is_mine = self.sender_id == viewer_id;
        DmMessageItem {
            message_id: self.message_id,
            room_id: self.room_id,
            sender_id: self.sender_id,
            is_mine,
            body: self.body,
            sent_at: self.sent_at,
            is_read: self.is_read,
            media,
        }
    }
}

/// DM メッセージ一覧の取得位置(最新 / 新着差分 / 過去ページ: ADR-0092・ADR-0100)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DmMessageCursor {
    /// 最新から最大 `limit` 件。
    Latest,
    /// `after_id` より新しいメッセージ(ADR-0092 ポーリング用)。
    After(DirectMessageId),
    /// `before_id` より古いメッセージ(ADR-0100 過去メッセージさかのぼり用)。
    Before(DirectMessageId),
}

/// DB から取得した DM メッセージ 1 ページ分(メディア署名変換前)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredDmMessagesPage {
    pub messages: Vec<StoredDmMessage>,
    pub has_more: bool,
}

/// sd18-2〜12: DM トークのメッセージ一覧応答。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DmMessagesOutcome {
    pub room_id: DirectMessageRoomId,
    pub partner: DmPartner,
    pub messages: Vec<DmMessageItem>,
    /// 初期取得・`before_id` ではさらに古いメッセージがあるか、`after_id` ではさらに新しいメッセージがあるか(ADR-0100)。
    pub has_more: bool,
}

/// ダイレクトメッセージルームDM(`direct_message_rooms`)。
#[async_trait]
pub trait DirectMessageRoomRepo: Send + Sync {
    /// sd17-3〜8: 自分が参加しているルーム一覧を新しい順に取得する(未読件数・最新メッセージ含む)。
    /// メッセージが 1 件も無い部屋は出さない(product-specs/投稿とDM.md)。
    async fn list_rooms_for_user(&self, user_id: UserId) -> DomainResult<Vec<DmRoomSummary>>;

    /// sd18: 指定ルームが存在し、`viewer_id` がメンバーのときだけルーム情報を返す。メンバー外・不存在は `None`。
    async fn find_room_for_member(
        &self,
        room_id: DirectMessageRoomId,
        viewer_id: UserId,
    ) -> DomainResult<Option<DmRoomAccess>>;

    /// 2 人のメンバー組から既存ルームを探す。
    async fn find_room_by_members(
        &self,
        members: RoomMembers,
        viewer_id: UserId,
    ) -> DomainResult<Option<DmRoomAccess>>;

    /// 相手ユーザーのプロファイルと削除・停止状態を取得する。存在しなければ `None`。
    async fn find_partner_profile(&self, partner_id: UserId) -> DomainResult<Option<DmPartner>>;

    /// sd18-3〜5: ルームを作成する(競合時は既存ルームを返し `created = false`)。
    async fn create_room(
        &self,
        members: RoomMembers,
        viewer_id: UserId,
        created_at: DateTime<Utc>,
    ) -> DomainResult<(DmRoomAccess, bool)>;
}

/// ダイレクトメッセージDM・写真・動画DM(`direct_messages`・`direct_message_media_files`)。
#[async_trait]
pub trait DirectMessageRepo: Send + Sync {
    /// sd18-6〜8: ルーム内の未削除メッセージを古い順(チャット表示順)で 1 ページ分取得する。
    /// - `Latest`: 最新から最大 `limit` 件(`has_more` はさらに古いメッセージの有無)
    /// - `After(id)`: `id` より新しいメッセージ(ADR-0092 ポーリング用、`has_more` はさらに新しいメッセージの有無)
    /// - `Before(id)`: `id` より古い最新 `limit` 件(ADR-0100 過去ページ用、`has_more` はさらに古いメッセージの有無)
    async fn list_messages(
        &self,
        room_id: DirectMessageRoomId,
        cursor: DmMessageCursor,
        limit: i64,
    ) -> DomainResult<StoredDmMessagesPage>;

    /// sd18-9〜11: ルーム内の相手からの未読メッセージを既読に更新する。
    async fn mark_partner_messages_read(
        &self,
        room_id: DirectMessageRoomId,
        reader_id: UserId,
    ) -> DomainResult<u64>;

    /// sd18-21〜29(ダイレクトメッセージDM・写真・動画DM・ダイレクトメッセージルームDM・ユーザー操作ログDM):
    /// メッセージ登録・添付ファイル登録・ルームの `last_message_at` 更新・ユーザー操作ログ(45)を
    /// 1 トランザクションで行う(ADR-0086 形 1)。ログの中身は `dm_send_log_detail`。
    async fn create_message(
        &self,
        room_id: DirectMessageRoomId,
        sender_id: UserId,
        body: Option<&str>,
        media: Option<&NewDmMedia>,
        sent_at: DateTime<Utc>,
    ) -> DomainResult<StoredDmMessage>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ルームメンバーは小さいidをmember1に揃え自分自身は断る() {
        let m = RoomMembers::new(UserId(10), UserId(3)).expect("ordered");
        assert_eq!(m.member1_id, UserId(3));
        assert_eq!(m.member2_id, UserId(10));
        assert!(m.contains(UserId(3)));
        assert!(m.contains(UserId(10)));
        assert!(!m.contains(UserId(5)));
        assert_eq!(m.partner_of(UserId(3)), Some(UserId(10)));
        assert_eq!(m.partner_of(UserId(10)), Some(UserId(3)));
        assert_eq!(m.partner_of(UserId(5)), None);

        assert!(RoomMembers::new(UserId(7), UserId(7)).is_err());
    }

    #[test]
    fn dm本文は空白のみをnoneにし300文字超を断る() {
        assert_eq!(validate_dm_body(None).expect("none"), None);
        assert_eq!(validate_dm_body(Some("   \n\t ")).expect("blank"), None);
        assert_eq!(
            validate_dm_body(Some(" こんにちは ")).expect("trimmed"),
            Some("こんにちは".into())
        );
        let ok_300 = "あ".repeat(300);
        assert_eq!(validate_dm_body(Some(&ok_300)).expect("300 chars"), Some(ok_300));
        let over_301 = "あ".repeat(301);
        assert!(validate_dm_body(Some(&over_301)).is_err());
    }
}
