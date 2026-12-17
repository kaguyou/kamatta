//! 通報DM と sd26 対応トランザクションの PostgreSQL 実装。
//! ADR-0050(停止は google_accounts)・ADR-0051(管理者操作ログ)・ADR-0053(通報 6 表)・ADR-0086(1 Tx)。
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::{PgPool, Postgres, Transaction};

use crate::domain::admin_browsing::AdminUserState;
use crate::domain::admin_event::format_event_place;
use crate::domain::admin_operation_log::AdminOperation;
use crate::domain::auto_login_token::AdminId;
use crate::domain::error::{DomainError, DomainResult};
use crate::domain::google_account::{GoogleAccountId, UserStatus};
use crate::domain::media::MediaKind;
use crate::domain::post::{PostId, PostVisibility, StoredPostMedia};
use crate::domain::report::{
    LockedReportForAction, ReportActionTx, ReportDirectMessageTarget, ReportEventTarget, ReportId,
    ReportListItem, ReportQuestionTarget, ReportReason, ReportRepo, ReportReporterInfo,
    ReportStatus, ReportStatusFilter, ReportTargetType, ReportUserTarget, StoredReportDetail,
    StoredReportPostTarget, StoredReportTargetDetail,
};
use crate::domain::user::{UserId, UserType};
use crate::infra::db_err;

pub struct PgReportRepo {
    pool: PgPool,
}

impl PgReportRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct ReportListRow {
    report_id: i64,
    reporter_id: i64,
    reporter_display_name: Option<String>,
    report_reason: i32,
    report_detail: Option<String>,
    reported_at: DateTime<Utc>,
    report_status: i32,
    action_detail: Option<String>,
    post_id: Option<i64>,
    post_body: Option<String>,
    post_author_id: Option<i64>,
    post_author_name: Option<String>,
    event_id: Option<i64>,
    event_title: Option<String>,
    event_organizer_id: Option<i64>,
    event_organizer_name: Option<String>,
    reported_user_id: Option<i64>,
    reported_user_name: Option<String>,
    reported_user_email: Option<String>,
    question_id: Option<i64>,
    question_body: Option<String>,
    question_author_id: Option<i64>,
    question_author_name: Option<String>,
    direct_message_id: Option<i64>,
    dm_body: Option<String>,
    dm_sender_id: Option<i64>,
    dm_sender_name: Option<String>,
}

fn truncate_summary(text: &str, max_chars: usize) -> String {
    let mut chars = text.chars();
    let head: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() { format!("{head}…") } else { head }
}

impl TryFrom<ReportListRow> for ReportListItem {
    type Error = DomainError;

    fn try_from(r: ReportListRow) -> Result<Self, Self::Error> {
        let reason = ReportReason::try_from(r.report_reason)?;
        let status = ReportStatus::try_from(r.report_status)?;

        let (target_type, target_id, target_summary, target_user_id, target_user_display_name) =
            if let (Some(pid), Some(uid)) = (r.post_id, r.post_author_id) {
                (
                    ReportTargetType::Post,
                    pid,
                    truncate_summary(r.post_body.as_deref().unwrap_or(""), 60),
                    UserId(uid),
                    r.post_author_name,
                )
            } else if let (Some(eid), Some(uid)) = (r.event_id, r.event_organizer_id) {
                (
                    ReportTargetType::Event,
                    eid,
                    truncate_summary(r.event_title.as_deref().unwrap_or(""), 60),
                    UserId(uid),
                    r.event_organizer_name,
                )
            } else if let Some(uid) = r.reported_user_id {
                let summary = r
                    .reported_user_name
                    .clone()
                    .or_else(|| r.reported_user_email.clone())
                    .unwrap_or_else(|| format!("ユーザー #{uid}"));
                (
                    ReportTargetType::User,
                    uid,
                    truncate_summary(&summary, 60),
                    UserId(uid),
                    r.reported_user_name,
                )
            } else if let (Some(qid), Some(uid)) = (r.question_id, r.question_author_id) {
                (
                    ReportTargetType::Question,
                    qid,
                    truncate_summary(r.question_body.as_deref().unwrap_or(""), 60),
                    UserId(uid),
                    r.question_author_name,
                )
            } else if let (Some(dmid), Some(uid)) = (r.direct_message_id, r.dm_sender_id) {
                let summary = r
                    .dm_body
                    .as_deref()
                    .filter(|b| !b.is_empty())
                    .map(|b| truncate_summary(b, 60))
                    .unwrap_or_else(|| "（添付のみ）".to_string());
                (ReportTargetType::DirectMessage, dmid, summary, UserId(uid), r.dm_sender_name)
            } else {
                return Err(DomainError::Internal(format!(
                    "reports.report_id={} に紐づく通報対象サブタイプが見つからない",
                    r.report_id
                )));
            };

        Ok(Self {
            report_id: ReportId(r.report_id),
            target_type,
            target_id,
            target_summary,
            target_user_id,
            target_user_display_name,
            reporter_id: UserId(r.reporter_id),
            reporter_display_name: r.reporter_display_name,
            reason: reason.code(),
            reason_label: reason.label().to_string(),
            detail: r.report_detail,
            reported_at: r.reported_at,
            status,
            action_detail: r.action_detail,
        })
    }
}

