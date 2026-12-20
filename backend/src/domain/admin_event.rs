//! 管理者向けのイベント一覧(sd36)・イベントカレンダー(sd38)の照会用型と query trait。
//! 照会用の小さな trait に分けており、`EventRepo` への統合は #152 で整理する。
use async_trait::async_trait;
use chrono::{DateTime, Datelike, FixedOffset, TimeZone, Utc};
use serde::Serialize;

use crate::domain::error::{DomainError, DomainResult};
use crate::domain::user::UserId;

/// JST(+09:00) の秒オフセット。カレンダーの月境界は学内利用の JST で切る。
const JST_OFFSET_SECS: i32 = 9 * 3600;

/// イベントID(`events.event_id`)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(transparent)]
pub struct AdminEventId(pub i64);

/// sd36-13: イベント一覧の状態フィルタ。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdminEventStatusFilter {
    All,
    Upcoming,
    Canceled,
    Ended,
    Reported,
}

/// sd36-5: 画面に表示するイベントの状態(開催前・中止・終了)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AdminEventDisplayStatus {
    Upcoming,
    Canceled,
    Ended,
}

/// `events.event_status`(1=開催予定、2=中止)と終了日時・現在時刻から表示用の状態を計算する。
pub fn compute_display_status(
    event_status: i32,
    ends_at: DateTime<Utc>,
    now: DateTime<Utc>,
) -> DomainResult<AdminEventDisplayStatus> {
    match event_status {
        2 => Ok(AdminEventDisplayStatus::Canceled),
        1 => {
            if ends_at <= now {
                Ok(AdminEventDisplayStatus::Ended)
            } else {
                Ok(AdminEventDisplayStatus::Upcoming)
            }
        }
        other => Err(DomainError::Internal(format!("events.event_status が想定外: {other}"))),
    }
}

/// 開催形式(1=学内、2=学外、3=オンライン)に応じた場所表示を組み立てる(product-specs/イベント.md)。
pub fn format_event_place(
    venue_type: i32,
    building_name: Option<&str>,
    floor_number: Option<i32>,
    facility_name: Option<&str>,
    event_place: Option<&str>,
) -> String {
    match venue_type {
        1 => match (building_name, floor_number, facility_name) {
            (Some(b), Some(f), Some(name)) => format!("{b} {f}F {name}"),
            (None, None, Some(name)) => name.to_string(),
            (_, _, Some(name)) => name.to_string(),
            _ => "学内".to_string(),
        },
        2 | 3 => event_place.unwrap_or("").to_string(),
        _ => event_place.or(facility_name).unwrap_or("").to_string(),
    }
}

/// UTC 時刻から JST の (年, 月) を返す。
pub fn jst_year_month(now: DateTime<Utc>) -> (i32, u32) {
    let jst = FixedOffset::east_opt(JST_OFFSET_SECS).expect("valid JST offset");
    let dt = now.with_timezone(&jst);
    (dt.year(), dt.month())
}

/// sd38: JST の (年, 月) から `[月初 00:00 JST, 翌月初 00:00 JST)` の UTC 範囲を計算する。
pub fn jst_month_range(year: i32, month: u32) -> DomainResult<(DateTime<Utc>, DateTime<Utc>)> {
    if !(2000..=2100).contains(&year) {
        return Err(DomainError::Invalid("year は 2000〜2100 で指定してください".into()));
    }
    if !(1..=12).contains(&month) {
        return Err(DomainError::Invalid("month は 1〜12 で指定してください".into()));
    }
    let jst = FixedOffset::east_opt(JST_OFFSET_SECS).expect("valid JST offset");
    let start_jst = jst
        .with_ymd_and_hms(year, month, 1, 0, 0, 0)
        .single()
        .ok_or_else(|| DomainError::Invalid("年月が不正です".into()))?;
    let (next_year, next_month) = if month == 12 { (year + 1, 1) } else { (year, month + 1) };
    let end_jst = jst
        .with_ymd_and_hms(next_year, next_month, 1, 0, 0, 0)
        .single()
        .ok_or_else(|| DomainError::Invalid("年月が不正です".into()))?;
    Ok((start_jst.with_timezone(&Utc), end_jst.with_timezone(&Utc)))
}

/// sd36: イベント一覧の 1 行。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AdminEventListItem {
    pub event_id: AdminEventId,
    pub event_title: String,
    pub organizer_id: UserId,
    pub organizer_display_name: String,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    pub venue_type: i32,
    pub place_display: String,
    pub visibility: i32,
    pub has_capacity: bool,
    pub capacity: Option<i32>,
    pub participant_count: i64,
    pub event_status: i32,
    pub display_status: AdminEventDisplayStatus,
    pub cancel_reason: Option<String>,
    pub report_count: i64,
    pub pending_report_count: i64,
}

