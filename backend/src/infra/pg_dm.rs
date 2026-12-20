//! ダイレクトメッセージ(sd17・sd18)の PostgreSQL 実装。
//! - `DirectMessageRoomRepo`: ルーム一覧・メンバー検証・ルーム作成
//! - `DirectMessageRepo`: メッセージ一覧・既読更新・操作ログ込みのトランザクション付きメッセージ送信(ADR-0086 形 1)
use std::collections::HashMap;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::PgPool;

use crate::domain::dm::{
    DirectMessageId, DirectMessageRepo, DirectMessageRoomId, DirectMessageRoomRepo,
    DmMessageCursor, DmPartner, DmRoomAccess, DmRoomSummary, NewDmMedia, RoomMembers, StoredDmMedia,
    StoredDmMessage, StoredDmMessagesPage, dm_send_log_detail,
};
use crate::domain::error::{DomainError, DomainResult};
use crate::domain::media::MediaKind;
use crate::domain::user::{UserId, UserType};
use crate::domain::user_operation_log::UserOperation;
use crate::infra::db_err;

pub struct PgDmRepo {
    pool: PgPool,
}

impl PgDmRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    async fn load_media_map(
        &self,
        message_ids: &[i64],
    ) -> DomainResult<HashMap<i64, Vec<StoredDmMedia>>> {
        if message_ids.is_empty() {
            return Ok(HashMap::new());
        }
        let rows: Vec<(i64, i32, i32, String)> = sqlx::query_as(
            "SELECT direct_message_id, sort_order, file_kind, file_url
               FROM direct_message_media_files
              WHERE direct_message_id = ANY($1::bigint[])
              ORDER BY direct_message_id, sort_order ASC",
        )
        .bind(message_ids)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;

        let mut map: HashMap<i64, Vec<StoredDmMedia>> = HashMap::new();
        for (mid, sort_order, file_kind, file_url) in rows {
            map.entry(mid).or_default().push(StoredDmMedia {
                sort_order,
                file_kind: MediaKind::try_from(file_kind)?,
                storage_path: file_url,
            });
        }
        Ok(map)
    }
}

#[derive(sqlx::FromRow)]
struct RoomListRow {
    direct_message_room_id: i64,
    partner_id: i64,
    partner_display_name: String,
    partner_user_type: i32,
    partner_icon_url: Option<String>,
    partner_is_deleted: bool,
    partner_user_status: i32,
    last_message_body: Option<String>,
    last_message_media_kind: Option<i32>,
    last_message_at: Option<DateTime<Utc>>,
    last_message_sender_id: Option<i64>,
    unread_count: i64,
}

#[derive(sqlx::FromRow)]
struct RoomAccessRow {
    direct_message_room_id: i64,
    member1_id: i64,
    member2_id: i64,
    partner_id: i64,
    partner_display_name: String,
    partner_user_type: i32,
    partner_icon_url: Option<String>,
    partner_is_deleted: bool,
    partner_user_status: i32,
}

impl RoomAccessRow {
    fn into_access(self) -> DomainResult<DmRoomAccess> {
        let members = RoomMembers::new(UserId(self.member1_id), UserId(self.member2_id))?;
        Ok(DmRoomAccess {
            room_id: DirectMessageRoomId(self.direct_message_room_id),
            members,
            partner: DmPartner {
                user_id: UserId(self.partner_id),
                display_name: self.partner_display_name,
                user_type: UserType::try_from(self.partner_user_type)?,
                icon_url: self.partner_icon_url,
                is_deleted: self.partner_is_deleted,
                can_send: DmPartner::can_send_to(
                    self.partner_is_deleted,
                    self.partner_user_status != 1,
                ),
            },
        })
    }
}

#[derive(sqlx::FromRow)]
struct PartnerProfileRow {
    user_id: i64,
    display_name: String,
    user_type: i32,
    icon_url: Option<String>,
    is_deleted: bool,
    user_status: i32,
}

#[derive(sqlx::FromRow)]
struct MessageRow {
    direct_message_id: i64,
    direct_message_room_id: i64,
    sender_id: i64,
    message_body: Option<String>,
    sent_at: DateTime<Utc>,
    is_read: bool,
}

