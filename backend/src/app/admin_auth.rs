//! sd24 管理者ログイン画面ctl のユースケース(管理者としてログインする)。
//! 仕様: product-specs/管理者.md(権限区分なし: ADR-0049)、product-specs/アカウントと設定.md(学内アカウント)、
//! ADR-0050(ユーザー側の利用停止は管理者ログインを妨げない)、ADR-0042(30 日期限・SHA-256 ハッシュ)。
use std::sync::Arc;

use crate::domain::admin::{AdminLoginOutcome, AdminRepo, AdminStatus};
use crate::domain::admin_operation_log::{AdminOperation, AdminOperationLogRepo};
use crate::domain::auth::IdTokenVerifier;
use crate::domain::auto_login_token::{
    AutoLoginToken, AutoLoginTokenRepo, Principal, TokenGenerator, TokenHasher,
};
use crate::domain::clock::Clock;
use crate::domain::error::DomainResult;
use crate::domain::google_account::GoogleAccountRepo;

/// sd24(管理者ログイン)が使う外部依存。
#[derive(Clone)]
pub struct AdminAuthDeps {
    pub verifier: Arc<dyn IdTokenVerifier>,
    pub google_accounts: Arc<dyn GoogleAccountRepo>,
    pub admins: Arc<dyn AdminRepo>,
    pub auto_login_tokens: Arc<dyn AutoLoginTokenRepo>,
    pub admin_operation_logs: Arc<dyn AdminOperationLogRepo>,
    pub clock: Arc<dyn Clock>,
    pub token_generator: Arc<dyn TokenGenerator>,
    pub token_hasher: Arc<dyn TokenHasher>,
    /// 許可する Google Workspace のドメイン(既定 `g.neec.ac.jp`)
    pub allowed_hd: String,
}

