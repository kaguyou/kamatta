use crate::domain::health::Health;

/// 生存確認。外部依存がないので trait を受け取らない。
pub fn check_health() -> Health {
    Health::ok()
}