#[derive(sqlx::FromRow)]
struct ReportHeaderRow {
    report_id: i64,
    reporter_id: i64,
    reporter_display_name: Option<String>,
    reporter_email: String,
    report_reason: i32,
    report_detail: Option<String>,
    reported_at: DateTime<Utc>,
    report_status: i32,
    action_detail: Option<String>,
    post_id: Option<i64>,
    event_id: Option<i64>,
    reported_user_id: Option<i64>,
    question_id: Option<i64>,
    direct_message_id: Option<i64>,
}

#[derive(sqlx::FromRow)]
struct PostTargetRow {
    post_id: i64,
    reply_to_id: Option<i64>,
    author_id: i64,
    author_display_name: Option<String>,
    author_user_status: i32,
    author_is_deleted: bool,
    post_body: String,
    post_place: Option<String>,
    visibility: i32,
    posted_at: DateTime<Utc>,
    updated_at: Option<DateTime<Utc>>,
    is_deleted: bool,
    deleted_at: Option<DateTime<Utc>>,
}

#[derive(sqlx::FromRow)]
struct PostMediaRow {
    sort_order: i32,
    file_kind: i32,
    file_url: String,
}

#[derive(sqlx::FromRow)]
struct EventTargetRow {
    event_id: i64,
    organizer_id: i64,
    organizer_display_name: String,
    organizer_user_status: i32,
    organizer_is_deleted: bool,
    event_title: String,
    starts_at: DateTime<Utc>,
    ends_at: DateTime<Utc>,
    venue_type: i32,
    building_name: Option<String>,
    floor_number: Option<i32>,
    facility_name: Option<String>,
    event_place: Option<String>,
    description: Option<String>,
    event_status: i32,
    cancel_reason: Option<String>,
    is_deleted: bool,
    deleted_at: Option<DateTime<Utc>>,
}

#[derive(sqlx::FromRow)]
struct UserTargetRow {
    user_id: i64,
    display_name: Option<String>,
    google_email: String,
    user_type: i32,
    student_number: Option<String>,
    generation: i32,
    college: Option<String>,
    department_name: Option<String>,
    grade: Option<i32>,
    user_status: i32,
    is_deleted: bool,
    suspend_reason: Option<String>,
    suspended_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
}

#[derive(sqlx::FromRow)]
struct QuestionTargetRow {
    question_id: i64,
    event_id: i64,
    event_title: String,
    author_id: i64,
    author_display_name: Option<String>,
    author_user_status: i32,
    author_is_deleted: bool,
    reply_to_id: Option<i64>,
    question_body: String,
    posted_at: DateTime<Utc>,
    is_deleted: bool,
    deleted_at: Option<DateTime<Utc>>,
}

