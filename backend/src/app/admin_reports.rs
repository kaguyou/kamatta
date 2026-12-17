//! sd25 通報対象閲覧画面ctl・sd26 通報詳細画面ctl のユースケース。
//! 仕様: product-specs/通報.md、ADR-0050(停止は Googleアカウント)、ADR-0051(管理者操作ログ 7・9)、
//! ADR-0053(通報 6 表)、ADR-0069(添付の一括署名と個別失敗の除外)、ADR-0086(複数表は 1 Tx)。
//! 投稿の強制削除は既存の sd41(`DELETE /posts/{post_id}`, `app::posts::delete_post`)を再利用し、
//! 本モジュールでは削除後の通報対応済み更新(`resolve_report`)を受け持つ。
use std::sync::Arc;

use crate::domain::admin_operation_log::AdminOperation;
use crate::domain::auto_login_token::AdminId;
use crate::domain::clock::Clock;
use crate::domain::error::{DomainError, DomainResult};
use crate::domain::google_account::UserStatus;
use crate::domain::media::MediaStorage;
use crate::domain::post::{PostMediaItem, StoredPostMedia};
use crate::domain::report::{
    ReportActionOutcome, ReportDashboardCounts, ReportDetail, ReportId, ReportListOutcome,
    ReportPostTarget, ReportRepo, ReportStatus, ReportStatusFilter, ReportTargetDetail,
    ResolveReportAction, StoredReportTargetDetail, SuspendUserFromReportOutcome,
    validate_suspend_reason,
};

/// sd25・sd26 が使う外部依存。
#[derive(Clone)]
pub struct AdminReportsDeps {
    pub reports: Arc<dyn ReportRepo>,
    pub media_storage: Arc<dyn MediaStorage>,
    pub clock: Arc<dyn Clock>,
}

/// sd25-2〜12: 通報一覧(未対応優先)とダッシュボード件数(未対応通報・停止済みアカウント・承認待ち権限申請)を取得する。
pub async fn list_reports(
    deps: &AdminReportsDeps,
    status: ReportStatusFilter,
) -> DomainResult<ReportListOutcome> {
    // sd25-3〜5: 通報一覧と未対応件数を取得する
    let reports = deps.reports.list_reports(status).await?;
    let pending_reports = deps.reports.count_pending_reports().await?;
    // sd25-6〜8: 停止済みアカウントの件数を取得する(人=Googleアカウント単位)
    let suspended_users = deps.reports.count_suspended_users().await?;
    // sd25-9〜11: 承認待ちの管理操作権限申請の件数を取得する
    let pending_permission_requests = deps.reports.count_pending_permission_requests().await?;

    Ok(ReportListOutcome {
        counts: ReportDashboardCounts {
            pending_reports,
            suspended_users,
            pending_permission_requests,
        },
        reports,
    })
}

/// sd26-2〜15: 通報の詳細と対象(投稿・イベント・ユーザー・質問・DM)を取得する。
pub async fn get_report_detail(
    deps: &AdminReportsDeps,
    report_id: ReportId,
) -> DomainResult<ReportDetail> {
    // sd26-3〜14: 通報と対象を取得する
    let stored = deps.reports.find_report_detail(report_id).await?.ok_or(DomainError::NotFound)?;
    let target = match stored.target {
        StoredReportTargetDetail::Post(post) => {
            let media = sign_media(deps, &post.media).await?;
            let is_edited = post.updated_at.is_some();
            ReportTargetDetail::Post(ReportPostTarget {
                post_id: post.post_id,
                reply_to_id: post.reply_to_id,
                author_id: post.author_id,
                author_display_name: post.author_display_name,
                body: post.body,
                place: post.place,
                visibility: post.visibility,
                posted_at: post.posted_at,
                updated_at: post.updated_at,
                is_edited,
                is_deleted: post.is_deleted,
                deleted_at: post.deleted_at,
                media,
            })
        }
        StoredReportTargetDetail::Event(ev) => ReportTargetDetail::Event(ev),
        StoredReportTargetDetail::User(u) => ReportTargetDetail::User(u),
        StoredReportTargetDetail::Question(q) => ReportTargetDetail::Question(q),
        StoredReportTargetDetail::DirectMessage(dm) => ReportTargetDetail::DirectMessage(dm),
    };

    Ok(ReportDetail {
        report_id: stored.report_id,
        target_type: stored.target_type,
        target_id: stored.target_id,
        reason: stored.reason,
        reason_label: stored.reason_label,
        detail: stored.detail,
        reporter: stored.reporter,
        reported_at: stored.reported_at,
        status: stored.status,
        action_detail: stored.action_detail,
        target_user_id: stored.target_user_id,
        target_user_state: stored.target_user_state,
        target,
    })
}

