//! 所属学科DM の PostgreSQL 実装(`departments` 表)。
//! 学籍番号と学科の対応表は未決定(#79)のため、現時点では None(未設定)を返す。
use async_trait::async_trait;

use crate::domain::department::{DepartmentId, DepartmentRepo};
use crate::domain::error::DomainResult;

pub struct PgDepartmentRepo;

impl PgDepartmentRepo {
    pub fn new() -> Self {
        Self
    }
}

impl Default for PgDepartmentRepo {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl DepartmentRepo for PgDepartmentRepo {
    async fn find_by_student_number(
        &self,
        _student_number: &str,
    ) -> DomainResult<Option<DepartmentId>> {
        // 学籍番号と学科の対応表が未決定(#79、product-specs/アカウントと設定.md)のため空にする。
        Ok(None)
    }
}
