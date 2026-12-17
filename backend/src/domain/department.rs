//! 所属学科(エンティティ)と 所属学科DM の trait。
//! 学籍番号と学科の対応表は未決定(#79)のため、対応が見つからない場合は None(空)を返す。
use async_trait::async_trait;

use crate::domain::error::DomainResult;

/// 学科ID(`departments.department_id`)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DepartmentId(pub i64);

/// 所属学科(`departments` 表)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Department {
    pub department_id: DepartmentId,
    pub college: String,
    pub department_name: String,
}

/// 所属学科DM。
#[async_trait]
pub trait DepartmentRepo: Send + Sync {
    /// 学籍番号から所属学科を取得する(sd02、product-specs/アカウントと設定.md)。
    /// 対応表が未定(#79)または一致しない場合は `Ok(None)`。
    async fn find_by_student_number(
        &self,
        student_number: &str,
    ) -> DomainResult<Option<DepartmentId>>;
}
