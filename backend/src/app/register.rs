//! sd02 アカウント新規登録画面ctl のユースケース(登録できるか確認する・アカウントを登録する・選んだ方法で登録する)。
use std::sync::Arc;

use chrono::{DateTime, Utc};

use crate::domain::account_lifecycle::AccountLifecycleRepo;
use crate::domain::auth::{
    IdTokenVerifier, IdentityClaims, RegisterCheckOutcome, RegisterChoice, RegisterOutcome,
};
use crate::domain::auto_login_token::{
    AutoLoginToken, AutoLoginTokenRepo, Principal, TokenGenerator, TokenHasher,
};
use crate::domain::clock::Clock;
use crate::domain::department::DepartmentRepo;
use crate::domain::error::{DomainError, DomainResult};
use crate::domain::google_account::{GoogleAccountId, GoogleAccountRepo, UserStatus};
use crate::domain::user::{
    NewUser, UserAccount, UserAccountState, UserId, UserRepo, classify_email,
};
use crate::domain::user_operation_log::{UserOperation, UserOperationLogRepo};

/// sd02(アカウント新規登録)が使う外部依存。`entry` が具体を組み立てて渡す。
#[derive(Clone)]
pub struct RegisterDeps {
    pub verifier: Arc<dyn IdTokenVerifier>,
    pub google_accounts: Arc<dyn GoogleAccountRepo>,
    pub users: Arc<dyn UserRepo>,
    pub departments: Arc<dyn DepartmentRepo>,
    /// 登録(ユーザーとプロフィールの作成)と復活の書き込み。1 つのトランザクションで行う(ADR-0086)
    pub account_lifecycle: Arc<dyn AccountLifecycleRepo>,
    pub auto_login_tokens: Arc<dyn AutoLoginTokenRepo>,
    pub user_operation_logs: Arc<dyn UserOperationLogRepo>,
    pub clock: Arc<dyn Clock>,
    pub token_generator: Arc<dyn TokenGenerator>,
    pub token_hasher: Arc<dyn TokenHasher>,
    /// 許可する Google Workspace のドメイン(既定 `g.neec.ac.jp`)
    pub allowed_hd: String,
}

/// sd02-5〜13: 登録できるか確認する(IDトークン)。
pub async fn check_registration(
    deps: &RegisterDeps,
    id_token: &str,
) -> DomainResult<RegisterCheckOutcome> {
    // sd02-6: IDトークンを検証する(署名・有効期限・発行先)
    let claims = deps.verifier.verify(id_token).await?;
    if !claims.is_school_account(&deps.allowed_hd) {
        return Ok(RegisterCheckOutcome::NotSchoolAccount);
    }

    // sd02-7: メールアドレスの@より前が学籍番号の形なら学生、それ以外は教職員とする
    let (user_type, student_number) = classify_email(&claims.email);

    // sd02-8〜10: Googleアカウントを取得する(Google識別子: ADR-0087)
    let Some(google_account) = deps.google_accounts.find_by_sub(&claims.sub).await? else {
        return Ok(RegisterCheckOutcome::Unregistered { user_type, student_number });
    };

    // ADR-0050: 利用停止は Googleアカウント に付くため、世代の有無や削除より優先して止める
    if google_account.user_status == UserStatus::Suspended {
        return Ok(RegisterCheckOutcome::Suspended);
    }

    // sd02-11〜13: 最新の世代のアカウントを取得する(GoogleアカウントID)
    let Some(latest) =
        deps.users.find_latest_by_google_account(google_account.google_account_id).await?
    else {
        return Ok(RegisterCheckOutcome::Unregistered { user_type, student_number });
    };

    match latest.state {
        UserAccountState::Active => Ok(RegisterCheckOutcome::AlreadyRegistered),
        UserAccountState::Suspended => Ok(RegisterCheckOutcome::Suspended),
        UserAccountState::Deleted => {
            let now = deps.clock.now();
            if latest.is_within_restore_window(now) {
                let deleted_at = latest.deleted_at.ok_or_else(|| {
                    DomainError::Internal("削除済みユーザーに deleted_at が無い".into())
                })?;
                let restore_deadline = latest
                    .restore_deadline()
                    .ok_or_else(|| DomainError::Internal("復元期限の計算に失敗".into()))?;
                Ok(RegisterCheckOutcome::DeletedWithin30Days { deleted_at, restore_deadline })
            } else {
                Ok(RegisterCheckOutcome::DeletedOver30Days { user_type, student_number })
            }
        }
    }
}

