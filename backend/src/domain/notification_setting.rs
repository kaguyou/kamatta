//! 通知種別設定(エンティティ)と 通知種別設定DM の trait(sd23、product-specs/通知.md)。
//! マイグレーション 0018(ADR-0052)により、行があればオフ・無ければオンを表す。
use async_trait::async_trait;
use serde::Serialize;

use crate::domain::error::{DomainError, DomainResult};
use crate::domain::user::UserId;

/// 設定でオン/オフを切り替えられる通知の種類(1〜9。product-specs/通知.md、er-diagram.md)。
/// 10〜12(イベント中止・日時場所変更・管理者削除)は常にオンのためここには含めない。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum NotificationKind {
    /// 1: いいね
    Like = 1,
    /// 2: 共有
    Share = 2,
    /// 3: 返信
    Reply = 3,
    /// 4: フォロー
    Follow = 4,
    /// 5: 新しい投稿・イベント(ベルをオンにした人)
    NewPostOrEvent = 5,
    /// 6: イベントへの参加・取り消し
    EventParticipation = 6,
    /// 7: イベントチャット
    EventChat = 7,
    /// 8: 前日のお知らせ
    EventDayBefore = 8,
    /// 9: DM
    DirectMessage = 9,
}

impl NotificationKind {
    pub fn code(self) -> i32 {
        self as i32
    }
}

impl Serialize for NotificationKind {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_i32(self.code())
    }
}

impl TryFrom<i32> for NotificationKind {
    type Error = DomainError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::Like),
            2 => Ok(Self::Share),
            3 => Ok(Self::Reply),
            4 => Ok(Self::Follow),
            5 => Ok(Self::NewPostOrEvent),
            6 => Ok(Self::EventParticipation),
            7 => Ok(Self::EventChat),
            8 => Ok(Self::EventDayBefore),
            9 => Ok(Self::DirectMessage),
            other => Err(DomainError::Invalid(format!(
                "通知種別は 1〜9 の範囲で指定する必要がある(指定値: {other})"
            ))),
        }
    }
}

/// 通知種別設定DM(sd23-12・27・30)。
#[async_trait]
pub trait NotificationTypeSettingRepo: Send + Sync {
    /// sd23-12: オフにしている通知の種類を取得する(昇順)。
    async fn find_disabled_kinds(&self, user_id: UserId) -> DomainResult<Vec<NotificationKind>>;

    /// sd23-27: 通知種別設定を登録する(オフにする。すでにあれば何もしない)。
    async fn disable_kind(&self, user_id: UserId, kind: NotificationKind) -> DomainResult<()>;

    /// sd23-30: 通知種別設定を削除する(オンにする)。
    async fn enable_kind(&self, user_id: UserId, kind: NotificationKind) -> DomainResult<()>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 通知種別は1から9だけを受け付ける() {
        for code in 1..=9 {
            let kind = NotificationKind::try_from(code).expect("valid kind");
            assert_eq!(kind.code(), code);
        }
        for bad in [0, 10, 11, 12, -1] {
            assert!(matches!(NotificationKind::try_from(bad), Err(DomainError::Invalid(_))));
        }
    }
}
