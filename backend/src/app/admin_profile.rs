//! sd34 管理者プロフィール画面ctl と sd35 管理者プロフィール編集画面ctl のユースケース。
//! 仕様: product-specs/管理者.md(権限区分なし: ADR-0049)、ADR-0051、ADR-0069。
use std::sync::Arc;

use crate::domain::admin::{Admin, AdminProfile, AdminRepo};
use crate::domain::admin_operation_log::{AdminOperation, AdminOperationLogRepo};
use crate::domain::auto_login_token::{AdminId, AutoLoginTokenRepo, TokenGenerator, TokenHasher};
use crate::domain::clock::Clock;
use crate::domain::error::{DomainError, DomainResult};
use crate::domain::media::{
    IssuedUploadUrl, MAX_ADMIN_PROFILE_IMAGE_BYTES, MediaStorage, UploadFileSpec,
    is_admin_profile_storage_path, validate_admin_profile_image_ref,
    validate_admin_profile_stored_object, validate_admin_profile_upload_request,
};

/// sd34・sd35 が使う外部依存。
#[derive(Clone)]
pub struct AdminProfileDeps {
    pub admins: Arc<dyn AdminRepo>,
    pub auto_login_tokens: Arc<dyn AutoLoginTokenRepo>,
    pub admin_operation_logs: Arc<dyn AdminOperationLogRepo>,
    pub media_storage: Arc<dyn MediaStorage>,
    pub token_generator: Arc<dyn TokenGenerator>,
    pub token_hasher: Arc<dyn TokenHasher>,
    pub clock: Arc<dyn Clock>,
}

/// sd34-2〜5・sd35-2〜5: 自分のプロフィールを取得する(`admin-profiles/...` は署名付き閲覧 URL へ変換)。
pub async fn get_profile(deps: &AdminProfileDeps, admin_id: AdminId) -> DomainResult<AdminProfile> {
    let Some(admin) = deps.admins.find_by_id(admin_id).await? else {
        return Err(DomainError::NotFound);
    };
    Ok(hydrate_admin_profile(deps, admin).await)
}

/// sd35-14〜16: 管理者プロフィール画像の一時アップロード URL を発行する(JPG・PNG、5 MB 以下)。
pub async fn issue_profile_image_upload_url(
    deps: &AdminProfileDeps,
    admin_id: AdminId,
    file: &UploadFileSpec,
) -> DomainResult<IssuedUploadUrl> {
    // sd35-15: 種類・件数・容量を確認する
    let ext = validate_admin_profile_upload_request(file)?;
    let rand = deps.token_generator.generate()?;
    let key_token: String = rand.as_str().chars().take(32).collect();
    let storage_path = format!("admin-profiles/{}/{}.{}", admin_id.0, key_token, ext);
    // sd35-16: 一時アップロード URL を発行する
    deps.media_storage
        .issue_upload_url(&storage_path, file.content_type.trim(), MAX_ADMIN_PROFILE_IMAGE_BYTES)
        .await
}

/// sd35-18〜25: プロフィール画像を更新する(空または None で初期画像へ戻す = NULL)。
pub async fn update_profile_image(
    deps: &AdminProfileDeps,
    admin_id: AdminId,
    image_url: Option<&str>,
) -> DomainResult<AdminProfile> {
    let Some(current) = deps.admins.find_by_id(admin_id).await? else {
        return Err(DomainError::NotFound);
    };
    // sd35-18〜19: 本人の保存先パス(admin-profiles/{admin_id}/…)か空・None のみ許可
    let validated = validate_admin_profile_image_ref(admin_id, image_url)?;
    if let Some(ref path) = validated
        && current.image_url.as_deref() != Some(path.as_str())
    {
        // ADR-0069: アップロード済みの実ファイルが存在し、JPG/PNG・5 MB 以下であることを確認する
        let info = deps.media_storage.stat(path).await?.ok_or_else(|| {
            DomainError::Invalid(format!("画像ファイルがアップロードされていない: {path}"))
        })?;
        validate_admin_profile_stored_object(path, &info)?;
    }

    // sd35-20〜22: プロフィール画像を更新する(画像アドレス)
    let Some(updated) = deps.admins.update_image_url(admin_id, validated.as_deref()).await? else {
        return Err(DomainError::NotFound);
    };

    // sd35-23〜25: プロフィールの編集を記録する(種別 3、対象ID = 自分の管理者ID: ADR-0051)
    let detail = if validated.is_some() { "画像更新" } else { "画像削除" };
    deps.admin_operation_logs
        .record(admin_id, AdminOperation::EditProfile, admin_id.0, Some(detail), deps.clock.now())
        .await?;

    Ok(hydrate_admin_profile(deps, updated).await)
}