/// sd02-14〜30: アカウントを登録する(未登録・削除後 30 日超)。
pub async fn register(deps: &RegisterDeps, id_token: &str) -> DomainResult<RegisterOutcome> {
    // sd02-6: IDトークンを再検証する(HTTP はステートレスなため)
    let claims = deps.verifier.verify(id_token).await?;
    if !claims.is_school_account(&deps.allowed_hd) {
        return Ok(RegisterOutcome::NotSchoolAccount);
    }

    let now = deps.clock.now();
    let existing_google = deps.google_accounts.find_by_sub(&claims.sub).await?;
    if let Some(ref ga) = existing_google
        && ga.user_status == UserStatus::Suspended
    {
        return Ok(RegisterOutcome::Suspended);
    }

    let latest_user = match existing_google {
        Some(ref ga) => deps.users.find_latest_by_google_account(ga.google_account_id).await?,
        None => None,
    };

    let next_generation = match latest_user {
        None => 1,
        Some(UserAccount { state: UserAccountState::Active, .. }) => {
            return Ok(RegisterOutcome::AlreadyRegistered);
        }
        Some(UserAccount { state: UserAccountState::Suspended, .. }) => {
            return Ok(RegisterOutcome::Suspended);
        }
        Some(ref latest @ UserAccount { state: UserAccountState::Deleted, .. }) => {
            if latest.is_within_restore_window(now) {
                let deleted_at = latest.deleted_at.ok_or_else(|| {
                    DomainError::Internal("削除済みユーザーに deleted_at が無い".into())
                })?;
                let restore_deadline = latest
                    .restore_deadline()
                    .ok_or_else(|| DomainError::Internal("復元期限の計算に失敗".into()))?;
                return Ok(RegisterOutcome::DeletedWithin30Days { deleted_at, restore_deadline });
            }
            latest.generation + 1
        }
    };

    // sd02-15〜17: 未登録の場合のみ Googleアカウント を登録する
    let google_account_id = match existing_google {
        Some(ga) => ga.google_account_id,
        // メールアドレスは小文字にそろえて保存する(DB の ck_google_accounts_email。管理者ログインと同じ)
        None => {
            let email = claims.email.trim().to_ascii_lowercase();
            deps.google_accounts.insert(&claims.sub, &email).await?
        }
    };

    create_user_and_session(deps, &claims, google_account_id, next_generation, now, None).await
}

/// sd02-33〜94: 選んだ方法で登録する(削除後 30 日以内の「復活」または「新しく登録」)。
pub async fn register_with_choice(
    deps: &RegisterDeps,
    id_token: &str,
    choice: RegisterChoice,
) -> DomainResult<RegisterOutcome> {
    let claims = deps.verifier.verify(id_token).await?;
    if !claims.is_school_account(&deps.allowed_hd) {
        return Ok(RegisterOutcome::NotSchoolAccount);
    }

    let Some(google_account) = deps.google_accounts.find_by_sub(&claims.sub).await? else {
        return Err(DomainError::Conflict("復元・再登録の対象アカウントが見つからない".into()));
    };
    if google_account.user_status == UserStatus::Suspended {
        return Ok(RegisterOutcome::Suspended);
    }

    let Some(latest) =
        deps.users.find_latest_by_google_account(google_account.google_account_id).await?
    else {
        return Err(DomainError::Conflict("復元・再登録の対象アカウントが見つからない".into()));
    };

    match latest.state {
        UserAccountState::Active => return Ok(RegisterOutcome::AlreadyRegistered),
        UserAccountState::Suspended => return Ok(RegisterOutcome::Suspended),
        UserAccountState::Deleted => {}
    }

    let now = deps.clock.now();
    match choice {
        RegisterChoice::Restore => {
            if !latest.is_within_restore_window(now) {
                return Err(DomainError::Conflict(
                    "削除から 30 日を過ぎているため復活できない".into(),
                ));
            }
            let deleted_at = latest.deleted_at.ok_or_else(|| {
                DomainError::Internal("削除済みユーザーに deleted_at が無い".into())
            })?;
            // sd02-34〜81: アカウント削除で消した全データと件数を元に戻す
            deps.account_lifecycle.restore_user_data(latest.user_id, deleted_at).await?;
            // sd02-88〜93: 自動ログイントークンを発行し、復活を記録する
            issue_token_and_log(deps, latest.user_id, UserOperation::RestoreAccount, None, now)
                .await
        }
        RegisterChoice::NewAccount => {
            // sd02-82〜93: 新しい世代(最新 + 1)のアカウントとプロフィールを作成し、トークンを発行する
            create_user_and_session(
                deps,
                &claims,
                google_account.google_account_id,
                latest.generation + 1,
                now,
                Some("new_generation"),
            )
            .await
        }
    }
}

