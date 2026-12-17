//! sd34 管理者プロフィール画面ctl と sd35 管理者プロフィール編集画面ctl のユースケース。
//! 仕様: product-specs/管理者.md(権限区分なし: ADR-0049)、ADR-0051。
//! 画像の実アップロード(sd35-14〜17)は別スライスとし、今回は image_url の保存・削除のみ扱う。
use std::sync::Arc;

use crate::domain::admin::{AdminProfile, AdminRepo, validate_admin_image_url};
use crate::domain::admin_operation_log::{AdminOperation, AdminOperationLogRepo};
use crate::domain::auto_login_token::{AdminId, AutoLoginTokenRepo, TokenHasher};
use crate::domain::clock::Clock;
use crate::domain::error::{DomainError, DomainResult};

/// sd34・sd35 が使う外部依存。
#[derive(Clone)]
pub struct AdminProfileDeps {
    pub admins: Arc<dyn AdminRepo>,
    pub auto_login_tokens: Arc<dyn AutoLoginTokenRepo>,
    pub admin_operation_logs: Arc<dyn AdminOperationLogRepo>,
    pub token_hasher: Arc<dyn TokenHasher>,
    pub clock: Arc<dyn Clock>,
}

/// sd34-2〜5・sd35-2〜5: 自分のプロフィールを取得する。
pub async fn get_profile(deps: &AdminProfileDeps, admin_id: AdminId) -> DomainResult<AdminProfile> {
    let Some(admin) = deps.admins.find_by_id(admin_id).await? else {
        return Err(DomainError::NotFound);
    };
    Ok(AdminProfile::from(admin))
}

/// sd35-18〜25: プロフィール画像を更新する(空または None で初期画像へ戻す = NULL)。
pub async fn update_profile_image(
    deps: &AdminProfileDeps,
    admin_id: AdminId,
    image_url: Option<&str>,
) -> DomainResult<AdminProfile> {
    // sd35-19: 画像を削除した場合は None(NULL) にする
    let validated = validate_admin_image_url(image_url)?;
    // sd35-20〜22: プロフィール画像を更新する(画像アドレス)
    let Some(updated) = deps.admins.update_image_url(admin_id, validated.as_deref()).await? else {
        return Err(DomainError::NotFound);
    };

    // sd35-23〜25: プロフィールの編集を記録する(種別 3、対象ID = 自分の管理者ID: ADR-0051)
    let detail = if validated.is_some() { "画像更新" } else { "画像削除" };
    deps.admin_operation_logs
        .record(admin_id, AdminOperation::EditProfile, admin_id.0, Some(detail), deps.clock.now())
        .await?;

    Ok(AdminProfile::from(updated))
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

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use async_trait::async_trait;
    use chrono::{DateTime, TimeZone, Utc};

    use super::*;
    use crate::domain::admin::{Admin, AdminStatus};
    use crate::domain::admin_operation_log::AdminOperationLogEntry;
    use crate::domain::auto_login_token::{AutoLoginToken, Principal, TokenHash};
    use crate::domain::google_account::GoogleAccountId;
    use crate::domain::user::UserId;

    struct FixedClock(DateTime<Utc>);
    impl Clock for FixedClock {
        fn now(&self) -> DateTime<Utc> {
            self.0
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
    async fn プロフィール取得と画像更新削除とログアウトが動作する() {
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
        let deps = AdminProfileDeps {
            admins,
            auto_login_tokens: tokens.clone(),
            admin_operation_logs: logs.clone(),
            token_hasher: Arc::new(FakeHasher),
            clock: Arc::new(FixedClock(now)),
        };

        let profile = get_profile(&deps, AdminId(1)).await.expect("profile");
        assert_eq!(profile.admin_name, "管理者太郎");
        assert!(matches!(get_profile(&deps, AdminId(99)).await, Err(DomainError::NotFound)));

        // 不正 URL は 400
        assert!(matches!(
            update_profile_image(&deps, AdminId(1), Some("javascript:alert(1)")).await,
            Err(DomainError::Invalid(_))
        ));

        // 画像更新
        let updated = update_profile_image(&deps, AdminId(1), Some("https://example.com/icon.png"))
            .await
            .expect("update");
        assert_eq!(updated.image_url.as_deref(), Some("https://example.com/icon.png"));

        // 画像削除
        let cleared = update_profile_image(&deps, AdminId(1), None).await.expect("clear");
        assert_eq!(cleared.image_url, None);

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
}