/// sd34-12〜17: ログアウトする(自動ログイントークンを削除し、ログアウトを記録する)。
pub async fn logout(
    deps: &AdminProfileDeps,
    admin_id: AdminId,
    raw_token: &str,
) -> DomainResult<()> {
    let token_hash = deps.token_hasher.hash(raw_token);
    // sd34-13〜14: 自動ログイントークンを削除する()
    deps.auto_login_tokens.delete_by_hash(&token_hash).await?;

    // sd34-15〜17: ログアウトを記録する(種別 2、対象ID = 自分の管理者ID: ADR-0051)
    deps.admin_operation_logs
        .record(admin_id, AdminOperation::Logout, admin_id.0, None, deps.clock.now())
        .await?;

    Ok(())
}

/// `admin-profiles/...` の保存先パスを署名付き閲覧 URL に変換する。
/// 署名に失敗してもプロフィール取得全体を 500 にせず、`image_url` のみ `None` にする(ADR-0069)。
async fn hydrate_admin_profile(deps: &AdminProfileDeps, admin: Admin) -> AdminProfile {
    let mut profile = AdminProfile::from(admin);
    let Some(raw) = profile.image_url.as_deref() else {
        return profile;
    };
    if !is_admin_profile_storage_path(raw) {
        return profile;
    }
    let signed = deps
        .media_storage
        .issue_download_urls(&[raw.to_string()])
        .await
        .ok()
        .and_then(|mut urls| urls.pop())
        .flatten();
    profile.image_url = signed;
    profile
}

#[cfg(test)]
mod tests {
    use std::collections::{HashMap, HashSet};
    use std::sync::Mutex;

    use async_trait::async_trait;
    use chrono::{DateTime, TimeZone, Utc};

    use super::*;
    use crate::domain::admin::AdminStatus;
    use crate::domain::admin_operation_log::AdminOperationLogEntry;
    use crate::domain::auto_login_token::{AutoLoginToken, Principal, RawToken, TokenHash};
    use crate::domain::google_account::GoogleAccountId;
    use crate::domain::media::{StoredObjectInfo, UPLOAD_URL_TTL_SECS};
    use crate::domain::user::UserId;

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

    struct FakeHasher;
    impl TokenHasher for FakeHasher {
        fn hash(&self, raw: &str) -> TokenHash {
            let mut acc: u128 = 0xcbf29ce484222325;
            for b in raw.bytes() {
                acc = acc.wrapping_mul(0x100000001b3) ^ u128::from(b);
            }
            TokenHash::new(format!("{acc:032x}{acc:032x}")).expect("hex")
        }
    }

    #[derive(Default)]
    struct FakeMediaStorage {
        objects: Mutex<HashMap<String, StoredObjectInfo>>,
        missing_sign: Mutex<HashSet<String>>,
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
            let missing = self.missing_sign.lock().expect("lock");
            Ok(storage_paths
                .iter()
                .map(|p| {
                    if missing.contains(p) {
                        None
                    } else {
                        Some(format!("https://signed.example/{p}"))
                    }
                })
                .collect())
        }

        async fn stat(&self, storage_path: &str) -> DomainResult<Option<StoredObjectInfo>> {
            Ok(self.objects.lock().expect("lock").get(storage_path).cloned())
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
        async fn exists_by_email(&self, _email: &str) -> DomainResult<bool> {
            Ok(false)
        }
        async fn list_all(&self) -> DomainResult<Vec<Admin>> {
            Ok(vec![])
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
            id: AdminId,
            url: Option<&str>,
        ) -> DomainResult<Option<Admin>> {
            let mut g = self.0.lock().expect("lock");
            if let Some(a) = g.get_mut(&id) {
                a.image_url = url.map(String::from);
                return Ok(Some(a.clone()));
            }
            Ok(None)
        }
    }

    #[derive(Default)]
    struct FakeTokens(Mutex<HashMap<TokenHash, AutoLoginToken>>);
    #[async_trait]
    impl AutoLoginTokenRepo for FakeTokens {
        async fn find_by_hash(&self, h: &TokenHash) -> DomainResult<Option<AutoLoginToken>> {
            Ok(self.0.lock().expect("lock").get(h).cloned())
        }
        async fn insert(&self, t: &AutoLoginToken) -> DomainResult<()> {
            self.0.lock().expect("lock").insert(t.token_hash.clone(), t.clone());
            Ok(())
        }
        async fn delete_by_hash(&self, h: &TokenHash) -> DomainResult<()> {
            self.0.lock().expect("lock").remove(h);
            Ok(())
        }
        async fn delete_all_by_user(&self, user_id: UserId) -> DomainResult<()> {
            self.0.lock().expect("lock").retain(|_, t| t.owner != Principal::User(user_id));
            Ok(())
        }
    }