#[derive(sqlx::FromRow)]
struct DirectMessageTargetRow {
    direct_message_id: i64,
    direct_message_room_id: i64,
    sender_id: i64,
    sender_display_name: Option<String>,
    sender_user_status: i32,
    sender_is_deleted: bool,
    message_body: Option<String>,
    sent_at: DateTime<Utc>,
    is_deleted: bool,
    deleted_at: Option<DateTime<Utc>>,
}

#[derive(sqlx::FromRow)]
struct LockedReportRow {
    report_id: i64,
    report_status: i32,
    post_id: Option<i64>,
    post_is_deleted: Option<bool>,
    post_author_id: Option<i64>,
    event_id: Option<i64>,
    event_is_deleted: Option<bool>,
    event_organizer_id: Option<i64>,
    reported_user_id: Option<i64>,
    reported_user_is_deleted: Option<bool>,
    question_id: Option<i64>,
    question_is_deleted: Option<bool>,
    question_author_id: Option<i64>,
    direct_message_id: Option<i64>,
    dm_is_deleted: Option<bool>,
    dm_sender_id: Option<i64>,
}

#[derive(sqlx::FromRow)]
struct TargetUserAccountRow {
    google_account_id: i64,
    user_status: i32,
}

pub struct PgReportActionTx {
    tx: Transaction<'static, Postgres>,
}

#[async_trait]
impl ReportActionTx for PgReportActionTx {
    async fn lock_report(
        &mut self,
        report_id: ReportId,
    ) -> DomainResult<Option<LockedReportForAction>> {
        // FOR UPDATE OF r で reports 行のみ排他ロックし、二重対応・同時対応を直列化する(ADR-0086)
        let row = sqlx::query_as::<_, LockedReportRow>(
            "SELECT r.report_id,
                    r.report_status,
                    pr.post_id,
                    p.is_deleted AS post_is_deleted,
                    p.author_id AS post_author_id,
                    er.event_id,
                    e.is_deleted AS event_is_deleted,
                    e.organizer_id AS event_organizer_id,
                    ur.reported_user_id,
                    ru.is_deleted AS reported_user_is_deleted,
                    qr.question_id,
                    eq.is_deleted AS question_is_deleted,
                    eq.author_id AS question_author_id,
                    dmr.direct_message_id,
                    dm.is_deleted AS dm_is_deleted,
                    dm.sender_id AS dm_sender_id
               FROM reports r
               LEFT JOIN post_reports pr ON pr.report_id = r.report_id
               LEFT JOIN posts p ON p.post_id = pr.post_id
               LEFT JOIN event_reports er ON er.report_id = r.report_id
               LEFT JOIN events e ON e.event_id = er.event_id
               LEFT JOIN user_reports ur ON ur.report_id = r.report_id
               LEFT JOIN users ru ON ru.user_id = ur.reported_user_id
               LEFT JOIN question_reports qr ON qr.report_id = r.report_id
               LEFT JOIN event_questions eq ON eq.question_id = qr.question_id
               LEFT JOIN direct_message_reports dmr ON dmr.report_id = r.report_id
               LEFT JOIN direct_messages dm ON dm.direct_message_id = dmr.direct_message_id
              WHERE r.report_id = $1
                FOR UPDATE OF r",
        )
        .bind(report_id.0)
        .fetch_optional(&mut *self.tx)
        .await
        .map_err(db_err)?;

        let Some(r) = row else {
            return Ok(None);
        };
        let status = ReportStatus::try_from(r.report_status)?;
        let (target_type, target_id, target_is_deleted, target_user_id) =
            if let (Some(pid), Some(uid)) = (r.post_id, r.post_author_id) {
                (ReportTargetType::Post, pid, r.post_is_deleted.unwrap_or(false), UserId(uid))
            } else if let (Some(eid), Some(uid)) = (r.event_id, r.event_organizer_id) {
                (ReportTargetType::Event, eid, r.event_is_deleted.unwrap_or(false), UserId(uid))
            } else if let Some(uid) = r.reported_user_id {
                (
                    ReportTargetType::User,
                    uid,
                    r.reported_user_is_deleted.unwrap_or(false),
                    UserId(uid),
                )
            } else if let (Some(qid), Some(uid)) = (r.question_id, r.question_author_id) {
                (
                    ReportTargetType::Question,
                    qid,
                    r.question_is_deleted.unwrap_or(false),
                    UserId(uid),
                )
            } else if let (Some(dmid), Some(uid)) = (r.direct_message_id, r.dm_sender_id) {
                (
                    ReportTargetType::DirectMessage,
                    dmid,
                    r.dm_is_deleted.unwrap_or(false),
                    UserId(uid),
                )
            } else {
                return Err(DomainError::Internal(format!(
                    "reports.report_id={} に紐づく対象が見つからない",
                    r.report_id
                )));
            };

        let acc = sqlx::query_as::<_, TargetUserAccountRow>(
            "SELECT g.google_account_id, g.user_status
               FROM users u
               JOIN google_accounts g ON g.google_account_id = u.google_account_id
              WHERE u.user_id = $1
                FOR UPDATE OF g",
        )
        .bind(target_user_id.0)
        .fetch_one(&mut *self.tx)
        .await
        .map_err(db_err)?;

        Ok(Some(LockedReportForAction {
            report_id: ReportId(r.report_id),
            status,
            target_type,
            target_id,
            target_is_deleted,
            target_user_id,
            target_google_account_id: GoogleAccountId(acc.google_account_id),
            target_user_status: UserStatus::try_from(acc.user_status)?,
        }))
    }