/// sd36・sd38: イベント詳細。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AdminEventDetail {
    pub event_id: AdminEventId,
    pub event_title: String,
    pub organizer_id: UserId,
    pub organizer_display_name: String,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    pub doors_open_at: Option<DateTime<Utc>>,
    pub entry_deadline: Option<DateTime<Utc>>,
    pub venue_type: i32,
    pub place_display: String,
    pub visibility: i32,
    pub visibility_department_names: Vec<String>,
    pub has_capacity: bool,
    pub capacity: Option<i32>,
    pub participant_count: i64,
    pub description: Option<String>,
    pub event_status: i32,
    pub display_status: AdminEventDisplayStatus,
    pub cancel_reason: Option<String>,
    pub canceled_at: Option<DateTime<Utc>>,
    pub like_count: i32,
    pub share_count: i32,
    pub posted_at: DateTime<Utc>,
    pub report_count: i64,
    pub pending_report_count: i64,
}

/// sd38: カレンダーのイベント 1 件。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AdminEventCalendarItem {
    pub event_id: AdminEventId,
    pub event_title: String,
    pub organizer_id: UserId,
    pub organizer_display_name: String,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    pub venue_type: i32,
    pub place_display: String,
    /// 右欄の「56 / 60人」(管理 Web のデザイン P2-Admin-Calendar)。数え方は一覧(sd36)と同じ
    pub has_capacity: bool,
    pub capacity: Option<i32>,
    pub participant_count: i64,
    pub event_status: i32,
    pub display_status: AdminEventDisplayStatus,
    pub cancel_reason: Option<String>,
    pub report_count: i64,
    pub pending_report_count: i64,
}

/// sd38: カレンダー応答。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AdminEventCalendarOutcome {
    pub year: i32,
    pub month: u32,
    pub events: Vec<AdminEventCalendarItem>,
}

/// sd36・sd38 用の読み取り専用イベント照会 trait(イベントDM・イベント参加申請DM・通報DM の読み取り)。
#[async_trait]
pub trait AdminEventQueryRepo: Send + Sync {
    /// sd36-3〜11・15〜23: 削除済みを除く全イベントを参加人数・通報件数つきで取得する。
    async fn list_events(
        &self,
        keyword: Option<&str>,
        status: AdminEventStatusFilter,
        now: DateTime<Utc>,
    ) -> DomainResult<Vec<AdminEventListItem>>;

    /// sd36-25〜26・sd38-21〜22: イベント詳細を 1 件取得する(削除済みは None)。
    async fn find_event_detail(
        &self,
        event_id: AdminEventId,
        now: DateTime<Utc>,
    ) -> DomainResult<Option<AdminEventDetail>>;

    /// sd38-3〜8・12〜17: 指定期間に重なる削除済み以外の全イベント(学内・学外・オンライン)を通報件数つきで取得する。
    async fn list_calendar_events(
        &self,
        range_start: DateTime<Utc>,
        range_end: DateTime<Utc>,
        now: DateTime<Utc>,
    ) -> DomainResult<Vec<AdminEventCalendarItem>>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn イベントの表示状態とjstの月範囲が正しく計算できる() {
        let now = Utc.with_ymd_and_hms(2026, 12, 17, 12, 0, 0).single().expect("valid");
        let future = Utc.with_ymd_and_hms(2026, 12, 20, 12, 0, 0).single().expect("valid");
        let past = Utc.with_ymd_and_hms(2026, 12, 10, 12, 0, 0).single().expect("valid");

        assert_eq!(
            compute_display_status(1, future, now).expect("upcoming"),
            AdminEventDisplayStatus::Upcoming
        );
        assert_eq!(
            compute_display_status(1, past, now).expect("ended"),
            AdminEventDisplayStatus::Ended
        );
        assert_eq!(
            compute_display_status(2, future, now).expect("canceled"),
            AdminEventDisplayStatus::Canceled
        );
        assert!(compute_display_status(9, future, now).is_err());

        // 2026-12 JST = [2026-11-30T15:00:00Z, 2026-12-31T15:00:00Z)
        let (s, e) = jst_month_range(2026, 12).expect("dec");
        assert_eq!(s, Utc.with_ymd_and_hms(2026, 11, 30, 15, 0, 0).single().expect("start"));
        assert_eq!(e, Utc.with_ymd_and_hms(2026, 12, 31, 15, 0, 0).single().expect("end"));

        assert!(jst_month_range(1999, 1).is_err());
        assert!(jst_month_range(2026, 0).is_err());
        assert!(jst_month_range(2026, 13).is_err());
    }

    #[test]
    fn 開催形式ごとの場所表示を組み立てられる() {
        assert_eq!(
            format_event_place(1, Some("3号館"), Some(2), Some("201教室"), None),
            "3号館 2F 201教室"
        );
        assert_eq!(format_event_place(1, None, None, Some("中央広場"), None), "中央広場");
        assert_eq!(format_event_place(2, None, None, None, Some("蒲田駅前")), "蒲田駅前");
        assert_eq!(
            format_event_place(3, None, None, None, Some("https://meet.example.com")),
            "https://meet.example.com"
        );
    }
}
