//! sd30 管理者一覧画面ctl と sd31 管理者アカウント追加画面ctl のユースケース。
//! 仕様: product-specs/管理者.md(権限区分なし: ADR-0049、追加・停止は申請→2名承認)。
use std::collections::HashSet;
use std::sync::Arc;

use crate::domain::admin::{
    AdminListItem, AdminRepo, AdminStatus, validate_admin_name, validate_admin_school_email,
};
use crate::domain::admin_operation_log::{AdminOperation, AdminOperationLogRepo};
use crate::domain::auto_login_token::AdminId;
use crate::domain::clock::Clock;
use crate::domain::error::{DomainError, DomainResult};
use crate::domain::media::{MediaStorage, is_admin_profile_storage_path};
use crate::domain::permission_request::{
    AddAdminTarget, NewPermissionRequest, PermissionRequestId, PermissionRequestRepo,
    PermissionRequestTarget, validate_request_reason,
};

/// sd30・sd31 が使う外部依存。
#[derive(Clone)]
pub struct AdminAccountsDeps {
    pub admins: Arc<dyn AdminRepo>,
    pub permission_requests: Arc<dyn PermissionRequestRepo>,
    pub admin_operation_logs: Arc<dyn AdminOperationLogRepo>,
    /// 一覧・詳細の `admin-profiles/...` 画像を署名付き閲覧 URL にする(ADR-0069)。
    pub media_storage: Arc<dyn MediaStorage>,
    pub clock: Arc<dyn Clock>,
    pub allowed_hd: String,
}

/// sd30-2〜9: 管理者一覧を取得する(自分と停止申請中の印を付ける、権限は返さない: ADR-0049)。
pub async fn list_admins(
    deps: &AdminAccountsDeps,
    viewer_id: AdminId,
) -> DomainResult<Vec<AdminListItem>> {
    // sd30-3〜5: 管理者を取得する()
    let admins = deps.admins.list_all().await?;
    // sd30-6〜8: 停止申請中の管理者を取得する()
    let pending: HashSet<AdminId> =
        deps.permission_requests.list_pending_suspend_target_ids().await?.into_iter().collect();

    let items: Vec<AdminListItem> = admins
        .into_iter()
        .map(|a| {
            let has_pending = pending.contains(&a.admin_id);
            AdminListItem::from_admin(a, viewer_id, has_pending)
        })
        .collect();
    Ok(sign_admin_list_images(deps, items).await)
}

/// sd30-25〜26: 指定した管理者の詳細を取得する。
pub async fn get_admin_detail(
    deps: &AdminAccountsDeps,
    viewer_id: AdminId,
    target_admin_id: AdminId,
) -> DomainResult<AdminListItem> {
    let Some(admin) = deps.admins.find_by_id(target_admin_id).await? else {
        return Err(DomainError::NotFound);
    };
    let pending = deps.permission_requests.list_pending_suspend_target_ids().await?;
    let has_pending = pending.contains(&admin.admin_id);
    let item = AdminListItem::from_admin(admin, viewer_id, has_pending);
    sign_admin_list_images(deps, vec![item]).await.pop().ok_or(DomainError::NotFound)
}

/// 一覧・詳細の `image_url` のうち `admin-profiles/...` の保存先パスを、まとめて署名付き閲覧 URL に変える
/// (プロフィール取得 sd34 と同じ扱い: ADR-0069)。
/// 署名に失敗した保存先(1 件ごとの `None`、またはストレージに届かない `Err`)は `image_url` を `None` にし、
/// 一覧全体は落とさない。`admin-profiles/` 以外の値は署名に回さず、プロフィール取得と同じくそのまま返す。
async fn sign_admin_list_images(
    deps: &AdminAccountsDeps,
    mut items: Vec<AdminListItem>,
) -> Vec<AdminListItem> {
    let targets: Vec<usize> = items
        .iter()
        .enumerate()
        .filter(|(_, it)| it.image_url.as_deref().is_some_and(is_admin_profile_storage_path))
        .map(|(i, _)| i)
        .collect();
    if targets.is_empty() {
        return items;
    }
    let paths: Vec<String> = targets.iter().filter_map(|&i| items[i].image_url.clone()).collect();
    let signed = match deps.media_storage.issue_download_urls(&paths).await {
        Ok(urls) if urls.len() == paths.len() => urls,
        _ => vec![None; paths.len()],
    };
    for (i, url) in targets.into_iter().zip(signed) {
        items[i].image_url = url;
    }
    items
}

