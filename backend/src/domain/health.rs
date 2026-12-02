//! サーバの生存確認。最初の「縦に 1 本通す」ための最小のドメイン型。

use serde::Serialize;

/// サーバの状態。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Health {
    pub status: &'static str,
    pub service: &'static str,
}

impl Health {
    pub fn ok() -> Self {
        Self { status: "ok", service: "kamatta-backend" }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ok_は_status_ok_を返す() {
        assert_eq!(Health::ok().status, "ok");
    }
}
