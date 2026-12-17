//! 所属学科(エンティティ)と 所属学科DM の trait。
//! 学籍番号と学科の対応表は未決定(#79)のため、対応が見つからない場合は None(空)を返す。
use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use crate::domain::error::DomainResult;

/// 学科ID(`departments.department_id`)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct DepartmentId(pub i64);

/// 所属学科(`departments` 表)。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Department {
    pub department_id: DepartmentId,
    pub college: String,
    pub department_name: String,
}

/// sd04・sd10 で使う公開先・絞り込みの選択肢一覧(product-specs/アカウントと設定.md: カレッジ・学科・学年)。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DepartmentOptions {
    pub departments: Vec<Department>,
    pub grades: Vec<i32>,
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

    /// sd04・sd10: 選べるカレッジと学科の一覧を取得する。
    async fn list_all(&self) -> DomainResult<Vec<Department>> {
        Ok(Vec::new())
    }

    /// sd04: 指定した学科ID のうち DB に存在するものを返す(公開先の検証用)。
    async fn existing_ids(&self, _ids: &[DepartmentId]) -> DomainResult<Vec<DepartmentId>> {
        Ok(Vec::new())
    }
}