async fn create_user_and_session(
    deps: &RegisterDeps,
    claims: &IdentityClaims,
    google_account_id: GoogleAccountId,
    generation: i32,
    now: DateTime<Utc>,
    log_detail: Option<&str>,
) -> DomainResult<RegisterOutcome> {
    // sd02-7: 区分と学籍番号の自動判定(ADR-0017・ADR-0026)
    let (user_type, student_number) = classify_email(&claims.email);

    // 所属学科の自動設定(学籍番号と学科の対応表は未定 #79。対応が無ければ None)
    let department_id = match student_number.as_deref() {
        Some(num) => deps.departments.find_by_student_number(num).await?,
        None => None,
    };

    // sd02-18〜23・82〜87: アカウントを登録し(世代番号・区分・学籍番号)、プロフィールを作成する(氏名・学科ID)。
    // 図ではユーザーDM とプロフィールDM を順に呼ぶが、途中で失敗してプロフィールの無いユーザーが残らないよう
    // 1 つのトランザクションで行う(ADR-0086 形 1)
    let display_name = claims.initial_display_name();
    let user_id = deps
        .account_lifecycle
        .create_user_with_profile(
            &NewUser {
                google_account_id,
                generation,
                user_type,
                student_number: student_number.clone(),
                notify_on: true,
                created_at: now,
            },
            &display_name,
            department_id,
        )
        .await?;

    // sd02-24〜29・88〜93: 自動ログイントークンを発行し、登録を記録する
    issue_token_and_log(deps, user_id, UserOperation::Register, log_detail, now).await
}

