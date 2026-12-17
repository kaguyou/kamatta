//! プロフィール(エンティティ)と プロフィールDM の trait(sd02・sd23 で使う分)。
use async_trait::async_trait;

use crate::domain::department::DepartmentId;
use crate::domain::error::DomainResult;
use crate::domain::user::UserId;

/// 設定画面(sd23-6〜8)で表示するプロフィール要約。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileSummary {
    pub user_id: UserId,
    pub display_name: String,
    pub college: Option<String>,
    pub department_name: Option<String>,
    pub grade: Option<i32>,
}

/// プロフィールDM(sd02・sd23 分)。
#[async_trait]
pub trait ProfileRepo: Send + Sync {
    /// sd02-21・85: プロフィールを作成する(氏名・学科ID)。
    /// 登録のユースケースはユーザーも一緒に作るので、これではなく
    /// `AccountLifecycleRepo::create_user_with_profile` を使う(ADR-0086)。
    async fn create(
        &self,
        user_id: UserId,
        display_name: &str,
        department_id: Option<DepartmentId>,
    ) -> DomainResult<()>;

    /// sd23-6: プロフィールを取得する(名前・所属学科・学年)。
    async fn find_summary_by_user_id(
        &self,
        user_id: UserId,
    ) -> DomainResult<Option<ProfileSummary>>;
}
