//! 時刻の注入(ARCHITECTURE.md §5)。テストでは固定時刻を差し込む。
use chrono::{DateTime, Utc};

pub trait Clock: Send + Sync {
    fn now(&self) -> DateTime<Utc>;
}