/// sd26-39〜46: 通報を「問題なし」として対応済みにし、管理者操作ログ(種別 9 `CloseReport`)を 1 Tx で記録する(ADR-0086)。
pub async fn close_report(
    deps: &AdminReportsDeps,
    admin_id: AdminId,
    report_id: ReportId,
) -> DomainResult<ReportActionOutcome> {
    let mut tx = deps.reports.begin_action().await?;
    let locked = tx.lock_report(report_id).await?.ok_or(DomainError::NotFound)?;
    if locked.status != ReportStatus::Pending {
        return Err(DomainError::Conflict("この通報はすでに対応済みです".into()));
    }

    let action_detail = "問題なし";
    // sd26-40〜42: 通報を対応済みにする(対応: 問題なし)
    if !tx.mark_report_resolved(report_id, action_detail).await? {
        return Err(DomainError::Conflict("この通報はすでに対応済みです".into()));
    }

    // sd26-43〜45: 通報の対応を記録する(種別 9、対象ID = 通報ID: ADR-0051)
    let now = deps.clock.now();
    tx.record_admin_log(
        admin_id,
        AdminOperation::CloseReport,
        report_id.0,
        Some(action_detail),
        now,
    )
    .await?;

    tx.commit().await?;
    Ok(ReportActionOutcome {
        report_id,
        status: ReportStatus::Resolved,
        action_detail: action_detail.into(),
    })
}

/// sd26-16〜25: sd41(投稿の削除)または sd40(イベントの削除)の成功後に、通報を対応済みに更新する。
/// 開いた時点で対象が本人に削除済みだったときは `AlreadyDeleted` で「投稿は削除済み」等にする(管理者が消した記録と混ぜない)。
/// 管理者操作ログ(種別 10/11)は sd41/sd40 側で記録済みのため二重に記録しない(admin-operation-log-targets.md)。
pub async fn resolve_report(
    deps: &AdminReportsDeps,
    report_id: ReportId,
    action: ResolveReportAction,
) -> DomainResult<ReportActionOutcome> {
    let mut tx = deps.reports.begin_action().await?;
    let locked = tx.lock_report(report_id).await?.ok_or(DomainError::NotFound)?;
    if locked.status != ReportStatus::Pending {
        return Err(DomainError::Conflict("この通報はすでに対応済みです".into()));
    }
    let Some(action_detail) = action.action_detail_for(locked.target_type) else {
        return Err(DomainError::Invalid(format!(
            "通報対象({})にはこの対応はできません",
            locked.target_type.label()
        )));
    };
    if !locked.target_is_deleted {
        return Err(DomainError::Conflict(format!(
            "対象の{}がまだ削除されていません",
            locked.target_type.label()
        )));
    }

    // sd26-17〜19・22〜24: 通報の状態を更新する
    if !tx.mark_report_resolved(report_id, action_detail).await? {
        return Err(DomainError::Conflict("この通報はすでに対応済みです".into()));
    }

    tx.commit().await?;
    Ok(ReportActionOutcome {
        report_id,
        status: ReportStatus::Resolved,
        action_detail: action_detail.into(),
    })
}