/// sd24-5〜29: 管理者としてログインする(IDトークン)。
/// ID トークンそのものが不正(署名・期限・aud・iss)なら `DomainError::Unauthorized` を返す。
pub async fn login(deps: &AdminAuthDeps, id_token: &str) -> DomainResult<AdminLoginOutcome> {
    // sd24-6: IDトークンを検証する(署名・有効期限・発行先)
    let claims = deps.verifier.verify(id_token).await?;
    if !claims.is_school_account(&deps.allowed_hd) {
        return Ok(AdminLoginOutcome::NotSchoolAccount);
    }

    // sd24-7〜9: 管理者を取得する(GoogleアカウントID)。
    // ID トークンから分かるのは Google識別子 なので、先に Googleアカウント を探して番号にする(ADR-0087)。
    // Googleアカウント が無ければ、紐づいた管理者もいない
    let google_account = deps.google_accounts.find_by_sub(&claims.sub).await?;
    let linked = match google_account {
        Some(ref ga) => deps.admins.find_by_google_account(ga.google_account_id).await?,
        None => None,
    };
    let admin = if let Some(found) = linked {
        found
    } else {
        // sd24-10〜12: 追加済みでまだ紐づいていない管理者を取得する(メールアドレス)
        let normalized_email = claims.email.trim().to_ascii_lowercase();
        let Some(unlinked) = deps.admins.find_unlinked_by_email(&normalized_email).await? else {
            return Ok(AdminLoginOutcome::NotRegistered);
        };
        if unlinked.admin_status == AdminStatus::Suspended {
            return Ok(AdminLoginOutcome::Suspended);
        }
        // sd24-13〜18: Googleアカウントを取得し、なければ登録する(ユーザー側の停止状態は見ない: ADR-0050)
        let google_account_id = match google_account {
            Some(ga) => ga.google_account_id,
            None => deps.google_accounts.insert_if_absent(&claims.sub, &normalized_email).await?,
        };
        // sd24-19〜21: Googleアカウントを紐づける(管理者ID・GoogleアカウントID)
        deps.admins.link_google_account(unlinked.admin_id, google_account_id).await?;
        unlinked
    };

    // sd24-22 前の判定: 登録済みで利用中の場合のみ通す(ユーザー側の停止状態は妨げない: ADR-0050)
    match admin.admin_status {
        AdminStatus::Suspended => Ok(AdminLoginOutcome::Suspended),
        AdminStatus::Active => {
            let now = deps.clock.now();
            // 最終ログイン日時を更新する
            deps.admins.update_last_login_at(admin.admin_id, now).await?;

            // sd24-22〜24: 自動ログイントークンを登録する(管理者ID)
            let raw_token = deps.token_generator.generate()?;
            let token_hash = deps.token_hasher.hash(raw_token.as_str());
            let record = AutoLoginToken::issue(token_hash, Principal::Admin(admin.admin_id), now);
            deps.auto_login_tokens.insert(&record).await?;

            // sd24-25〜27: ログインを記録する(種別 1、対象ID = 自分の管理者ID)
            deps.admin_operation_logs
                .record(admin.admin_id, AdminOperation::Login, admin.admin_id.0, None, now)
                .await?;

            Ok(AdminLoginOutcome::Success {
                admin_id: admin.admin_id,
                token: raw_token.into_inner(),
                expires_at: record.expires_at,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use async_trait::async_trait;
    use chrono::{DateTime, TimeDelta, TimeZone, Utc};

    use super::*;
    use crate::domain::admin::Admin;
    use crate::domain::admin_operation_log::AdminOperationLogEntry;
    use crate::domain::auth::IdentityClaims;
    use crate::domain::auto_login_token::{AdminId, RawToken, TokenHash};
    use crate::domain::error::DomainError;
    use crate::domain::google_account::{GoogleAccount, GoogleAccountId, UserStatus};
    use crate::domain::user::UserId;

    struct FixedClock(DateTime<Utc>);
    impl Clock for FixedClock {
        fn now(&self) -> DateTime<Utc> {
            self.0
        }
    }

    struct FixedTokenGenerator(String);
    impl TokenGenerator for FixedTokenGenerator {
        fn generate(&self) -> DomainResult<RawToken> {
            RawToken::new(self.0.clone())
        }
    }

    struct FakeTokenHasher;
    impl TokenHasher for FakeTokenHasher {
        fn hash(&self, raw_token: &str) -> TokenHash {
            let mut acc: u128 = 0xcbf29ce484222325;
            for b in raw_token.bytes() {
                acc = acc.wrapping_mul(0x100000001b3) ^ u128::from(b);
            }
            TokenHash::new(format!("{acc:032x}{acc:032x}")).expect("hex")
        }
    }

    struct FakeVerifier(Mutex<DomainResult<IdentityClaims>>);
    #[async_trait]
    impl IdTokenVerifier for FakeVerifier {
        async fn verify(&self, _id_token: &str) -> DomainResult<IdentityClaims> {
            match &*self.0.lock().expect("lock") {
                Ok(c) => Ok(c.clone()),
                Err(DomainError::Unauthorized) => Err(DomainError::Unauthorized),
                Err(e) => Err(DomainError::Internal(e.to_string())),
            }
        }
    }

    #[derive(Default)]
    struct FakeGoogleAccounts(Mutex<HashMap<String, GoogleAccount>>);
    #[async_trait]
    impl GoogleAccountRepo for FakeGoogleAccounts {
        async fn find_by_id(&self, id: GoogleAccountId) -> DomainResult<Option<GoogleAccount>> {
            Ok(self.0.lock().expect("lock").values().find(|g| g.google_account_id == id).cloned())
        }
        async fn find_by_sub(&self, google_sub: &str) -> DomainResult<Option<GoogleAccount>> {
            Ok(self.0.lock().expect("lock").get(google_sub).cloned())
        }
        async fn insert(
            &self,
            google_sub: &str,
            google_email: &str,
        ) -> DomainResult<GoogleAccountId> {
            self.insert_if_absent(google_sub, google_email).await
        }
        async fn insert_if_absent(
            &self,
            google_sub: &str,
            google_email: &str,
        ) -> DomainResult<GoogleAccountId> {
            let mut guard = self.0.lock().expect("lock");
            let accounts = &mut guard;
            // ユーザーID・管理者ID と取り違えたらテストが落ちるように、101 から付ける
            let next = GoogleAccountId(101 + accounts.len() as i64);
            let account = accounts.entry(google_sub.to_string()).or_insert_with(|| GoogleAccount {
                google_account_id: next,
                google_sub: google_sub.to_string(),
                google_email: google_email.to_string(),
                user_status: UserStatus::Active,
            });
            Ok(account.google_account_id)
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
        async fn find_by_google_account(&self, id: GoogleAccountId) -> DomainResult<Option<Admin>> {
            Ok(self
                .0
                .lock()
                .expect("lock")
                .values()
                .find(|a| a.google_account_id == Some(id))
                .cloned())
        }
        async fn find_unlinked_by_email(&self, email: &str) -> DomainResult<Option<Admin>> {
            Ok(self
                .0
                .lock()
                .expect("lock")
                .values()
                .find(|a| a.google_account_id.is_none() && a.admin_email == email)
                .cloned())
        }
        async fn exists_by_email(&self, email: &str) -> DomainResult<bool> {
            Ok(self.0.lock().expect("lock").values().any(|a| a.admin_email == email))
        }
        async fn list_all(&self) -> DomainResult<Vec<Admin>> {
            Ok(self.0.lock().expect("lock").values().cloned().collect())
        }
        async fn link_google_account(
            &self,
            id: AdminId,
            google_account_id: GoogleAccountId,
        ) -> DomainResult<()> {
            if let Some(a) = self.0.lock().expect("lock").get_mut(&id) {
                a.google_account_id = Some(google_account_id);
            }
            Ok(())
        }
        async fn update_last_login_at(&self, id: AdminId, at: DateTime<Utc>) -> DomainResult<()> {
            if let Some(a) = self.0.lock().expect("lock").get_mut(&id) {
                a.last_login_at = Some(at);
            }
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

    type AdminLogRecord = (AdminId, AdminOperation, i64, DateTime<Utc>);

    #[derive(Default)]
    struct FakeAdminLogs(Mutex<Vec<AdminLogRecord>>);
    #[async_trait]
    impl AdminOperationLogRepo for FakeAdminLogs {
        async fn record(
            &self,
            admin_id: AdminId,
            operation: AdminOperation,
            target_id: i64,
            _detail: Option<&str>,
            logged_at: DateTime<Utc>,
        ) -> DomainResult<()> {
            self.0.lock().expect("lock").push((admin_id, operation, target_id, logged_at));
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

    fn now() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 17, 12, 0, 0).single().expect("valid time")
    }

    fn make_admin(
        id: i64,
        google_account_id: Option<GoogleAccountId>,
        email: &str,
        status: AdminStatus,
    ) -> Admin {
        Admin {
            admin_id: AdminId(id),
            google_account_id,
            admin_email: email.into(),
            admin_name: format!("管理者{id}"),
            image_url: None,
            admin_status: status,
            created_at: now() - TimeDelta::days(1),
            last_login_at: None,
        }
    }

    struct Harness {
        verifier: Arc<FakeVerifier>,
        google_accounts: Arc<FakeGoogleAccounts>,
        admins: Arc<FakeAdmins>,
        tokens: Arc<FakeTokens>,
        logs: Arc<FakeAdminLogs>,
        raw_token: String,
    }

    impl Harness {
        fn new(claims: DomainResult<IdentityClaims>) -> Self {
            Self {
                verifier: Arc::new(FakeVerifier(Mutex::new(claims))),
                google_accounts: Arc::new(FakeGoogleAccounts::default()),
                admins: Arc::new(FakeAdmins::default()),
                tokens: Arc::new(FakeTokens::default()),
                logs: Arc::new(FakeAdminLogs::default()),
                raw_token: "a".repeat(64),
            }
        }

        fn deps(&self) -> AdminAuthDeps {
            AdminAuthDeps {
                verifier: self.verifier.clone(),
                google_accounts: self.google_accounts.clone(),
                admins: self.admins.clone(),
                auto_login_tokens: self.tokens.clone(),
                admin_operation_logs: self.logs.clone(),
                clock: Arc::new(FixedClock(now())),
                token_generator: Arc::new(FixedTokenGenerator(self.raw_token.clone())),
                token_hasher: Arc::new(FakeTokenHasher),
                allowed_hd: "g.neec.ac.jp".into(),
            }
        }
    }

    fn school_claims(sub: &str, email: &str) -> IdentityClaims {
        IdentityClaims {
            sub: sub.into(),
            email: email.into(),
            email_verified: true,
            hd: Some("g.neec.ac.jp".into()),
            name: None,
        }
    }

    #[tokio::test]
    async fn 不正なidトークンは_unauthorized_を返す() {
        let h = Harness::new(Err(DomainError::Unauthorized));
        let err = login(&h.deps(), "bad").await.expect_err("unauthorized");
        assert!(matches!(err, DomainError::Unauthorized));
        assert!(h.tokens.0.lock().expect("lock").is_empty());
    }

    #[tokio::test]
    async fn 学内アカウント以外は_not_school_account_を返す() {
        let h = Harness::new(Ok(IdentityClaims {
            sub: "sub-1".into(),
            email: "admin@gmail.com".into(),
            email_verified: true,
            hd: Some("gmail.com".into()),
            name: None,
        }));
        assert_eq!(login(&h.deps(), "jwt").await.expect("ok"), AdminLoginOutcome::NotSchoolAccount);
    }

    #[tokio::test]
    async fn 未登録のメールアドレスは_not_registered_を返す() {
        let h = Harness::new(Ok(school_claims("sub-1", "unknown@g.neec.ac.jp")));
        assert_eq!(login(&h.deps(), "jwt").await.expect("ok"), AdminLoginOutcome::NotRegistered);
        assert!(h.tokens.0.lock().expect("lock").is_empty());
    }

    #[tokio::test]
    async fn 初回ログインでgoogleアカウントを作成して紐づけトークンとログと最終ログインを記録する()
    {
        let h = Harness::new(Ok(school_claims("sub-new", "dev-admin@g.neec.ac.jp")));
        h.admins
            .0
            .lock()
            .expect("lock")
            .insert(AdminId(1), make_admin(1, None, "dev-admin@g.neec.ac.jp", AdminStatus::Active));

        let out = login(&h.deps(), "jwt").await.expect("ok");
        assert_eq!(
            out,
            AdminLoginOutcome::Success {
                admin_id: AdminId(1),
                token: h.raw_token.clone(),
                expires_at: now() + TimeDelta::days(30),
            }
        );
        assert!(h.google_accounts.0.lock().expect("lock").contains_key("sub-new"));
        let admin = h.admins.0.lock().expect("lock").get(&AdminId(1)).cloned().expect("admin");
        assert_eq!(admin.google_account_id, Some(GoogleAccountId(101)));
        assert_eq!(admin.last_login_at, Some(now()));
        assert_eq!(h.tokens.0.lock().expect("lock").len(), 1);
        assert_eq!(
            *h.logs.0.lock().expect("lock"),
            vec![(AdminId(1), AdminOperation::Login, 1, now())]
        );
    }

    #[tokio::test]
    async fn ユーザー側が利用停止中でも利用中の管理者はログインできる() {
        let h = Harness::new(Ok(school_claims("sub-susp-user", "dev-admin@g.neec.ac.jp")));
        h.google_accounts.0.lock().expect("lock").insert(
            "sub-susp-user".into(),
            GoogleAccount {
                google_account_id: GoogleAccountId(101),
                google_sub: "sub-susp-user".into(),
                google_email: "dev-admin@g.neec.ac.jp".into(),
                user_status: UserStatus::Suspended,
            },
        );
        h.admins
            .0
            .lock()
            .expect("lock")
            .insert(AdminId(2), make_admin(2, None, "dev-admin@g.neec.ac.jp", AdminStatus::Active));

        let out = login(&h.deps(), "jwt").await.expect("ok");
        assert!(matches!(out, AdminLoginOutcome::Success { admin_id: AdminId(2), .. }));
    }

    #[tokio::test]
    async fn 紐づけ済みの停止中管理者は_suspended_を返す() {
        let h = Harness::new(Ok(school_claims("sub-2", "admin2@g.neec.ac.jp")));
        let google_account_id =
            h.google_accounts.insert("sub-2", "admin2@g.neec.ac.jp").await.expect("ga");
        h.admins.0.lock().expect("lock").insert(
            AdminId(3),
            make_admin(3, Some(google_account_id), "admin2@g.neec.ac.jp", AdminStatus::Suspended),
        );

        assert_eq!(login(&h.deps(), "jwt").await.expect("ok"), AdminLoginOutcome::Suspended);
        assert!(h.tokens.0.lock().expect("lock").is_empty());
        assert!(h.logs.0.lock().expect("lock").is_empty());
    }

    #[tokio::test]
    async fn 未紐づけの停止中管理者は紐づけずに_suspended_を返す() {
        let h = Harness::new(Ok(school_claims("sub-3", "admin3@g.neec.ac.jp")));
        h.admins
            .0
            .lock()
            .expect("lock")
            .insert(AdminId(4), make_admin(4, None, "admin3@g.neec.ac.jp", AdminStatus::Suspended));

        assert_eq!(login(&h.deps(), "jwt").await.expect("ok"), AdminLoginOutcome::Suspended);
        assert!(!h.google_accounts.0.lock().expect("lock").contains_key("sub-3"));
        let admin = h.admins.0.lock().expect("lock").get(&AdminId(4)).cloned().expect("admin");
        assert_eq!(admin.google_account_id, None);
    }
}