    async fn suspend_google_account(
        &mut self,
        google_account_id: GoogleAccountId,
        reason: &str,
        suspended_at: DateTime<Utc>,
    ) -> DomainResult<bool> {
        let res = sqlx::query(
            "UPDATE google_accounts
                SET user_status = 2,
                    suspend_reason = $2,
                    suspended_at = $3
              WHERE google_account_id = $1
                AND user_status = 1",
        )
        .bind(google_account_id.0)
        .bind(reason)
        .bind(suspended_at)
        .execute(&mut *self.tx)
        .await
        .map_err(db_err)?;
        Ok(res.rows_affected() == 1)
    }

    async fn revoke_user_tokens(
        &mut self,
        google_account_id: GoogleAccountId,
    ) -> DomainResult<u64> {
        // 停止された人の全世代ユーザーの自動ログイントークンのみ失効させる(管理者トークンは残す: ADR-0050)
        let res = sqlx::query(
            "DELETE FROM auto_login_tokens
              WHERE user_id IN (
                  SELECT user_id FROM users WHERE google_account_id = $1
              )",
        )
        .bind(google_account_id.0)
        .execute(&mut *self.tx)
        .await
        .map_err(db_err)?;
        Ok(res.rows_affected())
    }

    async fn mark_report_resolved(
        &mut self,
        report_id: ReportId,
        action_detail: &str,
    ) -> DomainResult<bool> {
        let res = sqlx::query(
            "UPDATE reports
                SET report_status = 2,
                    action_detail = $2
              WHERE report_id = $1
                AND report_status = 1",
        )
        .bind(report_id.0)
        .bind(action_detail)
        .execute(&mut *self.tx)
        .await
        .map_err(db_err)?;
        Ok(res.rows_affected() == 1)
    }