    type AdminLogRecord = (AdminId, AdminOperation, i64, Option<String>);

    #[derive(Default)]
    struct FakeLogs(Mutex<Vec<AdminLogRecord>>);
    #[async_trait]
    impl AdminOperationLogRepo for FakeLogs {
        async fn record(
            &self,
            admin_id: AdminId,
            operation: AdminOperation,
            target_id: i64,
            detail: Option<&str>,
            _at: DateTime<Utc>,
        ) -> DomainResult<()> {
            self.0.lock().expect("lock").push((
                admin_id,
                operation,
                target_id,
                detail.map(String::from),
            ));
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

    #[tokio::test]
    async fn プロフィール取得と画像アップロード更新削除とログアウトが動作する() {
        let now = Utc.with_ymd_and_hms(2026, 12, 17, 12, 0, 0).single().expect("time");
        let admins = Arc::new(FakeAdmins::default());
        admins.0.lock().expect("lock").insert(
            AdminId(1),
            Admin {
                admin_id: AdminId(1),
                google_account_id: Some(GoogleAccountId(101)),
                admin_email: "dev-admin@g.neec.ac.jp".into(),
                admin_name: "管理者太郎".into(),
                image_url: None,
                admin_status: AdminStatus::Active,
                created_at: now,
                last_login_at: Some(now),
            },
        );
        let tokens = Arc::new(FakeTokens::default());
        let raw = "f".repeat(64);
        let hash = FakeHasher.hash(&raw);
        tokens
            .insert(&AutoLoginToken::issue(hash.clone(), Principal::Admin(AdminId(1)), now))
            .await
            .expect("insert");
        let logs = Arc::new(FakeLogs::default());
        let storage = Arc::new(FakeMediaStorage::default());
        let deps = AdminProfileDeps {
            admins,
            auto_login_tokens: tokens.clone(),
            admin_operation_logs: logs.clone(),
            media_storage: storage.clone(),
            token_generator: Arc::new(FixedTokenGen),
            token_hasher: Arc::new(FakeHasher),
            clock: Arc::new(FixedClock(now)),
        };

        let profile = get_profile(&deps, AdminId(1)).await.expect("profile");
        assert_eq!(profile.admin_name, "管理者太郎");
        assert!(matches!(get_profile(&deps, AdminId(99)).await, Err(DomainError::NotFound)));

        // sd35-14〜16: JPG/PNG 以外・5MB 超は 400
        assert!(matches!(
            issue_profile_image_upload_url(
                &deps,
                AdminId(1),
                &UploadFileSpec { content_type: "image/webp".into(), size_bytes: 1024 },
            )
            .await,
            Err(DomainError::Invalid(_))
        ));
        assert!(matches!(
            issue_profile_image_upload_url(
                &deps,
                AdminId(1),
                &UploadFileSpec {
                    content_type: "image/png".into(),
                    size_bytes: MAX_ADMIN_PROFILE_IMAGE_BYTES + 1,
                },
            )
            .await,
            Err(DomainError::Invalid(_))
        ));

        let issued = issue_profile_image_upload_url(
            &deps,
            AdminId(1),
            &UploadFileSpec { content_type: "image/png".into(), size_bytes: 2048 },
        )
        .await
        .expect("issue url");
        assert!(issued.storage_path.starts_with("admin-profiles/1/"));
        assert!(issued.storage_path.ends_with(".png"));

        // 外部 URL・未アップロードの保存先・他人の保存先は 400
        assert!(matches!(
            update_profile_image(&deps, AdminId(1), Some("https://example.com/icon.png")).await,
            Err(DomainError::Invalid(_))
        ));
        assert!(matches!(
            update_profile_image(&deps, AdminId(1), Some(&issued.storage_path)).await,
            Err(DomainError::Invalid(_))
        ));
        assert!(matches!(
            update_profile_image(&deps, AdminId(1), Some("admin-profiles/2/other.png")).await,
            Err(DomainError::Invalid(_))
        ));

        // 5 MB 超のファイルが置かれていたら 400
        storage.objects.lock().expect("lock").insert(
            issued.storage_path.clone(),
            StoredObjectInfo {
                size_bytes: MAX_ADMIN_PROFILE_IMAGE_BYTES + 1,
                content_type: Some("image/png".into()),
            },
        );
        assert!(matches!(
            update_profile_image(&deps, AdminId(1), Some(&issued.storage_path)).await,
            Err(DomainError::Invalid(_))
        ));

        // 正常な PNG が置かれていれば更新成功し、署名付き閲覧 URL が返る
        storage.objects.lock().expect("lock").insert(
            issued.storage_path.clone(),
            StoredObjectInfo { size_bytes: 2048, content_type: Some("image/png".into()) },
        );
        let updated = update_profile_image(&deps, AdminId(1), Some(&issued.storage_path))
            .await
            .expect("update");
        assert_eq!(
            updated.image_url.as_deref(),
            Some(format!("https://signed.example/{}", issued.storage_path).as_str())
        );
        assert_eq!(updated.image_storage_path.as_deref(), Some(issued.storage_path.as_str()));

        // GET でも署名付き閲覧 URL が返り、署名失敗時でも 500 にせず image_url=None で返す
        let fetched = get_profile(&deps, AdminId(1)).await.expect("get signed");
        assert_eq!(fetched.image_url, updated.image_url);
        storage.missing_sign.lock().expect("lock").insert(issued.storage_path.clone());
        let fallback = get_profile(&deps, AdminId(1)).await.expect("fallback ok");
        assert_eq!(fallback.image_url, None);
        assert_eq!(fallback.image_storage_path.as_deref(), Some(issued.storage_path.as_str()));

        // 画像削除
        let cleared = update_profile_image(&deps, AdminId(1), None).await.expect("clear");
        assert_eq!(cleared.image_url, None);
        assert_eq!(cleared.image_storage_path, None);

        // ログアウト
        logout(&deps, AdminId(1), &raw).await.expect("logout");
        assert!(tokens.0.lock().expect("lock").is_empty());

        let logged = logs.0.lock().expect("lock");
        assert_eq!(logged.len(), 3);
        assert_eq!(
            logged[0],
            (AdminId(1), AdminOperation::EditProfile, 1, Some("画像更新".into()))
        );
        assert_eq!(
            logged[1],
            (AdminId(1), AdminOperation::EditProfile, 1, Some("画像削除".into()))
        );
        assert_eq!(logged[2], (AdminId(1), AdminOperation::Logout, 1, None));
    }

    #[tokio::test]
    async fn 保存済みと同じ保存先でのpatchは中身の確認を省き_ストレージに無くても更新できる() {
        let now = Utc.with_ymd_and_hms(2026, 12, 17, 12, 0, 0).single().expect("time");
        let stored_path = "admin-profiles/1/already-saved.png";
        let admins = Arc::new(FakeAdmins::default());
        admins.0.lock().expect("lock").insert(
            AdminId(1),
            Admin {
                admin_id: AdminId(1),
                google_account_id: Some(GoogleAccountId(101)),
                admin_email: "dev-admin@g.neec.ac.jp".into(),
                admin_name: "管理者太郎".into(),
                image_url: Some(stored_path.into()),
                admin_status: AdminStatus::Active,
                created_at: now,
                last_login_at: Some(now),
            },
        );
        let logs = Arc::new(FakeLogs::default());
        // objects は空: stat を呼べば None(未アップロード)になり 400 で断られる
        let storage = Arc::new(FakeMediaStorage::default());
        let deps = AdminProfileDeps {
            admins,
            auto_login_tokens: Arc::new(FakeTokens::default()),
            admin_operation_logs: logs.clone(),
            media_storage: storage.clone(),
            token_generator: Arc::new(FixedTokenGen),
            token_hasher: Arc::new(FakeHasher),
            clock: Arc::new(FixedClock(now)),
        };

        // 名前など別の項目だけ直して保存し直すときと同じく、保存済みの保存先をそのまま送る
        let updated = update_profile_image(&deps, AdminId(1), Some(stored_path))
            .await
            .expect("same stored path must succeed without stat");
        assert_eq!(updated.image_storage_path.as_deref(), Some(stored_path));
        assert_eq!(
            updated.image_url.as_deref(),
            Some(format!("https://signed.example/{stored_path}").as_str())
        );
        assert_eq!(
            logs.0.lock().expect("lock").as_slice(),
            &[(AdminId(1), AdminOperation::EditProfile, 1, Some("画像更新".into()))]
        );

        // 保存済みと違う保存先なら、同じ空のストレージでは 400(確認を省くのは同じ保存先のときだけ)
        assert!(matches!(
            update_profile_image(&deps, AdminId(1), Some("admin-profiles/1/new-upload.png")).await,
            Err(DomainError::Invalid(_))
        ));
    }
}
