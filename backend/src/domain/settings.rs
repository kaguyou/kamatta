//! sd23 設定画面の応答型。
//! product-specs/アカウントと設定.md に従い、公開範囲・タイムライン絞り込みは持たない。
use serde::Serialize;

use crate::domain::notification_setting::NotificationKind;
use crate::domain::user::{UserId, UserType};

/// sd23-2〜18: `GET /settings` の応答。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UserSettings {
    pub user_id: UserId,
    pub display_name: String,
    pub user_type: UserType,
    pub college: Option<String>,
    pub department_name: Option<String>,
    pub grade: Option<i32>,
    pub email: String,
    pub notify_on: bool,
    /// オフにしている通知種別(1〜9)。含まれない種別はオン(sd23-15)。
    pub disabled_notification_kinds: Vec<NotificationKind>,
}

/// sd23-20〜24: `PATCH /settings/notifications` の応答。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NotifyOnUpdated {
    pub notify_on: bool,
}

/// sd23-26〜32: `PUT /settings/notifications/kinds/{kind}` の応答。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NotificationKindUpdated {
    pub kind: NotificationKind,
    pub enabled: bool,
}

/// sd23-38〜44: `POST /auth/logout` の応答。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LogoutOutcome {
    pub status: &'static str,
}

/// sd23-50〜111: `DELETE /account` の応答。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DeleteAccountOutcome {
    pub status: &'static str,
}