    async fn record_admin_log(
        &mut self,
        admin_id: AdminId,
        operation: AdminOperation,
        target_id: i64,
        detail: Option<&str>,
        logged_at: DateTime<Utc>,
    ) -> DomainResult<()> {
        sqlx::query(
            "INSERT INTO admin_operation_logs (admin_id, logged_at, operation, target_id, operation_detail)
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(admin_id.0)
        .bind(logged_at)
        .bind(operation.code())
        .bind(target_id)
        .bind(detail)
        .execute(&mut *self.tx)
        .await
        .map_err(db_err)?;
        Ok(())
    }

    async fn commit(self: Box<Self>) -> DomainResult<()> {
        self.tx.commit().await.map_err(db_err)?;
        Ok(())
    }
}

#[async_trait]
impl ReportRepo for PgReportRepo {
    async fn list_reports(&self, status: ReportStatusFilter) -> DomainResult<Vec<ReportListItem>> {
        let status_code: Option<i32> = match status {
            ReportStatusFilter::All => None,
            ReportStatusFilter::Pending => Some(ReportStatus::Pending.code()),
            ReportStatusFilter::Resolved => Some(ReportStatus::Resolved.code()),
        };

        let rows = sqlx::query_as::<_, ReportListRow>(
            "SELECT r.report_id,
                    r.reporter_id,
                    rp.display_name AS reporter_display_name,
                    r.report_reason,
                    r.report_detail,
                    r.reported_at,
                    r.report_status,
                    r.action_detail,
                    pr.post_id,
                    p.post_body,
                    p.author_id AS post_author_id,
                    pp.display_name AS post_author_name,
                    er.event_id,
                    e.event_title,
                    e.organizer_id AS event_organizer_id,
                    ep.display_name AS event_organizer_name,
                    ur.reported_user_id,
                    up.display_name AS reported_user_name,
                    ug.google_email AS reported_user_email,
                    qr.question_id,
                    eq.question_body,
                    eq.author_id AS question_author_id,
                    qp.display_name AS question_author_name,
                    dmr.direct_message_id,
                    dm.message_body AS dm_body,
                    dm.sender_id AS dm_sender_id,
                    dmp.display_name AS dm_sender_name
               FROM reports r
               LEFT JOIN profiles rp ON rp.user_id = r.reporter_id
               LEFT JOIN post_reports pr ON pr.report_id = r.report_id
               LEFT JOIN posts p ON p.post_id = pr.post_id
               LEFT JOIN profiles pp ON pp.user_id = p.author_id
               LEFT JOIN event_reports er ON er.report_id = r.report_id
               LEFT JOIN events e ON e.event_id = er.event_id
               LEFT JOIN profiles ep ON ep.user_id = e.organizer_id
               LEFT JOIN user_reports ur ON ur.report_id = r.report_id
               LEFT JOIN users uu ON uu.user_id = ur.reported_user_id
               LEFT JOIN google_accounts ug ON ug.google_account_id = uu.google_account_id
               LEFT JOIN profiles up ON up.user_id = ur.reported_user_id
               LEFT JOIN question_reports qr ON qr.report_id = r.report_id
               LEFT JOIN event_questions eq ON eq.question_id = qr.question_id
               LEFT JOIN profiles qp ON qp.user_id = eq.author_id
               LEFT JOIN direct_message_reports dmr ON dmr.report_id = r.report_id
               LEFT JOIN direct_messages dm ON dm.direct_message_id = dmr.direct_message_id
               LEFT JOIN profiles dmp ON dmp.user_id = dm.sender_id
              WHERE ($1::INT IS NULL OR r.report_status = $1)
              ORDER BY r.report_status ASC, r.reported_at DESC, r.report_id DESC",
        )
        .bind(status_code)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;

        rows.into_iter().map(ReportListItem::try_from).collect()
    }

    async fn count_pending_reports(&self) -> DomainResult<i64> {
        let (count,): (i64,) =
            sqlx::query_as("SELECT COUNT(*) FROM reports WHERE report_status = 1")
                .fetch_one(&self.pool)
                .await
                .map_err(db_err)?;
        Ok(count)
    }

