//! アカウントの登録(sd02-18〜23・82〜87)・削除(sd23-51〜104)・30 日以内の復活(sd02-34〜81)の PostgreSQL 実装。
//! どのメソッドも、作成・論理削除・復元と件数更新(ADR-0009・ADR-0011)を 1 トランザクションで行う(ADR-0086 形 1)。
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::PgPool;

use crate::domain::account_lifecycle::{
    AccountDeletionSummary, AccountLifecycleRepo, AccountRestoreSummary,
};
use crate::domain::department::DepartmentId;
use crate::domain::error::{DomainError, DomainResult};
use crate::domain::user::{NewUser, UserId};
use crate::infra::db_err;

/// 通知種別 10: イベントの中止(常に届く。er-diagram.md・product-specs/通知.md)。
const NOTIFICATION_KIND_EVENT_CANCELED: i32 = 10;
const MAX_NOTIFICATION_DETAIL_CHARS: usize = 500;

pub struct PgAccountLifecycleRepo {
    pool: PgPool,
}

impl PgAccountLifecycleRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct UpcomingParticipantRow {
    event_id: i64,
    user_id: i64,
    event_title: String,
}

#[async_trait]
impl AccountLifecycleRepo for PgAccountLifecycleRepo {
    async fn create_user_with_profile(
        &self,
        new_user: &NewUser,
        display_name: &str,
        department_id: Option<DepartmentId>,
    ) -> DomainResult<UserId> {
        let mut tx = self.pool.begin().await.map_err(db_err)?;

        // sd02-18〜20・82〜84(ユーザーDM): アカウントを登録する(世代番号・区分・学籍番号)
        let res: Result<(i64,), sqlx::Error> = sqlx::query_as(
            "INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at)
             VALUES ($1, $2, $3, $4, $5, $6)
             RETURNING user_id",
        )
        .bind(new_user.google_account_id.0)
        .bind(new_user.generation)
        .bind(new_user.user_type.code())
        .bind(&new_user.student_number)
        .bind(new_user.notify_on)
        .bind(new_user.created_at)
        .fetch_one(&mut *tx)
        .await;
        let user_id = match res {
            Ok((id,)) => id,
            Err(sqlx::Error::Database(db)) if db.code().as_deref() == Some("23505") => {
                return Err(DomainError::Conflict(
                    "登録が競合しました。もう一度お試しください".into(),
                ));
            }
            Err(e) => return Err(db_err(e)),
        };

        // sd02-21〜23・85〜87(プロフィールDM): プロフィールを作成する(氏名・学科ID)。
        // ここで失敗したら tx は commit されずに落ち、ユーザーの行も残らない
        sqlx::query(
            "INSERT INTO profiles (user_id, display_name, department_id)
             VALUES ($1, $2, $3)",
        )
        .bind(user_id)
        .bind(display_name)
        .bind(department_id.map(|d| d.0))
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;

        tx.commit().await.map_err(db_err)?;
        Ok(UserId(user_id))
    }

    async fn soft_delete_user_data(
        &self,
        user_id: UserId,
        deleted_at: DateTime<Utc>,
    ) -> DomainResult<AccountDeletionSummary> {
        let mut tx = self.pool.begin().await.map_err(db_err)?;
        let uid = user_id.0;

        // sd23-51〜53: 自分の投稿・コメントを論理削除する
        sqlx::query(
            "UPDATE posts
                SET is_deleted = true, deleted_at = $2
              WHERE author_id = $1 AND is_deleted = false",
        )
        .bind(uid)
        .bind(deleted_at)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;

        // sd23-54〜56・60〜62: 自分の投稿いいねを論理削除し、対象投稿のいいね数を減らす(ADR-0011・ADR-0047)
        sqlx::query(
            "WITH deleted_likes AS (
                 UPDATE post_likes
                    SET is_deleted = true, deleted_at = $2
                  WHERE user_id = $1 AND is_deleted = false
              RETURNING post_id
             )
             UPDATE posts p
                SET like_count = GREATEST(p.like_count - 1, 0)
               FROM deleted_likes d
              WHERE p.post_id = d.post_id",
        )
        .bind(uid)
        .bind(deleted_at)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;