/// sd30-14〜20: 管理者の停止を申請する(管理者ID・申請理由)。
pub async fn request_suspend_admin(
    deps: &AdminAccountsDeps,
    requester_id: AdminId,
    target_admin_id: AdminId,
    reason: &str,
) -> DomainResult<PermissionRequestId> {
    // sd30-13: 申請理由の検証
    let reason = validate_request_reason(reason)?;
    if requester_id == target_admin_id {
        return Err(DomainError::Invalid("自分自身の停止は申請できない".into()));
    }

    let Some(target) = deps.admins.find_by_id(target_admin_id).await? else {
        return Err(DomainError::NotFound);
    };
    if target.admin_status == AdminStatus::Suspended {
        return Err(DomainError::Conflict("この管理者はすでに停止中".into()));
    }

    let pending_ids = deps.permission_requests.list_pending_suspend_target_ids().await?;
    if pending_ids.contains(&target_admin_id) {
        return Err(DomainError::Conflict("この管理者はすでに停止申請中".into()));
    }

    let now = deps.clock.now();
    let target_summary = format!("{} ({})", target.admin_name, target.admin_email);
    // sd30-15〜17: 管理操作権限申請を登録する(対象操作：管理者アカウント停止、対象管理者ID: ADR-0042)
    let request_id = deps
        .permission_requests
        .create(&NewPermissionRequest {
            requester_id,
            target: PermissionRequestTarget::SuspendAdmin { target_admin_id, target_summary },
            request_reason: reason.clone(),
            requested_at: now,
        })
        .await?;

    // sd30-18〜20: 停止申請を記録する(種別 5、対象ID = 申請ID: ADR-0051)
    let detail = format!("対象管理者ID={}: {}", target_admin_id.0, reason);
    deps.admin_operation_logs
        .record(requester_id, AdminOperation::RequestSuspendAdmin, request_id.0, Some(&detail), now)
        .await?;

    Ok(request_id)
}