    async fn count_suspended_users(&self) -> DomainResult<i64> {
        // product-specs/通報.md: 停止済みアカウントの件数は人(Googleアカウント)単位で数える
        let (count,): (i64,) = sqlx::query_as(
            "SELECT COUNT(DISTINCT g.google_account_id)
               FROM google_accounts g
               JOIN users u ON u.google_account_id = g.google_account_id
              WHERE g.user_status = 2",
        )
        .fetch_one(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(count)
    }

    async fn count_pending_permission_requests(&self) -> DomainResult<i64> {
        let (count,): (i64,) = sqlx::query_as(
            "SELECT COUNT(*) FROM admin_operation_permission_requests WHERE request_status = 1",
        )
        .fetch_one(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(count)
    }

    async fn find_report_detail(
        &self,
        report_id: ReportId,
    ) -> DomainResult<Option<StoredReportDetail>> {
        let header = sqlx::query_as::<_, ReportHeaderRow>(
            "SELECT r.report_id,
                    r.reporter_id,
                    rp.display_name AS reporter_display_name,
                    rg.google_email AS reporter_email,
                    r.report_reason,
                    r.report_detail,
                    r.reported_at,
                    r.report_status,
                    r.action_detail,
                    pr.post_id,
                    er.event_id,
                    ur.reported_user_id,
                    qr.question_id,
                    dmr.direct_message_id
               FROM reports r
               JOIN users ru ON ru.user_id = r.reporter_id
               JOIN google_accounts rg ON rg.google_account_id = ru.google_account_id
               LEFT JOIN profiles rp ON rp.user_id = r.reporter_id
               LEFT JOIN post_reports pr ON pr.report_id = r.report_id
               LEFT JOIN event_reports er ON er.report_id = r.report_id
               LEFT JOIN user_reports ur ON ur.report_id = r.report_id
               LEFT JOIN question_reports qr ON qr.report_id = r.report_id
               LEFT JOIN direct_message_reports dmr ON dmr.report_id = r.report_id
              WHERE r.report_id = $1",
        )
        .bind(report_id.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;

        let Some(h) = header else {
            return Ok(None);
        };
        let reason = ReportReason::try_from(h.report_reason)?;
        let status = ReportStatus::try_from(h.report_status)?;

        let (target_type, target_id, target_user_id, target_user_state, target) = if let Some(pid) =
            h.post_id
        {
            let row = sqlx::query_as::<_, PostTargetRow>(
                "SELECT p.post_id,
                            p.reply_to_id,
                            p.author_id,
                            pr.display_name AS author_display_name,
                            g.user_status AS author_user_status,
                            u.is_deleted AS author_is_deleted,
                            p.post_body,
                            p.post_place,
                            p.visibility,
                            p.posted_at,
                            p.updated_at,
                            p.is_deleted,
                            p.deleted_at
                       FROM posts p
                       JOIN users u ON u.user_id = p.author_id
                       JOIN google_accounts g ON g.google_account_id = u.google_account_id
                       LEFT JOIN profiles pr ON pr.user_id = p.author_id
                      WHERE p.post_id = $1",
            )
            .bind(pid)
            .fetch_one(&self.pool)
            .await
            .map_err(db_err)?;

            let media_rows = sqlx::query_as::<_, PostMediaRow>(
                "SELECT sort_order, file_kind, file_url
                       FROM post_media_files
                      WHERE post_id = $1
                      ORDER BY sort_order ASC",
            )
            .bind(pid)
            .fetch_all(&self.pool)
            .await
            .map_err(db_err)?;
            let mut media = Vec::with_capacity(media_rows.len());
            for m in media_rows {
                media.push(StoredPostMedia {
                    sort_order: m.sort_order,
                    file_kind: MediaKind::try_from(m.file_kind)?,
                    storage_path: m.file_url,
                });
            }

            let state = AdminUserState::from_flags(
                UserStatus::try_from(row.author_user_status)?,
                row.author_is_deleted,
            );
            let uid = UserId(row.author_id);
            (
                ReportTargetType::Post,
                pid,
                uid,
                state,
                StoredReportTargetDetail::Post(StoredReportPostTarget {
                    post_id: PostId(row.post_id),
                    reply_to_id: row.reply_to_id.map(PostId),
                    author_id: uid,
                    author_display_name: row.author_display_name,
                    body: row.post_body,
                    place: row.post_place,
                    visibility: PostVisibility::try_from(row.visibility)?,
                    posted_at: row.posted_at,
                    updated_at: row.updated_at,
                    is_deleted: row.is_deleted,
                    deleted_at: row.deleted_at,
                    media,
                }),
            )
        } else if let Some(eid) = h.event_id {
            let row = sqlx::query_as::<_, EventTargetRow>(
                "SELECT e.event_id,
                            e.organizer_id,
                            e.organizer_display_name,
                            g.user_status AS organizer_user_status,
                            u.is_deleted AS organizer_is_deleted,
                            e.event_title,
                            e.starts_at,
                            e.ends_at,
                            e.venue_type,
                            b.building_name,
                            f.floor_number,
                            f.facility_name,
                            e.event_place,
                            e.description,
                            e.event_status,
                            e.cancel_reason,
                            e.is_deleted,
                            e.deleted_at
                       FROM events e
                       JOIN users u ON u.user_id = e.organizer_id
                       JOIN google_accounts g ON g.google_account_id = u.google_account_id
                       LEFT JOIN facilities f ON f.facility_id = e.facility_id
                       LEFT JOIN buildings b ON b.building_id = f.building_id
                      WHERE e.event_id = $1",
            )
            .bind(eid)
            .fetch_one(&self.pool)
            .await
            .map_err(db_err)?;

            let state = AdminUserState::from_flags(
                UserStatus::try_from(row.organizer_user_status)?,
                row.organizer_is_deleted,
            );
            let uid = UserId(row.organizer_id);
            let place_display = format_event_place(
                row.venue_type,
                row.building_name.as_deref(),
                row.floor_number,
                row.facility_name.as_deref(),
                row.event_place.as_deref(),
            );
            (
                ReportTargetType::Event,
                eid,
                uid,
                state,
                StoredReportTargetDetail::Event(ReportEventTarget {
                    event_id: row.event_id,
                    organizer_id: uid,
                    organizer_display_name: row.organizer_display_name,
                    event_title: row.event_title,
                    starts_at: row.starts_at,
                    ends_at: row.ends_at,
                    venue_type: row.venue_type,
                    place_display,
                    description: row.description,
                    event_status: row.event_status,
                    cancel_reason: row.cancel_reason,
                    is_deleted: row.is_deleted,
                    deleted_at: row.deleted_at,
                }),
            )
        } else if let Some(uid_raw) = h.reported_user_id {
            let row = sqlx::query_as::<_, UserTargetRow>(
                "SELECT u.user_id,
                            p.display_name,
                            g.google_email,
                            u.user_type,
                            u.student_number,
                            u.generation,
                            d.college,
                            d.department_name,
                            p.grade,
                            g.user_status,
                            u.is_deleted,
                            g.suspend_reason,
                            g.suspended_at,
                            u.created_at
                       FROM users u
                       JOIN google_accounts g ON g.google_account_id = u.google_account_id
                       LEFT JOIN profiles p ON p.user_id = u.user_id
                       LEFT JOIN departments d ON d.department_id = p.department_id
                      WHERE u.user_id = $1",
            )
            .bind(uid_raw)
            .fetch_one(&self.pool)
            .await
            .map_err(db_err)?;

            let state =
                AdminUserState::from_flags(UserStatus::try_from(row.user_status)?, row.is_deleted);
            let uid = UserId(row.user_id);
            (
                ReportTargetType::User,
                uid_raw,
                uid,
                state,
                StoredReportTargetDetail::User(ReportUserTarget {
                    user_id: uid,
                    display_name: row.display_name,
                    email: row.google_email,
                    user_type: UserType::try_from(row.user_type)?,
                    student_number: row.student_number,
                    generation: row.generation,
                    college: row.college,
                    department_name: row.department_name,
                    grade: row.grade,
                    state,
                    suspend_reason: row.suspend_reason,
                    suspended_at: row.suspended_at,
                    created_at: row.created_at,
                }),
            )
        } else if let Some(qid) = h.question_id {
            let row = sqlx::query_as::<_, QuestionTargetRow>(
                "SELECT eq.question_id,
                            eq.event_id,
                            e.event_title,
                            eq.author_id,
                            pr.display_name AS author_display_name,
                            g.user_status AS author_user_status,
                            u.is_deleted AS author_is_deleted,
                            eq.reply_to_id,
                            eq.question_body,
                            eq.posted_at,
                            eq.is_deleted,
                            eq.deleted_at
                       FROM event_questions eq
                       JOIN events e ON e.event_id = eq.event_id
                       JOIN users u ON u.user_id = eq.author_id
                       JOIN google_accounts g ON g.google_account_id = u.google_account_id
                       LEFT JOIN profiles pr ON pr.user_id = eq.author_id
                      WHERE eq.question_id = $1",
            )
            .bind(qid)
            .fetch_one(&self.pool)
            .await
            .map_err(db_err)?;

            let state = AdminUserState::from_flags(
                UserStatus::try_from(row.author_user_status)?,
                row.author_is_deleted,
            );
            let uid = UserId(row.author_id);
            (
                ReportTargetType::Question,
                qid,
                uid,
                state,
                StoredReportTargetDetail::Question(ReportQuestionTarget {
                    question_id: row.question_id,
                    event_id: row.event_id,
                    event_title: row.event_title,
                    author_id: uid,
                    author_display_name: row.author_display_name,
                    reply_to_id: row.reply_to_id,
                    body: row.question_body,
                    posted_at: row.posted_at,
                    is_deleted: row.is_deleted,
                    deleted_at: row.deleted_at,
                }),
            )
        } else if let Some(dmid) = h.direct_message_id {
            let row = sqlx::query_as::<_, DirectMessageTargetRow>(
                "SELECT dm.direct_message_id,
                            dm.direct_message_room_id,
                            dm.sender_id,
                            pr.display_name AS sender_display_name,
                            g.user_status AS sender_user_status,
                            u.is_deleted AS sender_is_deleted,
                            dm.message_body,
                            dm.sent_at,
                            dm.is_deleted,
                            dm.deleted_at
                       FROM direct_messages dm
                       JOIN users u ON u.user_id = dm.sender_id
                       JOIN google_accounts g ON g.google_account_id = u.google_account_id
                       LEFT JOIN profiles pr ON pr.user_id = dm.sender_id
                      WHERE dm.direct_message_id = $1",
            )
            .bind(dmid)
            .fetch_one(&self.pool)
            .await
            .map_err(db_err)?;

            let state = AdminUserState::from_flags(
                UserStatus::try_from(row.sender_user_status)?,
                row.sender_is_deleted,
            );
            let uid = UserId(row.sender_id);
            (
                ReportTargetType::DirectMessage,
                dmid,
                uid,
                state,
                StoredReportTargetDetail::DirectMessage(ReportDirectMessageTarget {
                    direct_message_id: row.direct_message_id,
                    room_id: row.direct_message_room_id,
                    sender_id: uid,
                    sender_display_name: row.sender_display_name,
                    body: row.message_body,
                    sent_at: row.sent_at,
                    is_deleted: row.is_deleted,
                    deleted_at: row.deleted_at,
                }),
            )
        } else {
            return Err(DomainError::Internal(format!(
                "reports.report_id={} に紐づく通報対象サブタイプが見つからない",
                h.report_id
            )));
        };

        Ok(Some(StoredReportDetail {
            report_id: ReportId(h.report_id),
            target_type,
            target_id,
            reason: reason.code(),
            reason_label: reason.label().to_string(),
            detail: h.report_detail,
            reporter: ReportReporterInfo {
                user_id: UserId(h.reporter_id),
                display_name: h.reporter_display_name,
                email: h.reporter_email,
            },
            reported_at: h.reported_at,
            status,
            action_detail: h.action_detail,
            target_user_id,
            target_user_state,
            target,
        }))
    }

    async fn begin_action(&self) -> DomainResult<Box<dyn ReportActionTx>> {
        let tx = self.pool.begin().await.map_err(db_err)?;
        Ok(Box::new(PgReportActionTx { tx }))
    }
}