#[async_trait]
impl DirectMessageRoomRepo for PgDmRepo {
    async fn list_rooms_for_user(&self, user_id: UserId) -> DomainResult<Vec<DmRoomSummary>> {
        let rows = sqlx::query_as::<_, RoomListRow>(
            "SELECT r.direct_message_room_id,
                    pu.user_id AS partner_id,
                    COALESCE(ppr.display_name, '') AS partner_display_name,
                    pu.user_type AS partner_user_type,
                    ppr.icon_url AS partner_icon_url,
                    pu.is_deleted AS partner_is_deleted,
                    pg.user_status AS partner_user_status,
                    lm.message_body AS last_message_body,
                    lm.first_file_kind AS last_message_media_kind,
                    COALESCE(lm.sent_at, r.last_message_at) AS last_message_at,
                    lm.sender_id AS last_message_sender_id,
                    (
                        SELECT COUNT(*)::BIGINT
                          FROM direct_messages udm
                         WHERE udm.direct_message_room_id = r.direct_message_room_id
                           AND udm.sender_id <> $1
                           AND udm.is_read = false
                           AND udm.is_deleted = false
                    ) AS unread_count
               FROM direct_message_rooms r
               JOIN users pu
                 ON pu.user_id = CASE WHEN r.member1_id = $1 THEN r.member2_id ELSE r.member1_id END
               JOIN google_accounts pg ON pg.google_account_id = pu.google_account_id
               LEFT JOIN profiles ppr ON ppr.user_id = pu.user_id
               LEFT JOIN LATERAL (
                   SELECT dm.message_body,
                          dm.sent_at,
                          dm.sender_id,
                          (
                              SELECT dmf.file_kind
                                FROM direct_message_media_files dmf
                               WHERE dmf.direct_message_id = dm.direct_message_id
                               ORDER BY dmf.sort_order ASC
                               LIMIT 1
                          ) AS first_file_kind
                     FROM direct_messages dm
                    WHERE dm.direct_message_room_id = r.direct_message_room_id
                      AND dm.is_deleted = false
                    ORDER BY dm.sent_at DESC, dm.direct_message_id DESC
                    LIMIT 1
               ) lm ON true
              WHERE (r.member1_id = $1 OR r.member2_id = $1)
                -- メッセージが 1 件も無い部屋(開いただけ)は一覧に出さない(product-specs/投稿とDM.md)
                AND lm.sent_at IS NOT NULL
              ORDER BY COALESCE(lm.sent_at, r.last_message_at, r.created_at) DESC,
                       r.direct_message_room_id DESC",
        )
        .bind(user_id.0)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;

        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            out.push(DmRoomSummary {
                room_id: DirectMessageRoomId(r.direct_message_room_id),
                partner: DmPartner {
                    user_id: UserId(r.partner_id),
                    display_name: r.partner_display_name,
                    user_type: UserType::try_from(r.partner_user_type)?,
                    icon_url: r.partner_icon_url,
                    is_deleted: r.partner_is_deleted,
                    can_send: DmPartner::can_send_to(
                        r.partner_is_deleted,
                        r.partner_user_status != 1,
                    ),
                },
                last_message_body: r.last_message_body,
                last_message_media_kind: r
                    .last_message_media_kind
                    .map(MediaKind::try_from)
                    .transpose()?,
                last_message_at: r.last_message_at,
                last_message_sender_id: r.last_message_sender_id.map(UserId),
                unread_count: r.unread_count,
            });
        }
        Ok(out)
    }

    async fn find_room_for_member(
        &self,
        room_id: DirectMessageRoomId,
        viewer_id: UserId,
    ) -> DomainResult<Option<DmRoomAccess>> {
        let row = sqlx::query_as::<_, RoomAccessRow>(
            "SELECT r.direct_message_room_id,
                    r.member1_id,
                    r.member2_id,
                    pu.user_id AS partner_id,
                    COALESCE(ppr.display_name, '') AS partner_display_name,
                    pu.user_type AS partner_user_type,
                    ppr.icon_url AS partner_icon_url,
                    pu.is_deleted AS partner_is_deleted,
                    pg.user_status AS partner_user_status
               FROM direct_message_rooms r
               JOIN users pu
                 ON pu.user_id = CASE WHEN r.member1_id = $2 THEN r.member2_id ELSE r.member1_id END
               JOIN google_accounts pg ON pg.google_account_id = pu.google_account_id
               LEFT JOIN profiles ppr ON ppr.user_id = pu.user_id
              WHERE r.direct_message_room_id = $1
                AND (r.member1_id = $2 OR r.member2_id = $2)",
        )
        .bind(room_id.0)
        .bind(viewer_id.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;

        row.map(RoomAccessRow::into_access).transpose()
    }

    async fn find_room_by_members(
        &self,
        members: RoomMembers,
        viewer_id: UserId,
    ) -> DomainResult<Option<DmRoomAccess>> {
        let row = sqlx::query_as::<_, RoomAccessRow>(
            "SELECT r.direct_message_room_id,
                    r.member1_id,
                    r.member2_id,
                    pu.user_id AS partner_id,
                    COALESCE(ppr.display_name, '') AS partner_display_name,
                    pu.user_type AS partner_user_type,
                    ppr.icon_url AS partner_icon_url,
                    pu.is_deleted AS partner_is_deleted,
                    pg.user_status AS partner_user_status
               FROM direct_message_rooms r
               JOIN users pu
                 ON pu.user_id = CASE WHEN r.member1_id = $3 THEN r.member2_id ELSE r.member1_id END
               JOIN google_accounts pg ON pg.google_account_id = pu.google_account_id
               LEFT JOIN profiles ppr ON ppr.user_id = pu.user_id
              WHERE r.member1_id = $1 AND r.member2_id = $2",
        )
        .bind(members.member1_id.0)
        .bind(members.member2_id.0)
        .bind(viewer_id.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;

        row.map(RoomAccessRow::into_access).transpose()
    }

    async fn find_partner_profile(&self, partner_id: UserId) -> DomainResult<Option<DmPartner>> {
        let row = sqlx::query_as::<_, PartnerProfileRow>(
            "SELECT u.user_id,
                    COALESCE(pr.display_name, '') AS display_name,
                    u.user_type,
                    pr.icon_url,
                    u.is_deleted,
                    g.user_status
               FROM users u
               JOIN google_accounts g ON g.google_account_id = u.google_account_id
               LEFT JOIN profiles pr ON pr.user_id = u.user_id
              WHERE u.user_id = $1",
        )
        .bind(partner_id.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;

        match row {
            None => Ok(None),
            Some(r) => Ok(Some(DmPartner {
                user_id: UserId(r.user_id),
                display_name: r.display_name,
                user_type: UserType::try_from(r.user_type)?,
                icon_url: r.icon_url,
                is_deleted: r.is_deleted,
                can_send: DmPartner::can_send_to(r.is_deleted, r.user_status != 1),
            })),
        }
    }

    async fn create_room(
        &self,
        members: RoomMembers,
        viewer_id: UserId,
        created_at: DateTime<Utc>,
    ) -> DomainResult<(DmRoomAccess, bool)> {
        let inserted: Option<(i64,)> = sqlx::query_as(
            "INSERT INTO direct_message_rooms (member1_id, member2_id, created_at)
             VALUES ($1, $2, $3)
             ON CONFLICT (member1_id, member2_id) DO NOTHING
             RETURNING direct_message_room_id",
        )
        .bind(members.member1_id.0)
        .bind(members.member2_id.0)
        .bind(created_at)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;

        let created = inserted.is_some();
        let access = self
            .find_room_by_members(members, viewer_id)
            .await?
            .ok_or_else(|| DomainError::Internal("作成した DM ルームの取得に失敗".into()))?;
        Ok((access, created))
    }
}

#[async_trait]
impl DirectMessageRepo for PgDmRepo {
    async fn list_messages(
        &self,
        room_id: DirectMessageRoomId,
        cursor: DmMessageCursor,
        limit: i64,
    ) -> DomainResult<StoredDmMessagesPage> {
        let fetch_limit = limit.saturating_add(1);
        let mut rows = match cursor {
            DmMessageCursor::After(aid) => sqlx::query_as::<_, MessageRow>(
                "SELECT direct_message_id,
                        direct_message_room_id,
                        sender_id,
                        message_body,
                        sent_at,
                        is_read
                   FROM direct_messages
                  WHERE direct_message_room_id = $1
                    AND is_deleted = false
                    AND direct_message_id > $2
                  ORDER BY direct_message_id ASC
                  LIMIT $3",
            )
            .bind(room_id.0)
            .bind(aid.0)
            .bind(fetch_limit)
            .fetch_all(&self.pool)
            .await
            .map_err(db_err)?,
            DmMessageCursor::Before(bid) => sqlx::query_as::<_, MessageRow>(
                "SELECT direct_message_id,
                        direct_message_room_id,
                        sender_id,
                        message_body,
                        sent_at,
                        is_read
                   FROM direct_messages
                  WHERE direct_message_room_id = $1
                    AND is_deleted = false
                    AND direct_message_id < $2
                  ORDER BY direct_message_id DESC
                  LIMIT $3",
            )
            .bind(room_id.0)
            .bind(bid.0)
            .bind(fetch_limit)
            .fetch_all(&self.pool)
            .await
            .map_err(db_err)?,
            DmMessageCursor::Latest => sqlx::query_as::<_, MessageRow>(
                "SELECT direct_message_id,
                        direct_message_room_id,
                        sender_id,
                        message_body,
                        sent_at,
                        is_read
                   FROM direct_messages
                  WHERE direct_message_room_id = $1
                    AND is_deleted = false
                  ORDER BY direct_message_id DESC
                  LIMIT $2",
            )
            .bind(room_id.0)
            .bind(fetch_limit)
            .fetch_all(&self.pool)
            .await
            .map_err(db_err)?,
        };

        let has_more = rows.len() > limit as usize;
        if has_more {
            rows.truncate(limit as usize);
        }
        // Latest / Before は新しい順に取得したのでチャット表示順(昇順)へ戻す(ADR-0100)
        if matches!(cursor, DmMessageCursor::Latest | DmMessageCursor::Before(_)) {
            rows.reverse();
        }

        let ids: Vec<i64> = rows.iter().map(|r| r.direct_message_id).collect();
        let mut media_map = self.load_media_map(&ids).await?;

        let messages = rows
            .into_iter()
            .map(|r| StoredDmMessage {
                message_id: DirectMessageId(r.direct_message_id),
                room_id: DirectMessageRoomId(r.direct_message_room_id),
                sender_id: UserId(r.sender_id),
                body: r.message_body,
                sent_at: r.sent_at,
                is_read: r.is_read,
                media: media_map.remove(&r.direct_message_id).unwrap_or_default(),
            })
            .collect();
        Ok(StoredDmMessagesPage { messages, has_more })
    }

    async fn mark_partner_messages_read(
        &self,
        room_id: DirectMessageRoomId,
        reader_id: UserId,
    ) -> DomainResult<u64> {
        let updated = sqlx::query(
            "UPDATE direct_messages
                SET is_read = true
              WHERE direct_message_room_id = $1
                AND sender_id <> $2
                AND is_read = false
                AND is_deleted = false",
        )
        .bind(room_id.0)
        .bind(reader_id.0)
        .execute(&self.pool)
        .await
        .map_err(db_err)?
        .rows_affected();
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
        let mut tx = self.pool.begin().await.map_err(db_err)?;

        // sd18-21〜23(ダイレクトメッセージDM): メッセージを登録する
        let (message_id,): (i64,) = sqlx::query_as(
            "INSERT INTO direct_messages
                 (direct_message_room_id, sender_id, message_body, sent_at, is_read, is_deleted)
             VALUES ($1, $2, $3, $4, false, false)
             RETURNING direct_message_id",
        )
        .bind(room_id.0)
        .bind(sender_id.0)
        .bind(body)
        .bind(sent_at)
        .fetch_one(&mut *tx)
        .await
        .map_err(db_err)?;

        // sd18-24〜26(写真・動画DM): 添付ファイルを登録する
        let mut stored_media = Vec::new();
        if let Some(m) = media {
            for (idx, path) in m.storage_paths.iter().enumerate() {
                let sort_order = (idx + 1) as i32;
                sqlx::query(
                    "INSERT INTO direct_message_media_files
                         (direct_message_id, sort_order, file_kind, file_url)
                     VALUES ($1, $2, $3, $4)",
                )
                .bind(message_id)
                .bind(sort_order)
                .bind(m.file_kind.code())
                .bind(path)
                .execute(&mut *tx)
                .await
                .map_err(db_err)?;
                stored_media.push(StoredDmMedia {
                    sort_order,
                    file_kind: m.file_kind,
                    storage_path: path.clone(),
                });
            }
        }

        // ダイレクトメッセージルームDM: 最終メッセージ日時を更新する(sd17 の並び順用)
        sqlx::query(
            "UPDATE direct_message_rooms
                SET last_message_at = GREATEST(COALESCE(last_message_at, $2), $2)
              WHERE direct_message_room_id = $1",
        )
        .bind(room_id.0)
        .bind(sent_at)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;

        // sd18-27〜29(ユーザー操作ログDM): 送信を記録する(種別 45)。送信と同じトランザクションに入れる(ADR-0086 形 1)
        sqlx::query(
            "INSERT INTO user_operation_logs (user_id, logged_at, operation, operation_detail)
             VALUES ($1, $2, $3, $4)",
        )
        .bind(sender_id.0)
        .bind(sent_at)
        .bind(UserOperation::SendDirectMessage.code())
        .bind(dm_send_log_detail(room_id, DirectMessageId(message_id)))
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;

        tx.commit().await.map_err(db_err)?;

        Ok(StoredDmMessage {
            message_id: DirectMessageId(message_id),
            room_id,
            sender_id,
            body: body.map(String::from),
            sent_at,
            is_read: false,
            media: stored_media,
        })
    }
}