/// sd31-5〜14: 管理者の追加を申請する(名前・メールアドレス・申請理由。権限は受け取らない: ADR-0049)。
pub async fn request_add_admin(
    deps: &AdminAccountsDeps,
    requester_id: AdminId,
    name: &str,
    email: &str,
    reason: &str,
) -> DomainResult<PermissionRequestId> {
    // sd31-4: 入力内容の確認
    let admin_name = validate_admin_name(name)?;
    let admin_email = validate_admin_school_email(email, &deps.allowed_hd)?;
    let reason = validate_request_reason(reason)?;

    // sd31-6〜8: 登録済みのメールアドレスか確認する
    if deps.admins.exists_by_email(&admin_email).await? {
        return Err(DomainError::Conflict("すでに管理者として登録されている".into()));
    }

    let now = deps.clock.now();
    // sd31-9〜11: 管理操作権限申請を登録する(対象操作：管理者アカウント作成)
    let request_id = deps
        .permission_requests
        .create(&NewPermissionRequest {
            requester_id,
            target: PermissionRequestTarget::AddAdmin(AddAdminTarget {
                admin_name: admin_name.clone(),
                admin_email: admin_email.clone(),
            }),
            request_reason: reason.clone(),
            requested_at: now,
        })
        .await?;

    // sd31-12〜14: 管理者の追加申請を記録する(種別 4、対象ID = 申請ID: ADR-0051)
    let detail = format!("{admin_name} ({admin_email}): {reason}");
    deps.admin_operation_logs
        .record(requester_id, AdminOperation::RequestAddAdmin, request_id.0, Some(&detail), now)
        .await?;

    Ok(request_id)
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use async_trait::async_trait;
    use chrono::{DateTime, TimeZone, Utc};

    use super::*;
    use crate::domain::admin::Admin;
    use crate::domain::admin_operation_log::AdminOperationLogEntry;
    use crate::domain::google_account::GoogleAccountId;
    use crate::domain::media::{IssuedUploadUrl, StoredObjectInfo};
    use crate::domain::permission_request::{ApprovalTx, PermissionRequestItem};

    struct FixedClock(DateTime<Utc>);
    impl Clock for FixedClock {
        fn now(&self) -> DateTime<Utc> {
            self.0
        }
    }

    #[derive(Default)]
    struct FakeAdmins(Mutex<HashMap<AdminId, Admin>>);
    #[async_trait]
    impl AdminRepo for FakeAdmins {
        async fn find_by_id(&self, id: AdminId) -> DomainResult<Option<Admin>> {
            Ok(self.0.lock().expect("lock").get(&id).cloned())
        }
        async fn find_status(&self, id: AdminId) -> DomainResult<Option<AdminStatus>> {
            Ok(self.0.lock().expect("lock").get(&id).map(|a| a.admin_status))
        }
        async fn find_by_google_account(
            &self,
            _sub: GoogleAccountId,
        ) -> DomainResult<Option<Admin>> {
            Ok(None)
        }
        async fn find_unlinked_by_email(&self, _email: &str) -> DomainResult<Option<Admin>> {
            Ok(None)
        }
        async fn exists_by_email(&self, email: &str) -> DomainResult<bool> {
            Ok(self.0.lock().expect("lock").values().any(|a| a.admin_email == email))
        }
        async fn list_all(&self) -> DomainResult<Vec<Admin>> {
            let mut list: Vec<_> = self.0.lock().expect("lock").values().cloned().collect();
            list.sort_by_key(|a| a.admin_id.0);
            Ok(list)
        }
        async fn link_google_account(
            &self,
            _id: AdminId,
            _sub: GoogleAccountId,
        ) -> DomainResult<()> {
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

    #[derive(Default)]
    struct FakeRequests {
        created: Mutex<Vec<(PermissionRequestId, NewPermissionRequest)>>,
        pending_suspend: Mutex<Vec<AdminId>>,
    }

    #[async_trait]
    impl PermissionRequestRepo for FakeRequests {
        async fn create(&self, req: &NewPermissionRequest) -> DomainResult<PermissionRequestId> {
            let mut created = self.created.lock().expect("lock");
            let id = PermissionRequestId((created.len() as i64) + 1);
            if let PermissionRequestTarget::SuspendAdmin { target_admin_id, .. } = &req.target {
                self.pending_suspend.lock().expect("lock").push(*target_admin_id);
            }
            created.push((id, req.clone()));
            Ok(id)
        }
        async fn list_pending_suspend_target_ids(&self) -> DomainResult<Vec<AdminId>> {
            Ok(self.pending_suspend.lock().expect("lock").clone())
        }
        async fn list_by_others(&self, _id: AdminId) -> DomainResult<Vec<PermissionRequestItem>> {
            Ok(vec![])
        }
        async fn list_by_requester(
            &self,
            _id: AdminId,
        ) -> DomainResult<Vec<PermissionRequestItem>> {
            Ok(vec![])
        }
        async fn begin_approval(&self) -> DomainResult<Box<dyn ApprovalTx>> {
            unreachable!("not used here")
        }
    }

    #[derive(Default)]
    struct FakeLogs(Mutex<Vec<(AdminId, AdminOperation, i64)>>);
    #[async_trait]
    impl AdminOperationLogRepo for FakeLogs {
        async fn record(
            &self,
            admin_id: AdminId,
            operation: AdminOperation,
            target_id: i64,
            _detail: Option<&str>,
            _at: DateTime<Utc>,
        ) -> DomainResult<()> {
            self.0.lock().expect("lock").push((admin_id, operation, target_id));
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

    /// 署名の代わり。`missing_sign` の保存先は 1 件ごとに `None`、`unreachable` なら全体を `Err` にする
    /// (本物のストレージと同じ失敗の仕方)。受け取った保存先を記録する。
    #[derive(Default)]
    struct FakeMediaStorage {
        missing_sign: Mutex<Vec<String>>,
        unreachable: Mutex<bool>,
        signed_requests: Mutex<Vec<Vec<String>>>,
    }
    #[async_trait]
    impl MediaStorage for FakeMediaStorage {
        async fn issue_upload_url(
            &self,
            _storage_path: &str,
            _content_type: &str,
            _max_bytes: u64,
        ) -> DomainResult<IssuedUploadUrl> {
            unreachable!("not used here")
        }
        async fn issue_download_urls(
            &self,
            storage_paths: &[String],
        ) -> DomainResult<Vec<Option<String>>> {
            self.signed_requests.lock().expect("lock").push(storage_paths.to_vec());
            if *self.unreachable.lock().expect("lock") {
                return Err(DomainError::Internal("storage unreachable".into()));
            }
            let missing = self.missing_sign.lock().expect("lock");
            Ok(storage_paths
                .iter()
                .map(|p| (!missing.contains(p)).then(|| format!("https://signed.example/{p}")))
                .collect())
        }
        async fn stat(&self, _storage_path: &str) -> DomainResult<Option<StoredObjectInfo>> {
            unreachable!("not used here")
        }
    }

    fn now() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 17, 12, 0, 0).single().expect("time")
    }

    fn seed_deps() -> (AdminAccountsDeps, Arc<FakeAdmins>, Arc<FakeRequests>, Arc<FakeLogs>) {
        let admins = Arc::new(FakeAdmins::default());
        admins.0.lock().expect("lock").insert(
            AdminId(1),
            Admin {
                admin_id: AdminId(1),
                google_account_id: Some(GoogleAccountId(101)),
                admin_email: "dev-admin@g.neec.ac.jp".into(),
                admin_name: "管理者1".into(),
                image_url: None,
                admin_status: AdminStatus::Active,
                created_at: now(),
                last_login_at: Some(now()),
            },
        );
        admins.0.lock().expect("lock").insert(
            AdminId(2),
            Admin {
                admin_id: AdminId(2),
                google_account_id: Some(GoogleAccountId(102)),
                admin_email: "dev-admin2@g.neec.ac.jp".into(),
                admin_name: "管理者2".into(),
                image_url: None,
                admin_status: AdminStatus::Active,
                created_at: now(),
                last_login_at: None,
            },
        );
        admins.0.lock().expect("lock").insert(
            AdminId(3),
            Admin {
                admin_id: AdminId(3),
                google_account_id: None,
                admin_email: "suspended@g.neec.ac.jp".into(),
                admin_name: "停止管理者".into(),
                image_url: None,
                admin_status: AdminStatus::Suspended,
                created_at: now(),
                last_login_at: None,
            },
        );
        let reqs = Arc::new(FakeRequests::default());
        let logs = Arc::new(FakeLogs::default());
        let deps = AdminAccountsDeps {
            admins: admins.clone(),
            permission_requests: reqs.clone(),
            admin_operation_logs: logs.clone(),
            media_storage: Arc::new(FakeMediaStorage::default()),
            clock: Arc::new(FixedClock(now())),
            allowed_hd: "g.neec.ac.jp".into(),
        };
        (deps, admins, reqs, logs)
    }

    fn set_image(admins: &FakeAdmins, id: AdminId, url: &str) {
        admins.0.lock().expect("lock").get_mut(&id).expect("admin").image_url = Some(url.into());
    }

    #[tokio::test]
    async fn 管理者一覧と詳細の画像はadmin_profilesだけまとめて署名し失敗した1件だけnoneにする() {
        let (mut deps, admins, _, _) = seed_deps();
        let storage = Arc::new(FakeMediaStorage::default());
        deps.media_storage = storage.clone();
        set_image(&admins, AdminId(1), "admin-profiles/1/a.png");
        set_image(&admins, AdminId(2), "admin-profiles/2/b.jpg");
        set_image(&admins, AdminId(3), "https://example.com/legacy.png");
        storage.missing_sign.lock().expect("lock").push("admin-profiles/2/b.jpg".into());

        let list = list_admins(&deps, AdminId(1)).await.expect("list");
        assert_eq!(list.len(), 3);
        assert_eq!(
            list[0].image_url.as_deref(),
            Some("https://signed.example/admin-profiles/1/a.png")
        );
        assert_eq!(list[1].image_url, None);
        // admin-profiles/ 以外は署名に回さない(プロフィール取得 sd34 と同じくそのまま)
        assert_eq!(list[2].image_url.as_deref(), Some("https://example.com/legacy.png"));
        // 1 回にまとめて、admin-profiles/ の保存先だけを渡す
        assert_eq!(
            storage.signed_requests.lock().expect("lock").as_slice(),
            &[vec!["admin-profiles/1/a.png".to_string(), "admin-profiles/2/b.jpg".to_string()]]
        );

        let detail = get_admin_detail(&deps, AdminId(1), AdminId(1)).await.expect("detail");
        assert_eq!(
            detail.image_url.as_deref(),
            Some("https://signed.example/admin-profiles/1/a.png")
        );
        let detail2 = get_admin_detail(&deps, AdminId(1), AdminId(2)).await.expect("detail2");
        assert_eq!(detail2.image_url, None);
    }

    #[tokio::test]
    async fn 管理者一覧はストレージに届かなくても落ちず保存先パスを返さない() {
        let (mut deps, admins, _, _) = seed_deps();
        let storage = Arc::new(FakeMediaStorage::default());
        *storage.unreachable.lock().expect("lock") = true;
        deps.media_storage = storage.clone();
        set_image(&admins, AdminId(1), "admin-profiles/1/a.png");

        let list = list_admins(&deps, AdminId(1)).await.expect("list must not fail");
        assert_eq!(list.len(), 3);
        assert!(list.iter().all(|a| a.image_url.is_none()));
        let detail = get_admin_detail(&deps, AdminId(1), AdminId(1)).await.expect("detail");
        assert_eq!(detail.image_url, None);

        // 画像が 1 件も無ければストレージを呼ばない
        let (mut deps, _, _, _) = seed_deps();
        let storage = Arc::new(FakeMediaStorage::default());
        deps.media_storage = storage.clone();
        list_admins(&deps, AdminId(1)).await.expect("list");
        assert!(storage.signed_requests.lock().expect("lock").is_empty());
    }

    #[tokio::test]
    async fn 管理者一覧は自分と停止申請中の印を付ける() {
        let (deps, _, reqs, _) = seed_deps();
        reqs.pending_suspend.lock().expect("lock").push(AdminId(2));

        let list = list_admins(&deps, AdminId(1)).await.expect("list");
        assert_eq!(list.len(), 3);
        assert!(list[0].is_self);
        assert!(!list[0].has_pending_suspend_request);
        assert!(!list[1].is_self);
        assert!(list[1].has_pending_suspend_request);
    }

    #[tokio::test]
    async fn 管理者停止申請は検証と重複確認を行いログ種別5を記録する() {
        let (deps, _, _, logs) = seed_deps();

        // 空理由は 400
        assert!(matches!(
            request_suspend_admin(&deps, AdminId(1), AdminId(2), "  ").await,
            Err(DomainError::Invalid(_))
        ));
        // 自分自身は 400
        assert!(matches!(
            request_suspend_admin(&deps, AdminId(1), AdminId(1), "理由").await,
            Err(DomainError::Invalid(_))
        ));
        // 存在しない管理者は 404
        assert!(matches!(
            request_suspend_admin(&deps, AdminId(1), AdminId(999), "理由").await,
            Err(DomainError::NotFound)
        ));
        // すでに停止中は 409
        assert!(matches!(
            request_suspend_admin(&deps, AdminId(1), AdminId(3), "理由").await,
            Err(DomainError::Conflict(_))
        ));

        // 正常申請
        let req_id =
            request_suspend_admin(&deps, AdminId(1), AdminId(2), "異動のため").await.expect("ok");
        assert_eq!(req_id, PermissionRequestId(1));
        assert_eq!(
            *logs.0.lock().expect("lock"),
            vec![(AdminId(1), AdminOperation::RequestSuspendAdmin, 1)]
        );

        // 重複申請は 409
        assert!(matches!(
            request_suspend_admin(&deps, AdminId(1), AdminId(2), "重複").await,
            Err(DomainError::Conflict(_))
        ));
    }

    #[tokio::test]
    async fn 管理者追加申請はドメインと重複を確認しログ種別4を記録する() {
        let (deps, _, _, logs) = seed_deps();

        // 学外ドメインは 400
        assert!(matches!(
            request_add_admin(&deps, AdminId(1), "新人", "new@gmail.com", "理由").await,
            Err(DomainError::Invalid(_))
        ));
        // 登録済みメールは 409
        assert!(matches!(
            request_add_admin(&deps, AdminId(1), "重複", "dev-admin@g.neec.ac.jp", "理由").await,
            Err(DomainError::Conflict(_))
        ));

        // 正常申請
        let req_id = request_add_admin(&deps, AdminId(1), "新人", "new-admin@g.neec.ac.jp", "増員")
            .await
            .expect("ok");
        assert_eq!(req_id, PermissionRequestId(1));
        assert_eq!(
            *logs.0.lock().expect("lock"),
            vec![(AdminId(1), AdminOperation::RequestAddAdmin, 1)]
        );
    }
}