/// sd26-27〜37: 通報対象のユーザーの人(`google_accounts`)を利用停止にし、全世代のユーザートークンを失効させ、
/// 通報を対応済みにして管理者操作ログ(種別 7 `SuspendUser`)を 1 Tx で記録する(ADR-0050・ADR-0051・ADR-0086)。
pub async fn suspend_user_from_report(
    deps: &AdminReportsDeps,
    admin_id: AdminId,
    report_id: ReportId,
    raw_reason: &str,
) -> DomainResult<SuspendUserFromReportOutcome> {
    let reason = validate_suspend_reason(raw_reason)?;

    let mut tx = deps.reports.begin_action().await?;
    let locked = tx.lock_report(report_id).await?.ok_or(DomainError::NotFound)?;
    if locked.status != ReportStatus::Pending {
        return Err(DomainError::Conflict("この通報はすでに対応済みです".into()));
    }
    if locked.target_user_status == UserStatus::Suspended {
        return Err(DomainError::Conflict("このアカウントはすでに利用停止中です".into()));
    }

    let now = deps.clock.now();
    // sd26-28〜30: Googleアカウントを利用停止中にする(ADR-0050)
    if !tx.suspend_google_account(locked.target_google_account_id, &reason, now).await? {
        return Err(DomainError::Conflict("このアカウントはすでに利用停止中です".into()));
    }

    // 停止した人の全世代ユーザーの自動ログイントークンを即時失効させる(管理者トークンは残す)
    tx.revoke_user_tokens(locked.target_google_account_id).await?;

    // sd26-31〜33: 通報を対応済みにする(対応: アカウント停止)
    let action_detail = "アカウント停止";
    if !tx.mark_report_resolved(report_id, action_detail).await? {
        return Err(DomainError::Conflict("この通報はすでに対応済みです".into()));
    }

    // sd26-34〜36: アカウントの停止を記録する(種別 7、対象ID = ユーザーID: ADR-0051)
    let log_detail = format!("report_id={},reason={reason}", report_id.0);
    tx.record_admin_log(
        admin_id,
        AdminOperation::SuspendUser,
        locked.target_user_id.0,
        Some(&log_detail),
        now,
    )
    .await?;

    tx.commit().await?;
    Ok(SuspendUserFromReportOutcome {
        report_id,
        status: ReportStatus::Resolved,
        action_detail: action_detail.into(),
        suspended_user_id: locked.target_user_id,
    })
}