async fn issue_token_and_log(
    deps: &RegisterDeps,
    user_id: UserId,
    operation: UserOperation,
    detail: Option<&str>,
    now: DateTime<Utc>,
) -> DomainResult<RegisterOutcome> {
    let raw_token = deps.token_generator.generate()?;
    let token_hash = deps.token_hasher.hash(raw_token.as_str());
    let record = AutoLoginToken::issue(token_hash, Principal::User(user_id), now);
    deps.auto_login_tokens.insert(&record).await?;
    deps.user_operation_logs.record(user_id, operation, detail, now).await?;
    Ok(RegisterOutcome::Success {
        user_id,
        token: raw_token.into_inner(),
        expires_at: record.expires_at,
    })
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use async_trait::async_trait;
    use chrono::{TimeDelta, TimeZone};

    use super::*;
    use crate::domain::account_lifecycle::{AccountDeletionSummary, AccountRestoreSummary};
    use crate::domain::auto_login_token::{RawToken, TokenHash};
    use crate::domain::department::DepartmentId;
    use crate::domain::google_account::GoogleAccount;
    use crate::domain::profile::{ProfileRepo, ProfileSummary};
    use crate::domain::user::{SuspendedUserAccount, UserRecord, UserType};
    use crate::domain::user_operation_log::UserOperationLogEntry;

    struct FixedClock(Mutex<DateTime<Utc>>);
    impl FixedClock {
        fn new(at: DateTime<Utc>) -> Self {
            Self(Mutex::new(at))
        }
    }
    impl Clock for FixedClock {
        fn now(&self) -> DateTime<Utc> {
            *self.0.lock().expect("clock")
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
            TokenHash::new(format!("{acc:032x}{acc:032x}")).expect("hash")
        }
    }

    struct FakeVerifier(Mutex<DomainResult<IdentityClaims>>);
    impl FakeVerifier {
        fn new(res: DomainResult<IdentityClaims>) -> Self {
            Self(Mutex::new(res))
        }
        fn set(&self, res: DomainResult<IdentityClaims>) {
            *self.0.lock().expect("verifier") = res;
        }
    }
    #[async_trait]
    impl IdTokenVerifier for FakeVerifier {
        async fn verify(&self, _id_token: &str) -> DomainResult<IdentityClaims> {
            match &*self.0.lock().expect("verifier") {
                Ok(c) => Ok(c.clone()),
                Err(DomainError::Unauthorized) => Err(DomainError::Unauthorized),
                Err(e) => Err(DomainError::Internal(e.to_string())),
            }
        }
    }

    #[derive(Default)]
    struct FakeGoogleAccountRepo(Mutex<HashMap<String, GoogleAccount>>);
    #[async_trait]
    impl GoogleAccountRepo for FakeGoogleAccountRepo {
        async fn find_by_id(&self, id: GoogleAccountId) -> DomainResult<Option<GoogleAccount>> {
            Ok(self.0.lock().expect("ga").values().find(|g| g.google_account_id == id).cloned())
        }
        async fn find_by_sub(&self, google_sub: &str) -> DomainResult<Option<GoogleAccount>> {
            Ok(self.0.lock().expect("ga").get(google_sub).cloned())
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
            let mut guard = self.0.lock().expect("ga");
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
    struct FakeUserRepo {
        next_id: Mutex<i64>,
        inserted: Mutex<Vec<(UserId, NewUser)>>,
        latest_by_google: Mutex<HashMap<GoogleAccountId, UserAccount>>,
    }
    impl FakeUserRepo {
        fn new() -> Self {
            Self { next_id: Mutex::new(1), ..Default::default() }
        }
    }
    #[async_trait]
    impl UserRepo for FakeUserRepo {
        async fn find_state(&self, _user_id: UserId) -> DomainResult<Option<UserAccountState>> {
            Ok(None)
        }
        async fn find_latest_by_google_account(
            &self,
            google_account_id: GoogleAccountId,
        ) -> DomainResult<Option<UserAccount>> {
            Ok(self.latest_by_google.lock().expect("latest").get(&google_account_id).cloned())
        }
        async fn find_by_id(&self, _user_id: UserId) -> DomainResult<Option<UserRecord>> {
            Ok(None)
        }
        async fn insert(&self, new_user: &NewUser) -> DomainResult<UserId> {
            let mut next = self.next_id.lock().expect("id");
            let id = UserId(*next);
            *next += 1;
            self.inserted.lock().expect("inserted").push((id, new_user.clone()));
            self.latest_by_google.lock().expect("latest").insert(
                new_user.google_account_id,
                UserAccount {
                    user_id: id,
                    generation: new_user.generation,
                    state: UserAccountState::Active,
                    deleted_at: None,
                },
            );
            Ok(id)
        }
        async fn update_notify_on(&self, _user_id: UserId, _notify_on: bool) -> DomainResult<()> {
            Ok(())
        }
        async fn list_suspended(&self) -> DomainResult<Vec<SuspendedUserAccount>> {
            Ok(vec![])
        }
        async fn unsuspend_by_user_id(&self, _user_id: UserId) -> DomainResult<bool> {
            Ok(false)
        }
    }

    #[derive(Default)]
    struct FakeDepartmentRepo(Mutex<Option<DepartmentId>>);
    #[async_trait]
    impl DepartmentRepo for FakeDepartmentRepo {
        async fn find_by_student_number(
            &self,
            _student_number: &str,
        ) -> DomainResult<Option<DepartmentId>> {
            Ok(*self.0.lock().expect("dept"))
        }
    }

    #[derive(Default)]
    struct FakeProfileRepo(Mutex<Vec<(UserId, String, Option<DepartmentId>)>>);
    #[async_trait]
    impl ProfileRepo for FakeProfileRepo {
        async fn create(
            &self,
            user_id: UserId,
            display_name: &str,
            department_id: Option<DepartmentId>,
        ) -> DomainResult<()> {
            self.0.lock().expect("profiles").push((
                user_id,
                display_name.to_string(),
                department_id,
            ));
            Ok(())
        }
        async fn find_summary_by_user_id(
            &self,
            _user_id: UserId,
        ) -> DomainResult<Option<ProfileSummary>> {
            Ok(None)
        }
    }

    /// 登録はユーザーとプロフィールの偽物に順に書く(本物は 1 トランザクション。infra_db.rs で確かめる)。
    /// `fail_profile` が true なら、プロフィールの作成で失敗し、ユーザーも作らない(本物のロールバックと同じ結果)。
    /// `.0` は復活で呼ばれた (user_id, deleted_at)、`.1` は登録で書く先。
    struct FakeAccountLifecycleRepo(Mutex<Vec<(UserId, DateTime<Utc>)>>, FakeRegisterWrites);
    struct FakeRegisterWrites {
        users: Arc<FakeUserRepo>,
        profiles: Arc<FakeProfileRepo>,
        fail_profile: Mutex<bool>,
    }
    impl FakeAccountLifecycleRepo {
        fn new(users: Arc<FakeUserRepo>, profiles: Arc<FakeProfileRepo>) -> Self {
            Self(
                Mutex::new(Vec::new()),
                FakeRegisterWrites { users, profiles, fail_profile: Mutex::new(false) },
            )
        }
    }
    #[async_trait]
    impl AccountLifecycleRepo for FakeAccountLifecycleRepo {
        async fn create_user_with_profile(
            &self,
            new_user: &NewUser,
            display_name: &str,
            department_id: Option<DepartmentId>,
        ) -> DomainResult<UserId> {
            let w = &self.1;
            if *w.fail_profile.lock().expect("fail") {
                return Err(DomainError::Internal("DB: profiles の INSERT に失敗".into()));
            }
            let user_id = w.users.insert(new_user).await?;
            w.profiles.create(user_id, display_name, department_id).await?;
            Ok(user_id)
        }
        async fn soft_delete_user_data(
            &self,
            _user_id: UserId,
            _deleted_at: DateTime<Utc>,
        ) -> DomainResult<AccountDeletionSummary> {
            Ok(AccountDeletionSummary::default())
        }
        async fn restore_user_data(
            &self,
            user_id: UserId,
            deleted_at: DateTime<Utc>,
        ) -> DomainResult<AccountRestoreSummary> {
            self.0.lock().expect("restored").push((user_id, deleted_at));
            Ok(AccountRestoreSummary { restored_posts: 2 })
        }
    }

    #[derive(Default)]
    struct FakeTokenRepo(Mutex<HashMap<TokenHash, AutoLoginToken>>);
    #[async_trait]
    impl AutoLoginTokenRepo for FakeTokenRepo {
        async fn find_by_hash(
            &self,
            token_hash: &TokenHash,
        ) -> DomainResult<Option<AutoLoginToken>> {
            Ok(self.0.lock().expect("tokens").get(token_hash).cloned())
        }
        async fn insert(&self, token: &AutoLoginToken) -> DomainResult<()> {
            self.0.lock().expect("tokens").insert(token.token_hash.clone(), token.clone());
            Ok(())
        }
        async fn delete_by_hash(&self, token_hash: &TokenHash) -> DomainResult<()> {
            self.0.lock().expect("tokens").remove(token_hash);
            Ok(())
        }
        async fn delete_all_by_user(&self, user_id: UserId) -> DomainResult<()> {
            self.0.lock().expect("tokens").retain(|_, t| t.owner != Principal::User(user_id));
            Ok(())
        }
    }

    #[derive(Default)]
    struct FakeLogRepo(Mutex<Vec<(UserId, UserOperation, Option<String>)>>);
    #[async_trait]
    impl UserOperationLogRepo for FakeLogRepo {
        async fn record(
            &self,
            user_id: UserId,
            operation: UserOperation,
            detail: Option<&str>,
            _logged_at: DateTime<Utc>,
        ) -> DomainResult<()> {
            self.0.lock().expect("logs").push((user_id, operation, detail.map(String::from)));
            Ok(())
        }
        async fn list_recent(
            &self,
            _limit: i64,
            _offset: i64,
        ) -> DomainResult<Vec<UserOperationLogEntry>> {
            Ok(vec![])
        }
    }

    struct Harness {
        verifier: Arc<FakeVerifier>,
        google_accounts: Arc<FakeGoogleAccountRepo>,
        users: Arc<FakeUserRepo>,
        departments: Arc<FakeDepartmentRepo>,
        profiles: Arc<FakeProfileRepo>,
        lifecycle: Arc<FakeAccountLifecycleRepo>,
        tokens: Arc<FakeTokenRepo>,
        logs: Arc<FakeLogRepo>,
        clock: Arc<FixedClock>,
        raw_token: String,
    }

    impl Harness {
        fn new(email: &str, name: Option<&str>) -> Self {
            let now = Utc.with_ymd_and_hms(2026, 12, 17, 12, 0, 0).single().expect("valid");
            let users = Arc::new(FakeUserRepo::new());
            let profiles = Arc::new(FakeProfileRepo::default());
            Self {
                verifier: Arc::new(FakeVerifier::new(Ok(IdentityClaims {
                    sub: "sub-1".into(),
                    email: email.into(),
                    email_verified: true,
                    hd: Some("g.neec.ac.jp".into()),
                    name: name.map(String::from),
                }))),
                google_accounts: Arc::new(FakeGoogleAccountRepo::default()),
                lifecycle: Arc::new(FakeAccountLifecycleRepo::new(users.clone(), profiles.clone())),
                users,
                departments: Arc::new(FakeDepartmentRepo::default()),
                profiles,
                tokens: Arc::new(FakeTokenRepo::default()),
                logs: Arc::new(FakeLogRepo::default()),
                clock: Arc::new(FixedClock::new(now)),
                raw_token: "3".repeat(64),
            }
        }

        fn deps(&self) -> RegisterDeps {
            RegisterDeps {
                verifier: self.verifier.clone(),
                google_accounts: self.google_accounts.clone(),
                users: self.users.clone(),
                departments: self.departments.clone(),
                account_lifecycle: self.lifecycle.clone(),
                auto_login_tokens: self.tokens.clone(),
                user_operation_logs: self.logs.clone(),
                clock: self.clock.clone(),
                token_generator: Arc::new(FixedTokenGenerator(self.raw_token.clone())),
                token_hasher: Arc::new(FakeTokenHasher),
                allowed_hd: "g.neec.ac.jp".into(),
            }
        }
    }

    #[tokio::test]
    async fn check_不正トークンは_unauthorized_学校以外は_not_school_account() {
        let h = Harness::new("a024c0001@g.neec.ac.jp", None);
        h.verifier.set(Err(DomainError::Unauthorized));
        assert!(matches!(
            check_registration(&h.deps(), "bad").await,
            Err(DomainError::Unauthorized)
        ));

        h.verifier.set(Ok(IdentityClaims {
            sub: "sub-1".into(),
            email: "user@gmail.com".into(),
            email_verified: true,
            hd: Some("gmail.com".into()),
            name: None,
        }));
        assert_eq!(
            check_registration(&h.deps(), "t").await.expect("ok"),
            RegisterCheckOutcome::NotSchoolAccount
        );
    }

    #[tokio::test]
    async fn check_未登録は学生と教職員を正しく判定する() {
        let student = Harness::new("a024c0001@g.neec.ac.jp", Some("田中 太郎"));
        assert_eq!(
            check_registration(&student.deps(), "t").await.expect("ok"),
            RegisterCheckOutcome::Unregistered {
                user_type: UserType::Student,
                student_number: Some("a024c0001".into()),
            }
        );

        let staff = Harness::new("tanakataro@g.neec.ac.jp", Some("田中 先生"));
        assert_eq!(
            check_registration(&staff.deps(), "t").await.expect("ok"),
            RegisterCheckOutcome::Unregistered { user_type: UserType::Staff, student_number: None }
        );
    }

    #[tokio::test]
    async fn check_利用中と利用停止中と削除30日以内と30日超を出し分ける() {
        let h = Harness::new("a024c0001@g.neec.ac.jp", None);
        let now = h.clock.now();

        // 利用中
        h.google_accounts.insert("sub-1", "a024c0001@g.neec.ac.jp").await.expect("ga");
        h.users.latest_by_google.lock().expect("u").insert(
            GoogleAccountId(101),
            UserAccount {
                user_id: UserId(1),
                generation: 1,
                state: UserAccountState::Active,
                deleted_at: None,
            },
        );
        assert_eq!(
            check_registration(&h.deps(), "t").await.expect("ok"),
            RegisterCheckOutcome::AlreadyRegistered
        );

        // 削除後 30 日以内
        let deleted_10d = now - TimeDelta::days(10);
        h.users.latest_by_google.lock().expect("u").insert(
            GoogleAccountId(101),
            UserAccount {
                user_id: UserId(1),
                generation: 1,
                state: UserAccountState::Deleted,
                deleted_at: Some(deleted_10d),
            },
        );
        assert_eq!(
            check_registration(&h.deps(), "t").await.expect("ok"),
            RegisterCheckOutcome::DeletedWithin30Days {
                deleted_at: deleted_10d,
                restore_deadline: deleted_10d + TimeDelta::days(30),
            }
        );

        // 削除後 30 日超
        let deleted_31d = now - TimeDelta::days(31);
        h.users.latest_by_google.lock().expect("u").insert(
            GoogleAccountId(101),
            UserAccount {
                user_id: UserId(1),
                generation: 1,
                state: UserAccountState::Deleted,
                deleted_at: Some(deleted_31d),
            },
        );
        assert_eq!(
            check_registration(&h.deps(), "t").await.expect("ok"),
            RegisterCheckOutcome::DeletedOver30Days {
                user_type: UserType::Student,
                student_number: Some("a024c0001".into()),
            }
        );

        // 利用停止中(ADR-0050: Googleアカウントが停止なら削除済みでも登録不可)
        h.google_accounts.0.lock().expect("ga").get_mut("sub-1").expect("ga").user_status =
            UserStatus::Suspended;
        assert_eq!(
            check_registration(&h.deps(), "t").await.expect("ok"),
            RegisterCheckOutcome::Suspended
        );
    }

    #[tokio::test]
    async fn register_はメールアドレスを小文字にそろえてgoogleアカウントに保存する() {
        let h = Harness::new("A024C0001@G.NEEC.AC.JP", Some("田中 太郎"));
        register(&h.deps(), "jwt").await.expect("ok");
        let ga = h.google_accounts.find_by_sub("sub-1").await.expect("ga").expect("exists");
        assert_eq!(ga.google_email, "a024c0001@g.neec.ac.jp");
    }

    #[tokio::test]
    async fn register_初回登録でgoogleアカウントと世代1ユーザーとプロフィールとトークンとログを作る()
     {
        let h = Harness::new("a024c0001@g.neec.ac.jp", Some("田中 太郎"));
        *h.departments.0.lock().expect("dept") = Some(DepartmentId(5));
        let now = h.clock.now();

        let out = register(&h.deps(), "jwt").await.expect("ok");
        assert_eq!(
            out,
            RegisterOutcome::Success {
                user_id: UserId(1),
                token: h.raw_token.clone(),
                expires_at: now + TimeDelta::days(30),
            }
        );
        assert!(h.google_accounts.find_by_sub("sub-1").await.expect("ga").is_some());
        let inserted = h.users.inserted.lock().expect("u");
        assert_eq!(inserted.len(), 1);
        assert_eq!(inserted[0].1.google_account_id, GoogleAccountId(101));
        assert_eq!(inserted[0].1.generation, 1);
        assert_eq!(inserted[0].1.user_type, UserType::Student);
        assert_eq!(inserted[0].1.student_number.as_deref(), Some("a024c0001"));
        assert!(inserted[0].1.notify_on);
        assert_eq!(
            *h.profiles.0.lock().expect("p"),
            vec![(UserId(1), "田中 太郎".into(), Some(DepartmentId(5)))]
        );
        assert_eq!(h.tokens.0.lock().expect("t").len(), 1);
        assert_eq!(*h.logs.0.lock().expect("l"), vec![(UserId(1), UserOperation::Register, None)]);
    }

    #[tokio::test]
    async fn register_ユーザーとプロフィールの作成が失敗したらトークンもログも作らない() {
        // ADR-0086: ユーザーとプロフィールは 1 回の書き込み。失敗したらエラーを返し、その先へ進まない
        let h = Harness::new("a024c0001@g.neec.ac.jp", Some("田中 太郎"));
        *h.lifecycle.1.fail_profile.lock().expect("fail") = true;

        let res = register(&h.deps(), "jwt").await;
        assert!(matches!(res, Err(DomainError::Internal(_))));
        assert!(h.users.inserted.lock().expect("u").is_empty());
        assert!(h.profiles.0.lock().expect("p").is_empty());
        assert!(h.tokens.0.lock().expect("t").is_empty());
        assert!(h.logs.0.lock().expect("l").is_empty());
    }

    #[tokio::test]
    async fn register_削除30日超は世代番号をインクリメントして新規作成する() {
        let h = Harness::new("tanakataro@g.neec.ac.jp", None);
        let now = h.clock.now();
        h.google_accounts.insert("sub-1", "tanakataro@g.neec.ac.jp").await.expect("ga");
        h.users.latest_by_google.lock().expect("u").insert(
            GoogleAccountId(101),
            UserAccount {
                user_id: UserId(10),
                generation: 2,
                state: UserAccountState::Deleted,
                deleted_at: Some(now - TimeDelta::days(40)),
            },
        );

        let out = register(&h.deps(), "jwt").await.expect("ok");
        assert!(matches!(out, RegisterOutcome::Success { .. }));
        let inserted = h.users.inserted.lock().expect("u");
        assert_eq!(inserted[0].1.generation, 3);
        assert_eq!(inserted[0].1.user_type, UserType::Staff);
        assert_eq!(inserted[0].1.student_number, None);
        assert_eq!(*h.profiles.0.lock().expect("p"), vec![(UserId(1), "tanakataro".into(), None)]);
    }

    #[tokio::test]
    async fn register_停止中と利用中と30日以内はそのまま登録しない() {
        let h = Harness::new("a024c0001@g.neec.ac.jp", None);
        let now = h.clock.now();
        h.google_accounts.insert("sub-1", "a024c0001@g.neec.ac.jp").await.expect("ga");

        // 30 日以内
        let deleted = now - TimeDelta::days(5);
        h.users.latest_by_google.lock().expect("u").insert(
            GoogleAccountId(101),
            UserAccount {
                user_id: UserId(1),
                generation: 1,
                state: UserAccountState::Deleted,
                deleted_at: Some(deleted),
            },
        );
        assert_eq!(
            register(&h.deps(), "jwt").await.expect("ok"),
            RegisterOutcome::DeletedWithin30Days {
                deleted_at: deleted,
                restore_deadline: deleted + TimeDelta::days(30),
            }
        );

        // 停止中
        h.google_accounts.0.lock().expect("ga").get_mut("sub-1").expect("ga").user_status =
            UserStatus::Suspended;
        assert_eq!(register(&h.deps(), "jwt").await.expect("ok"), RegisterOutcome::Suspended);
        assert!(h.users.inserted.lock().expect("u").is_empty());
    }

    #[tokio::test]
    async fn register_with_choice_復活を選ぶと削除日時で復元しトークン発行とログ記録をする() {
        let h = Harness::new("a024c0001@g.neec.ac.jp", None);
        let now = h.clock.now();
        let deleted_at = now - TimeDelta::days(3);
        h.google_accounts.insert("sub-1", "a024c0001@g.neec.ac.jp").await.expect("ga");
        h.users.latest_by_google.lock().expect("u").insert(
            GoogleAccountId(101),
            UserAccount {
                user_id: UserId(7),
                generation: 1,
                state: UserAccountState::Deleted,
                deleted_at: Some(deleted_at),
            },
        );

        let out =
            register_with_choice(&h.deps(), "jwt", RegisterChoice::Restore).await.expect("ok");
        assert_eq!(
            out,
            RegisterOutcome::Success {
                user_id: UserId(7),
                token: h.raw_token.clone(),
                expires_at: now + TimeDelta::days(30),
            }
        );
        assert_eq!(*h.lifecycle.0.lock().expect("restored"), vec![(UserId(7), deleted_at)]);
        assert_eq!(
            *h.logs.0.lock().expect("l"),
            vec![(UserId(7), UserOperation::RestoreAccount, None)]
        );
    }

    #[tokio::test]
    async fn register_with_choice_新規登録を選ぶと次の世代を作り復活は呼ばない() {
        let h = Harness::new("a024c0001@g.neec.ac.jp", Some("新しい 太郎"));
        let now = h.clock.now();
        let deleted_at = now - TimeDelta::days(3);
        h.google_accounts.insert("sub-1", "a024c0001@g.neec.ac.jp").await.expect("ga");
        h.users.latest_by_google.lock().expect("u").insert(
            GoogleAccountId(101),
            UserAccount {
                user_id: UserId(7),
                generation: 1,
                state: UserAccountState::Deleted,
                deleted_at: Some(deleted_at),
            },
        );

        let out =
            register_with_choice(&h.deps(), "jwt", RegisterChoice::NewAccount).await.expect("ok");
        assert!(matches!(out, RegisterOutcome::Success { user_id: UserId(1), .. }));
        assert!(h.lifecycle.0.lock().expect("restored").is_empty());
        assert_eq!(h.users.inserted.lock().expect("u")[0].1.generation, 2);
        assert_eq!(
            *h.logs.0.lock().expect("l"),
            vec![(UserId(1), UserOperation::Register, Some("new_generation".into()))]
        );
    }

    #[tokio::test]
    async fn register_with_choice_30日超の復活は_conflict_を返す() {
        let h = Harness::new("a024c0001@g.neec.ac.jp", None);
        let now = h.clock.now();
        h.google_accounts.insert("sub-1", "a024c0001@g.neec.ac.jp").await.expect("ga");
        h.users.latest_by_google.lock().expect("u").insert(
            GoogleAccountId(101),
            UserAccount {
                user_id: UserId(7),
                generation: 1,
                state: UserAccountState::Deleted,
                deleted_at: Some(now - TimeDelta::days(31)),
            },
        );

        let err = register_with_choice(&h.deps(), "jwt", RegisterChoice::Restore)
            .await
            .expect_err("expired restore");
        assert!(matches!(err, DomainError::Conflict(_)));
    }
}