        // sd23-54〜56・63〜65: 自分のイベントいいねを論理削除し、対象イベントのいいね数を減らす
        sqlx::query(
            "WITH deleted_likes AS (
                 UPDATE event_likes
                    SET is_deleted = true, deleted_at = $2
                  WHERE user_id = $1 AND is_deleted = false
              RETURNING event_id
             )
             UPDATE events e
                SET like_count = GREATEST(e.like_count - 1, 0)
               FROM deleted_likes d
              WHERE e.event_id = d.event_id",
        )
        .bind(uid)
        .bind(deleted_at)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;

        // sd23-57〜59・60〜62: 自分の投稿共有を論理削除し、対象投稿の共有数を減らす
        sqlx::query(
            "WITH deleted_shares AS (
                 UPDATE post_shares
                    SET is_deleted = true, deleted_at = $2
                  WHERE user_id = $1 AND is_deleted = false
              RETURNING post_id
             )
             UPDATE posts p
                SET share_count = GREATEST(p.share_count - 1, 0)
               FROM deleted_shares d
              WHERE p.post_id = d.post_id",
        )
        .bind(uid)
        .bind(deleted_at)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;

        // sd23-57〜59・63〜65: 自分のイベント共有を論理削除し、対象イベントの共有数を減らす
        sqlx::query(
            "WITH deleted_shares AS (
                 UPDATE event_shares
                    SET is_deleted = true, deleted_at = $2
                  WHERE user_id = $1 AND is_deleted = false
              RETURNING event_id
             )
             UPDATE events e
                SET share_count = GREATEST(e.share_count - 1, 0)
               FROM deleted_shares d
              WHERE e.event_id = d.event_id",
        )
        .bind(uid)
        .bind(deleted_at)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;

        // sd23-66〜68: 自分のアンケート投票を論理削除する
        sqlx::query(
            "UPDATE poll_votes
                SET is_deleted = true, deleted_at = $2
              WHERE user_id = $1 AND is_deleted = false",
        )
        .bind(uid)
        .bind(deleted_at)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;

        // sd23-69〜71: 自分のダイレクトメッセージを論理削除する
        sqlx::query(
            "UPDATE direct_messages
                SET is_deleted = true, deleted_at = $2
              WHERE sender_id = $1 AND is_deleted = false",
        )
        .bind(uid)
        .bind(deleted_at)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;

        // sd23-72〜77: 自分が主催する開催前で未中止のイベントの参加者(参加状態=1、削除中/停止中を除く)に中止を通知
        let participants = sqlx::query_as::<_, UpcomingParticipantRow>(
            "SELECT ep.event_id, ep.user_id, e.event_title
               FROM event_participations ep
               JOIN events e ON e.event_id = ep.event_id
               JOIN users u ON u.user_id = ep.user_id
               JOIN google_accounts g ON g.google_account_id = u.google_account_id
              WHERE e.organizer_id = $1
                AND e.is_deleted = false
                AND e.event_status = 1
                AND e.starts_at > $2
                AND ep.is_deleted = false
                AND ep.participation_status = 1
                AND ep.user_id <> $1
                AND u.is_deleted = false
                AND g.user_status = 1",
        )
        .bind(uid)
        .bind(deleted_at)
        .fetch_all(&mut *tx)
        .await
        .map_err(db_err)?;

        let mut notified: u64 = 0;
        for row in participants {
            let detail: String =
                format!("「{}」が主催者の退会により中止になりました", row.event_title)
                    .chars()
                    .take(MAX_NOTIFICATION_DETAIL_CHARS)
                    .collect();
            sqlx::query(
                "INSERT INTO notifications
                     (to_user_id, actor_user_id, event_id, notification_kind, notification_detail, created_at)
                 VALUES ($1, $2, $3, $4, $5, $6)",
            )
            .bind(row.user_id)
            .bind(uid)
            .bind(row.event_id)
            .bind(NOTIFICATION_KIND_EVENT_CANCELED)
            .bind(&detail)
            .bind(deleted_at)
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
            notified += 1;
        }

        // sd23-78〜80: 自分が主催するイベントを論理削除する
        sqlx::query(
            "UPDATE events
                SET is_deleted = true, deleted_at = $2
              WHERE organizer_id = $1 AND is_deleted = false",
        )
        .bind(uid)
        .bind(deleted_at)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;

        // sd23-81〜83: 自分のイベント参加と、自分のイベントへのイベント参加を論理削除する
        sqlx::query(
            "UPDATE event_participations
                SET is_deleted = true, deleted_at = $2
              WHERE is_deleted = false
                AND (user_id = $1
                     OR event_id IN (SELECT event_id FROM events WHERE organizer_id = $1))",
        )
        .bind(uid)
        .bind(deleted_at)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;

        // sd23-84〜86: 自分のイベントのお知らせを論理削除する
        sqlx::query(
            "UPDATE event_announcements
                SET is_deleted = true, deleted_at = $2
              WHERE is_deleted = false
                AND (author_id = $1
                     OR event_id IN (SELECT event_id FROM events WHERE organizer_id = $1))",
        )
        .bind(uid)
        .bind(deleted_at)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;

        // sd23-87〜89: 自分の質問・回答と、自分のイベントへの質問・回答を論理削除する
        sqlx::query(
            "UPDATE event_questions
                SET is_deleted = true, deleted_at = $2
              WHERE is_deleted = false
                AND (author_id = $1
                     OR event_id IN (SELECT event_id FROM events WHERE organizer_id = $1))",
        )
        .bind(uid)
        .bind(deleted_at)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;

        // sd23-90〜92: ユーザー予定を論理削除する
        sqlx::query(
            "UPDATE user_schedules
                SET is_deleted = true, deleted_at = $2
              WHERE user_id = $1 AND is_deleted = false",
        )
        .bind(uid)
        .bind(deleted_at)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;

        // sd23-93〜98: フォロー・フォロワーの関係を論理削除し、相手のフォロー数・フォロワー数を減らす
        sqlx::query(
            "WITH deleted_following AS (
                 UPDATE follows
                    SET is_deleted = true, deleted_at = $2
                  WHERE follower_id = $1 AND is_deleted = false
              RETURNING followee_id
             )
             UPDATE profiles p
                SET follower_count = GREATEST(p.follower_count - 1, 0)
               FROM deleted_following d
              WHERE p.user_id = d.followee_id",
        )
        .bind(uid)
        .bind(deleted_at)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;

        sqlx::query(
            "WITH deleted_followers AS (
                 UPDATE follows
                    SET is_deleted = true, deleted_at = $2
                  WHERE followee_id = $1 AND is_deleted = false
              RETURNING follower_id
             )
             UPDATE profiles p
                SET following_count = GREATEST(p.following_count - 1, 0)
               FROM deleted_followers d
              WHERE p.user_id = d.follower_id",
        )
        .bind(uid)
        .bind(deleted_at)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;

        // sd23-99〜101: profiles の is_deleted/deleted_at はマイグレーション 0018(ADR-0052) で廃止し、users.is_deleted に統一。

        // sd23-102〜104: アカウントを論理削除する
        sqlx::query(
            "UPDATE users
                SET is_deleted = true, deleted_at = $2
              WHERE user_id = $1 AND is_deleted = false",
        )
        .bind(uid)
        .bind(deleted_at)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;

        tx.commit().await.map_err(db_err)?;
        Ok(AccountDeletionSummary { canceled_event_notifications: notified })
    }

    async fn restore_user_data(
        &self,
        user_id: UserId,
        deleted_at: DateTime<Utc>,
    ) -> DomainResult<AccountRestoreSummary> {
        let mut tx = self.pool.begin().await.map_err(db_err)?;
        let uid = user_id.0;

        // sd02-34〜36: アカウント削除で消した投稿・コメントを元に戻す(削除日時一致のみ)。
        // まず親投稿(reply_to_id IS NULL)を戻し、続けて親投稿が未削除のコメントだけを戻す(#152 台帳 23)
        let restored_top_posts = sqlx::query(
            "UPDATE posts
                SET is_deleted = false, deleted_at = NULL
              WHERE author_id = $1 AND reply_to_id IS NULL AND is_deleted = true AND deleted_at = $2",
        )
        .bind(uid)
        .bind(deleted_at)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?
        .rows_affected();

        let restored_comments = sqlx::query(
            "UPDATE posts c
                SET is_deleted = false, deleted_at = NULL
              WHERE c.author_id = $1
                AND c.reply_to_id IS NOT NULL
                AND c.is_deleted = true
                AND c.deleted_at = $2
                AND EXISTS (SELECT 1 FROM posts p
                             WHERE p.post_id = c.reply_to_id AND p.is_deleted = false)",
        )
        .bind(uid)
        .bind(deleted_at)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?
        .rows_affected();

        let restored_posts = restored_top_posts + restored_comments;

        // sd02-55〜57: 主催していたイベントを元に戻す。
        // 下のいいね・共有・参加などが「相手のイベントが削除中でないか」を見るので、図の順より先に戻す
        sqlx::query(
            "UPDATE events
                SET is_deleted = false, deleted_at = NULL
              WHERE organizer_id = $1 AND is_deleted = true AND deleted_at = $2",
        )
        .bind(uid)
        .bind(deleted_at)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;

        // ここから下は、相手(投稿・イベント・ほかのユーザー)が削除中の行を戻さない(#152 台帳 23)。
        // 相手の件数は戻した行の数だけ増やす。本人のフォロー数・フォロワー数は、戻さなかった関係の分を減らす(下のフォローの段)。

        // sd02-37〜39・43〜45: 投稿いいねを元に戻し、対象投稿のいいね数を増やす(削除中の投稿へのいいねは戻さない)
        sqlx::query(
            "WITH restored_likes AS (
                 UPDATE post_likes l
                    SET is_deleted = false, deleted_at = NULL
                  WHERE l.user_id = $1 AND l.is_deleted = true AND l.deleted_at = $2
                    AND EXISTS (SELECT 1 FROM posts p
                                 WHERE p.post_id = l.post_id AND p.is_deleted = false)
              RETURNING post_id
             )
             UPDATE posts p
                SET like_count = p.like_count + 1
               FROM restored_likes r
              WHERE p.post_id = r.post_id",
        )
        .bind(uid)
        .bind(deleted_at)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;

        // sd02-37〜39・46〜48: イベントいいねを元に戻し、対象イベントのいいね数を増やす(削除中のイベントへは戻さない)
        sqlx::query(
            "WITH restored_likes AS (
                 UPDATE event_likes l
                    SET is_deleted = false, deleted_at = NULL
                  WHERE l.user_id = $1 AND l.is_deleted = true AND l.deleted_at = $2
                    AND EXISTS (SELECT 1 FROM events e
                                 WHERE e.event_id = l.event_id AND e.is_deleted = false)
              RETURNING event_id
             )
             UPDATE events e
                SET like_count = e.like_count + 1
               FROM restored_likes r
              WHERE e.event_id = r.event_id",
        )
        .bind(uid)
        .bind(deleted_at)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;

        // sd02-40〜42・43〜45: 投稿共有を元に戻し、対象投稿の共有数を増やす(削除中の投稿へは戻さない)
        sqlx::query(
            "WITH restored_shares AS (
                 UPDATE post_shares s
                    SET is_deleted = false, deleted_at = NULL
                  WHERE s.user_id = $1 AND s.is_deleted = true AND s.deleted_at = $2
                    AND EXISTS (SELECT 1 FROM posts p
                                 WHERE p.post_id = s.post_id AND p.is_deleted = false)
              RETURNING post_id
             )
             UPDATE posts p
                SET share_count = p.share_count + 1
               FROM restored_shares r
              WHERE p.post_id = r.post_id",
        )
        .bind(uid)
        .bind(deleted_at)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;

        // sd02-40〜42・46〜48: イベント共有を元に戻し、対象イベントの共有数を増やす(削除中のイベントへは戻さない)
        sqlx::query(
            "WITH restored_shares AS (
                 UPDATE event_shares s
                    SET is_deleted = false, deleted_at = NULL
                  WHERE s.user_id = $1 AND s.is_deleted = true AND s.deleted_at = $2
                    AND EXISTS (SELECT 1 FROM events e
                                 WHERE e.event_id = s.event_id AND e.is_deleted = false)
              RETURNING event_id
             )
             UPDATE events e
                SET share_count = e.share_count + 1
               FROM restored_shares r
              WHERE e.event_id = r.event_id",
        )
        .bind(uid)
        .bind(deleted_at)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;

        // sd02-49〜51: アンケート投票を元に戻す(削除中の投稿への投票は戻さない)
        sqlx::query(
            "UPDATE poll_votes pv
                SET is_deleted = false, deleted_at = NULL
              WHERE pv.user_id = $1 AND pv.is_deleted = true AND pv.deleted_at = $2
                AND EXISTS (SELECT 1 FROM posts p
                             WHERE p.post_id = pv.post_id AND p.is_deleted = false)",
        )
        .bind(uid)
        .bind(deleted_at)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;

        // sd02-52〜54: ダイレクトメッセージを元に戻す(相手ユーザーが削除中の部屋の DM は戻さない)
        sqlx::query(
            "UPDATE direct_messages dm
                SET is_deleted = false, deleted_at = NULL
               FROM direct_message_rooms r
               JOIN users peer
                 ON peer.user_id = CASE WHEN r.member1_id = $1 THEN r.member2_id ELSE r.member1_id END
              WHERE dm.direct_message_room_id = r.direct_message_room_id
                AND dm.sender_id = $1
                AND dm.is_deleted = true
                AND dm.deleted_at = $2
                AND peer.is_deleted = false",
        )
        .bind(uid)
        .bind(deleted_at)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;

        // sd02-58〜60: イベント参加を元に戻す。
        // 自分の参加は相手のイベントが削除中でないときだけ、自分のイベントへの他の人の参加はその人が削除中でないときだけ戻す
        sqlx::query(
            "UPDATE event_participations ep
                SET is_deleted = false, deleted_at = NULL
              WHERE ep.is_deleted = true AND ep.deleted_at = $2
                AND ((ep.user_id = $1
                      AND EXISTS (SELECT 1 FROM events e
                                   WHERE e.event_id = ep.event_id AND e.is_deleted = false))
                  OR (ep.event_id IN (SELECT event_id FROM events WHERE organizer_id = $1)
                      AND EXISTS (SELECT 1 FROM users u
                                   WHERE u.user_id = ep.user_id AND u.is_deleted = false)))",
        )
        .bind(uid)
        .bind(deleted_at)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;

        // sd02-61〜63: 主催していたイベントのお知らせを元に戻す(参加と同じく、相手が削除中の行は戻さない)
        sqlx::query(
            "UPDATE event_announcements a
                SET is_deleted = false, deleted_at = NULL
              WHERE a.is_deleted = true AND a.deleted_at = $2
                AND ((a.author_id = $1
                      AND EXISTS (SELECT 1 FROM events e
                                   WHERE e.event_id = a.event_id AND e.is_deleted = false))
                  OR (a.event_id IN (SELECT event_id FROM events WHERE organizer_id = $1)
                      AND EXISTS (SELECT 1 FROM users u
                                   WHERE u.user_id = a.author_id AND u.is_deleted = false)))",
        )
        .bind(uid)
        .bind(deleted_at)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;

        // sd02-64〜66: 質問・回答を元に戻す(参加と同じく、相手が削除中の行は戻さない)
        sqlx::query(
            "UPDATE event_questions q
                SET is_deleted = false, deleted_at = NULL
              WHERE q.is_deleted = true AND q.deleted_at = $2
                AND ((q.author_id = $1
                      AND EXISTS (SELECT 1 FROM events e
                                   WHERE e.event_id = q.event_id AND e.is_deleted = false))
                  OR (q.event_id IN (SELECT event_id FROM events WHERE organizer_id = $1)
                      AND EXISTS (SELECT 1 FROM users u
                                   WHERE u.user_id = q.author_id AND u.is_deleted = false)))",
        )
        .bind(uid)
        .bind(deleted_at)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;

        // sd02-67〜69: ユーザー予定を元に戻す
        sqlx::query(
            "UPDATE user_schedules
                SET is_deleted = false, deleted_at = NULL
              WHERE user_id = $1 AND is_deleted = true AND deleted_at = $2",
        )
        .bind(uid)
        .bind(deleted_at)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;

        // sd02-70〜75: フォロー・フォロワーの関係を元に戻し、相手のフォロー数・フォロワー数を増やす。
        // 相手が削除中の関係は戻さず、相手の件数も増やさない
        sqlx::query(
            "WITH restored_following AS (
                 UPDATE follows f
                    SET is_deleted = false, deleted_at = NULL
                  WHERE f.follower_id = $1 AND f.is_deleted = true AND f.deleted_at = $2
                    AND EXISTS (SELECT 1 FROM users u
                                 WHERE u.user_id = f.followee_id AND u.is_deleted = false)
              RETURNING followee_id
             )
             UPDATE profiles p
                SET follower_count = p.follower_count + 1
               FROM restored_following r
              WHERE p.user_id = r.followee_id",
        )
        .bind(uid)
        .bind(deleted_at)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;

        sqlx::query(
            "WITH restored_followers AS (
                 UPDATE follows f
                    SET is_deleted = false, deleted_at = NULL
                  WHERE f.followee_id = $1 AND f.is_deleted = true AND f.deleted_at = $2
                    AND EXISTS (SELECT 1 FROM users u
                                 WHERE u.user_id = f.follower_id AND u.is_deleted = false)
              RETURNING follower_id
             )
             UPDATE profiles p
                SET following_count = p.following_count + 1
               FROM restored_followers r
              WHERE p.user_id = r.follower_id",
        )
        .bind(uid)
        .bind(deleted_at)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;

        // 本人の件数は削除のときに減らしていないので、戻さなかった関係(相手が削除中で、本人の削除日時のまま
        // 削除中に残った行)の分だけ本人のフォロー数・フォロワー数を減らし、行と件数をそろえる(ADR-0011)
        sqlx::query(
            "UPDATE profiles p
                SET following_count = GREATEST(p.following_count - (
                        SELECT count(*) FROM follows f
                         WHERE f.follower_id = $1 AND f.is_deleted = true AND f.deleted_at = $2), 0),
                    follower_count = GREATEST(p.follower_count - (
                        SELECT count(*) FROM follows f
                         WHERE f.followee_id = $1 AND f.is_deleted = true AND f.deleted_at = $2), 0)
              WHERE p.user_id = $1",
        )
        .bind(uid)
        .bind(deleted_at)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;

        // sd02-76〜78: profiles はマイグレーション 0018(ADR-0052) で削除フラグを持たず users に統一。

        // sd02-79〜81: アカウントを元に戻す
        sqlx::query(
            "UPDATE users
                SET is_deleted = false, deleted_at = NULL
              WHERE user_id = $1 AND is_deleted = true AND deleted_at = $2",
        )
        .bind(uid)
        .bind(deleted_at)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;

        tx.commit().await.map_err(db_err)?;
        Ok(AccountRestoreSummary { restored_posts })
    }
}