async fn sign_media(
    deps: &AdminReportsDeps,
    media: &[StoredPostMedia],
) -> DomainResult<Vec<PostMediaItem>> {
    if media.is_empty() {
        return Ok(Vec::new());
    }
    let paths: Vec<String> = media.iter().map(|m| m.storage_path.clone()).collect();
    let urls = deps.media_storage.issue_download_urls(&paths).await?;
    if urls.len() != paths.len() {
        return Err(DomainError::Internal(
            "署名付き閲覧 URL の件数が保存先の件数と合わない".into(),
        ));
    }
    let mut out = Vec::with_capacity(media.len());
    for (item, maybe_url) in media.iter().zip(urls) {
        if let Some(url) = maybe_url {
            out.push(PostMediaItem { sort_order: item.sort_order, file_kind: item.file_kind, url });
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use async_trait::async_trait;
    use chrono::{DateTime, TimeZone, Utc};

    use super::*;
    use crate::domain::admin_browsing::AdminUserState;
    use crate::domain::google_account::GoogleAccountId;
    use crate::domain::media::{IssuedUploadUrl, MediaKind, StoredObjectInfo};
    use crate::domain::post::{PostId, PostVisibility};
    use crate::domain::report::{
        LockedReportForAction, ReportActionTx, ReportListItem, ReportReporterInfo,
        ReportTargetType, StoredReportDetail, StoredReportPostTarget,
    };
    use crate::domain::user::UserId;

    fn now() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 17, 12, 0, 0).single().expect("valid time")
    }

    struct FixedClock(DateTime<Utc>);
    impl Clock for FixedClock {
        fn now(&self) -> DateTime<Utc> {
            self.0
        }
    }

    #[derive(Default)]
    struct FakeMediaStorage {
        /// Some(path) のみ署名失敗(None)にする
        missing_path: Option<String>,
    }

    #[async_trait]
    impl MediaStorage for FakeMediaStorage {
        async fn issue_upload_url(
            &self,
            _storage_path: &str,
            _content_type: &str,
            _max_bytes: u64,
        ) -> DomainResult<IssuedUploadUrl> {
            unreachable!()
        }
        async fn issue_download_urls(
            &self,
            storage_paths: &[String],
        ) -> DomainResult<Vec<Option<String>>> {
            Ok(storage_paths
                .iter()
                .map(|p| {
                    if self.missing_path.as_deref() == Some(p.as_str()) {
                        None
                    } else {
                        Some(format!("https://signed.example/{p}"))
                    }
                })
                .collect())
        }
        async fn stat(&self, _storage_path: &str) -> DomainResult<Option<StoredObjectInfo>> {
            unreachable!()
        }
    }

    #[derive(Default)]
    struct FakeStore {
        list: Vec<ReportListItem>,
        pending_reports: i64,
        suspended_users: i64,
        pending_requests: i64,
        detail: Option<StoredReportDetail>,
        locked: Option<LockedReportForAction>,
        suspend_returns: Option<bool>,
        mark_resolved_returns: Option<bool>,
        suspended_accounts: Vec<(GoogleAccountId, String)>,
        revoked_accounts: Vec<GoogleAccountId>,
        resolved_reports: Vec<(ReportId, String)>,
        logs: Vec<(AdminId, AdminOperation, i64, Option<String>)>,
        committed: bool,
    }

    struct FakeTx(Arc<Mutex<FakeStore>>);

    #[async_trait]
    impl ReportActionTx for FakeTx {
        async fn lock_report(
            &mut self,
            _report_id: ReportId,
        ) -> DomainResult<Option<LockedReportForAction>> {
            Ok(self.0.lock().expect("lock").locked.clone())
        }
        async fn suspend_google_account(
            &mut self,
            google_account_id: GoogleAccountId,
            reason: &str,
            _suspended_at: DateTime<Utc>,
        ) -> DomainResult<bool> {
            let mut s = self.0.lock().expect("lock");
            if let Some(ret) = s.suspend_returns {
                return Ok(ret);
            }
            s.suspended_accounts.push((google_account_id, reason.into()));
            Ok(true)
        }
        async fn revoke_user_tokens(
            &mut self,
            google_account_id: GoogleAccountId,
        ) -> DomainResult<u64> {
            self.0.lock().expect("lock").revoked_accounts.push(google_account_id);
            Ok(2)
        }
        async fn mark_report_resolved(
            &mut self,
            report_id: ReportId,
            action_detail: &str,
        ) -> DomainResult<bool> {
            let mut s = self.0.lock().expect("lock");
            if let Some(ret) = s.mark_resolved_returns {
                return Ok(ret);
            }
            s.resolved_reports.push((report_id, action_detail.into()));
            Ok(true)
        }
        async fn record_admin_log(
            &mut self,
            admin_id: AdminId,
            operation: AdminOperation,
            target_id: i64,
            detail: Option<&str>,
            _logged_at: DateTime<Utc>,
        ) -> DomainResult<()> {
            self.0.lock().expect("lock").logs.push((
                admin_id,
                operation,
                target_id,
                detail.map(String::from),
            ));
            Ok(())
        }
        async fn commit(self: Box<Self>) -> DomainResult<()> {
            self.0.lock().expect("lock").committed = true;
            Ok(())
        }
    }

    struct FakeRepo(Arc<Mutex<FakeStore>>);

    #[async_trait]
    impl ReportRepo for FakeRepo {
        async fn list_reports(
            &self,
            _status: ReportStatusFilter,
        ) -> DomainResult<Vec<ReportListItem>> {
            Ok(self.0.lock().expect("lock").list.clone())
        }
        async fn count_pending_reports(&self) -> DomainResult<i64> {
            Ok(self.0.lock().expect("lock").pending_reports)
        }
        async fn count_suspended_users(&self) -> DomainResult<i64> {
            Ok(self.0.lock().expect("lock").suspended_users)
        }
        async fn count_pending_permission_requests(&self) -> DomainResult<i64> {
            Ok(self.0.lock().expect("lock").pending_requests)
        }
        async fn find_report_detail(
            &self,
            _report_id: ReportId,
        ) -> DomainResult<Option<StoredReportDetail>> {
            Ok(self.0.lock().expect("lock").detail.clone())
        }
        async fn begin_action(&self) -> DomainResult<Box<dyn ReportActionTx>> {
            Ok(Box::new(FakeTx(self.0.clone())))
        }
    }

    fn deps_with(store: Arc<Mutex<FakeStore>>, missing_path: Option<&str>) -> AdminReportsDeps {
        AdminReportsDeps {
            reports: Arc::new(FakeRepo(store)),
            media_storage: Arc::new(FakeMediaStorage {
                missing_path: missing_path.map(String::from),
            }),
            clock: Arc::new(FixedClock(now())),
        }
    }

    #[tokio::test]
    async fn sd25_通報一覧と3種の件数をまとめて返す() {
        let store = Arc::new(Mutex::new(FakeStore {
            pending_reports: 3,
            suspended_users: 2,
            pending_requests: 1,
            list: vec![ReportListItem {
                report_id: ReportId(10),
                target_type: ReportTargetType::Post,
                target_id: 50,
                target_summary: "問題の投稿".into(),
                target_user_id: UserId(5),
                target_user_display_name: Some("投稿者".into()),
                reporter_id: UserId(2),
                reporter_display_name: Some("通報者".into()),
                reason: 1,
                reason_label: "嫌がらせ・誹謗中傷".into(),
                detail: Some("暴言あり".into()),
                reported_at: now(),
                status: ReportStatus::Pending,
                action_detail: None,
            }],
            ..Default::default()
        }));
        let out = list_reports(&deps_with(store, None), ReportStatusFilter::All).await.expect("ok");
        assert_eq!(out.counts.pending_reports, 3);
        assert_eq!(out.counts.suspended_users, 2);
        assert_eq!(out.counts.pending_permission_requests, 1);
        assert_eq!(out.reports.len(), 1);
    }

    #[tokio::test]
    async fn sd26_投稿通報の詳細で1件の添付署名失敗があってもその添付だけ外して返す() {
        let store = Arc::new(Mutex::new(FakeStore {
            detail: Some(StoredReportDetail {
                report_id: ReportId(10),
                target_type: ReportTargetType::Post,
                target_id: 50,
                reason: 1,
                reason_label: "嫌がらせ・誹謗中傷".into(),
                detail: None,
                reporter: ReportReporterInfo {
                    user_id: UserId(2),
                    display_name: Some("通報者".into()),
                    email: "a024c0002@g.neec.ac.jp".into(),
                },
                reported_at: now(),
                status: ReportStatus::Pending,
                action_detail: None,
                target_user_id: UserId(5),
                target_user_state: AdminUserState::Active,
                target: StoredReportTargetDetail::Post(StoredReportPostTarget {
                    post_id: PostId(50),
                    reply_to_id: None,
                    author_id: UserId(5),
                    author_display_name: Some("投稿者".into()),
                    body: "本文".into(),
                    place: None,
                    visibility: PostVisibility::SelectedDepartments,
                    posted_at: now(),
                    updated_at: None,
                    is_deleted: false,
                    deleted_at: None,
                    media: vec![
                        StoredPostMedia {
                            sort_order: 1,
                            file_kind: MediaKind::Photo,
                            storage_path: "posts/ok.jpg".into(),
                        },
                        StoredPostMedia {
                            sort_order: 2,
                            file_kind: MediaKind::Photo,
                            storage_path: "posts/missing.jpg".into(),
                        },
                    ],
                }),
            }),
            ..Default::default()
        }));
        let detail = get_report_detail(&deps_with(store, Some("posts/missing.jpg")), ReportId(10))
            .await
            .expect("ok");
        match detail.target {
            ReportTargetDetail::Post(p) => {
                assert_eq!(p.media.len(), 1);
                assert_eq!(p.media[0].url, "https://signed.example/posts/ok.jpg");
            }
            other => panic!("unexpected target: {other:?}"),
        }
    }

    #[tokio::test]
    async fn sd26_存在しない通報の詳細は404を返す() {
        let store = Arc::new(Mutex::new(FakeStore::default()));
        assert!(matches!(
            get_report_detail(&deps_with(store, None), ReportId(999)).await,
            Err(DomainError::NotFound)
        ));
    }

    #[tokio::test]
    async fn sd26_問題なしとして閉じると1トランザクションで状態更新と種別9ログを記録する() {
        let store = Arc::new(Mutex::new(FakeStore {
            locked: Some(LockedReportForAction {
                report_id: ReportId(10),
                status: ReportStatus::Pending,
                target_type: ReportTargetType::Post,
                target_id: 50,
                target_is_deleted: false,
                target_user_id: UserId(5),
                target_google_account_id: GoogleAccountId(500),
                target_user_status: UserStatus::Active,
            }),
            ..Default::default()
        }));
        let out = close_report(&deps_with(store.clone(), None), AdminId(1), ReportId(10))
            .await
            .expect("closed");
        assert_eq!(out.status, ReportStatus::Resolved);
        assert_eq!(out.action_detail, "問題なし");

        let s = store.lock().expect("lock");
        assert!(s.committed);
        assert_eq!(s.resolved_reports, vec![(ReportId(10), "問題なし".into())]);
        assert_eq!(
            s.logs,
            vec![(AdminId(1), AdminOperation::CloseReport, 10, Some("問題なし".into()))]
        );
    }

    #[tokio::test]
    async fn sd26_すでに対応済みの通報への閉じる操作は409でコミットしない() {
        let store = Arc::new(Mutex::new(FakeStore {
            locked: Some(LockedReportForAction {
                report_id: ReportId(10),
                status: ReportStatus::Resolved,
                target_type: ReportTargetType::Post,
                target_id: 50,
                target_is_deleted: false,
                target_user_id: UserId(5),
                target_google_account_id: GoogleAccountId(500),
                target_user_status: UserStatus::Active,
            }),
            ..Default::default()
        }));
        assert!(matches!(
            close_report(&deps_with(store.clone(), None), AdminId(1), ReportId(10)).await,
            Err(DomainError::Conflict(_))
        ));
        let s = store.lock().expect("lock");
        assert!(!s.committed);
        assert!(s.logs.is_empty());
    }

    #[tokio::test]
    async fn sd26_投稿削除後の対応済み更新は対象種別と削除済みを検証しログは二重記録しない() {
        // 削除済みでない投稿なら 409
        let store = Arc::new(Mutex::new(FakeStore {
            locked: Some(LockedReportForAction {
                report_id: ReportId(11),
                status: ReportStatus::Pending,
                target_type: ReportTargetType::Post,
                target_id: 50,
                target_is_deleted: false,
                target_user_id: UserId(5),
                target_google_account_id: GoogleAccountId(500),
                target_user_status: UserStatus::Active,
            }),
            ..Default::default()
        }));
        assert!(matches!(
            resolve_report(
                &deps_with(store.clone(), None),
                ReportId(11),
                ResolveReportAction::PostDeleted
            )
            .await,
            Err(DomainError::Conflict(_))
        ));
        assert!(!store.lock().expect("lock").committed);

        // 種別不一致なら 400
        assert!(matches!(
            resolve_report(
                &deps_with(store.clone(), None),
                ReportId(11),
                ResolveReportAction::EventDeleted
            )
            .await,
            Err(DomainError::Invalid(_))
        ));

        // 削除済みなら 200 で対応済みにし、操作ログは追加しない(sd41 が記録済み)
        store.lock().expect("lock").locked.as_mut().expect("locked").target_is_deleted = true;
        let out = resolve_report(
            &deps_with(store.clone(), None),
            ReportId(11),
            ResolveReportAction::PostDeleted,
        )
        .await
        .expect("resolved");
        assert_eq!(out.action_detail, "投稿を削除");
        let s = store.lock().expect("lock");
        assert!(s.committed);
        assert!(s.logs.is_empty());
    }

    #[tokio::test]
    async fn sd26_アカウント停止は1トランザクションで停止とトークン失効と通報更新と種別7ログを行う()
    {
        let store = Arc::new(Mutex::new(FakeStore {
            locked: Some(LockedReportForAction {
                report_id: ReportId(20),
                status: ReportStatus::Pending,
                target_type: ReportTargetType::User,
                target_id: 5,
                target_is_deleted: false,
                target_user_id: UserId(5),
                target_google_account_id: GoogleAccountId(500),
                target_user_status: UserStatus::Active,
            }),
            ..Default::default()
        }));

        // 空理由は 400
        assert!(matches!(
            suspend_user_from_report(
                &deps_with(store.clone(), None),
                AdminId(1),
                ReportId(20),
                "  "
            )
            .await,
            Err(DomainError::Invalid(_))
        ));

        let out = suspend_user_from_report(
            &deps_with(store.clone(), None),
            AdminId(1),
            ReportId(20),
            "嫌がらせ・誹謗中傷のため",
        )
        .await
        .expect("suspended");
        assert_eq!(out.status, ReportStatus::Resolved);
        assert_eq!(out.action_detail, "アカウント停止");
        assert_eq!(out.suspended_user_id, UserId(5));

        let s = store.lock().expect("lock");
        assert!(s.committed);
        assert_eq!(
            s.suspended_accounts,
            vec![(GoogleAccountId(500), "嫌がらせ・誹謗中傷のため".into())]
        );
        assert_eq!(s.revoked_accounts, vec![GoogleAccountId(500)]);
        assert_eq!(s.resolved_reports, vec![(ReportId(20), "アカウント停止".into())]);
        assert_eq!(
            s.logs,
            vec![(
                AdminId(1),
                AdminOperation::SuspendUser,
                5,
                Some("report_id=20,reason=嫌がらせ・誹謗中傷のため".into())
            )]
        );
    }

    #[tokio::test]
    async fn sd26_すでに利用停止中のユーザーへの停止操作は409でコミットしない() {
        let store = Arc::new(Mutex::new(FakeStore {
            locked: Some(LockedReportForAction {
                report_id: ReportId(21),
                status: ReportStatus::Pending,
                target_type: ReportTargetType::Post,
                target_id: 50,
                target_is_deleted: false,
                target_user_id: UserId(5),
                target_google_account_id: GoogleAccountId(500),
                target_user_status: UserStatus::Suspended,
            }),
            ..Default::default()
        }));
        assert!(matches!(
            suspend_user_from_report(
                &deps_with(store.clone(), None),
                AdminId(1),
                ReportId(21),
                "スパム"
            )
            .await,
            Err(DomainError::Conflict(_))
        ));
        let s = store.lock().expect("lock");
        assert!(!s.committed);
        assert!(s.suspended_accounts.is_empty());
        assert!(s.logs.is_empty());
    }

    fn locked_pending(
        target_type: ReportTargetType,
        target_is_deleted: bool,
    ) -> LockedReportForAction {
        LockedReportForAction {
            report_id: ReportId(30),
            status: ReportStatus::Pending,
            target_type,
            target_id: 50,
            target_is_deleted,
            target_user_id: UserId(5),
            target_google_account_id: GoogleAccountId(500),
            target_user_status: UserStatus::Active,
        }
    }

    #[tokio::test]
    async fn sd26_開いた時点で本人が消していた投稿は投稿は削除済みとして対応済みにする() {
        let store = Arc::new(Mutex::new(FakeStore {
            locked: Some(locked_pending(ReportTargetType::Post, true)),
            ..Default::default()
        }));
        let out = resolve_report(
            &deps_with(store.clone(), None),
            ReportId(30),
            ResolveReportAction::AlreadyDeleted,
        )
        .await
        .expect("resolved");
        assert_eq!(out.action_detail, "投稿は削除済み");
        let s = store.lock().expect("lock");
        assert!(s.committed);
        assert_eq!(s.resolved_reports, vec![(ReportId(30), "投稿は削除済み".into())]);
        assert!(s.logs.is_empty());
    }

    #[tokio::test]
    async fn sd26_削除済みの対応はユーザーの通報には使えず400でコミットしない() {
        let store = Arc::new(Mutex::new(FakeStore {
            locked: Some(locked_pending(ReportTargetType::User, true)),
            ..Default::default()
        }));
        assert!(matches!(
            resolve_report(
                &deps_with(store.clone(), None),
                ReportId(30),
                ResolveReportAction::AlreadyDeleted
            )
            .await,
            Err(DomainError::Invalid(_))
        ));
        assert!(!store.lock().expect("lock").committed);
    }

    #[tokio::test]
    async fn sd26_条件付き更新が0行なら409でコミットしない() {
        // 閉じる: 通報の更新が 0 行(ロックの後に誰かが対応済みにした)
        let store = Arc::new(Mutex::new(FakeStore {
            locked: Some(locked_pending(ReportTargetType::Post, false)),
            mark_resolved_returns: Some(false),
            ..Default::default()
        }));
        assert!(matches!(
            close_report(&deps_with(store.clone(), None), AdminId(1), ReportId(30)).await,
            Err(DomainError::Conflict(_))
        ));
        {
            let s = store.lock().expect("lock");
            assert!(!s.committed);
            assert!(s.logs.is_empty());
        }

        // 削除後の対応済み: 通報の更新が 0 行
        let store = Arc::new(Mutex::new(FakeStore {
            locked: Some(locked_pending(ReportTargetType::Post, true)),
            mark_resolved_returns: Some(false),
            ..Default::default()
        }));
        assert!(matches!(
            resolve_report(
                &deps_with(store.clone(), None),
                ReportId(30),
                ResolveReportAction::PostDeleted
            )
            .await,
            Err(DomainError::Conflict(_))
        ));
        assert!(!store.lock().expect("lock").committed);

        // 停止: Googleアカウントの更新が 0 行(ロックの後に停止された)
        let store = Arc::new(Mutex::new(FakeStore {
            locked: Some(locked_pending(ReportTargetType::User, false)),
            suspend_returns: Some(false),
            ..Default::default()
        }));
        assert!(matches!(
            suspend_user_from_report(
                &deps_with(store.clone(), None),
                AdminId(1),
                ReportId(30),
                "スパム"
            )
            .await,
            Err(DomainError::Conflict(_))
        ));
        {
            let s = store.lock().expect("lock");
            assert!(!s.committed);
            assert!(s.revoked_accounts.is_empty());
            assert!(s.resolved_reports.is_empty());
            assert!(s.logs.is_empty());
        }

        // 停止: 停止はできたが通報の更新が 0 行
        let store = Arc::new(Mutex::new(FakeStore {
            locked: Some(locked_pending(ReportTargetType::User, false)),
            mark_resolved_returns: Some(false),
            ..Default::default()
        }));
        assert!(matches!(
            suspend_user_from_report(
                &deps_with(store.clone(), None),
                AdminId(1),
                ReportId(30),
                "スパム"
            )
            .await,
            Err(DomainError::Conflict(_))
        ));
        let s = store.lock().expect("lock");
        assert!(!s.committed);
        assert!(s.logs.is_empty());
    }
}
