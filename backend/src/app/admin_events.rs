//! sd36 イベント画面（管理者）ctl・sd38 イベントカレンダー画面（管理者）ctl の照会ユースケース。
//! イベント削除は既存の sd40(`app::events::delete_event`)を再利用する。
use std::sync::Arc;

use crate::domain::admin_event::{
    AdminEventCalendarOutcome, AdminEventDetail, AdminEventId, AdminEventListItem,
    AdminEventStatusFilter, jst_month_range, jst_year_month,
};
use crate::domain::clock::Clock;
use crate::domain::error::{DomainError, DomainResult};
use crate::domain::event::EventQueryRepo;

/// sd36・sd38 が使う外部依存。
#[derive(Clone)]
pub struct AdminEventsDeps {
    pub events: Arc<dyn EventQueryRepo>,
    pub clock: Arc<dyn Clock>,
}

/// sd36-2〜11・14〜23: 削除済み以外の全イベントを参加人数・通報件数つきで取得する。
pub async fn list_events(
    deps: &AdminEventsDeps,
    raw_keyword: Option<&str>,
    status: AdminEventStatusFilter,
) -> DomainResult<Vec<AdminEventListItem>> {
    let keyword = raw_keyword.map(str::trim).filter(|s| !s.is_empty());
    if let Some(kw) = keyword
        && kw.chars().count() > 255
    {
        return Err(DomainError::Invalid("検索キーワードは 255 文字以内で入力してください".into()));
    }
    let now = deps.clock.now();
    deps.events.list_admin_events(keyword, status, now).await
}

/// sd36-25〜26・sd38-21〜22: イベントの詳細を 1 件取得する。
pub async fn get_event_detail(
    deps: &AdminEventsDeps,
    event_id: AdminEventId,
) -> DomainResult<AdminEventDetail> {
    let now = deps.clock.now();
    deps.events.find_admin_event_detail(event_id, now).await?.ok_or(DomainError::NotFound)
}

/// sd38-2〜8・11〜17: 指定年月(省略時は現在の JST 年月)の全体カレンダー用イベント一覧を取得する。
pub async fn list_calendar_events(
    deps: &AdminEventsDeps,
    year: Option<i32>,
    month: Option<u32>,
) -> DomainResult<AdminEventCalendarOutcome> {
    let now = deps.clock.now();
    let (default_year, default_month) = jst_year_month(now);
    let (y, m) = match (year, month) {
        (Some(y), Some(m)) => (y, m),
        (None, None) => (default_year, default_month),
        _ => {
            return Err(DomainError::Invalid(
                "year と month は両方指定するか両方省略してください".into(),
            ));
        }
    };
    let (range_start, range_end) = jst_month_range(y, m)?;
    let events = deps.events.list_admin_calendar_events(range_start, range_end, now).await?;
    Ok(AdminEventCalendarOutcome { year: y, month: m, events })
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use async_trait::async_trait;
    use chrono::{DateTime, TimeZone, Utc};

    use super::*;
    use crate::domain::admin_event::{AdminEventCalendarItem, AdminEventDisplayStatus};
    use crate::domain::user::UserId;

    fn now() -> DateTime<Utc> {
        // 2026-12-31T16:00:00Z = 2027-01-01T01:00:00 JST
        Utc.with_ymd_and_hms(2026, 12, 31, 16, 0, 0).single().expect("valid")
    }

    struct FixedClock(DateTime<Utc>);
    impl Clock for FixedClock {
        fn now(&self) -> DateTime<Utc> {
            self.0
        }
    }

    #[derive(Default)]
    struct FakeEvents {
        list: Vec<AdminEventListItem>,
        detail: Option<AdminEventDetail>,
        calendar: Vec<AdminEventCalendarItem>,
        last_range: Mutex<Option<(DateTime<Utc>, DateTime<Utc>)>>,
        last_filter: Mutex<Option<(Option<String>, AdminEventStatusFilter)>>,
    }

    #[async_trait]
    impl EventQueryRepo for FakeEvents {
        async fn list_visible_by_floor(
            &self,
            _building_id: crate::domain::facility::BuildingId,
            _floor_number: i32,
            _viewer_id: UserId,
            _now: DateTime<Utc>,
        ) -> DomainResult<Vec<crate::domain::facility::FloorEventItem>> {
            Ok(vec![])
        }
        async fn list_visible_outdoor(
            &self,
            _viewer_id: UserId,
            _now: DateTime<Utc>,
        ) -> DomainResult<Vec<crate::domain::facility::FloorEventItem>> {
            Ok(vec![])
        }
        async fn list_admin_events(
            &self,
            keyword: Option<&str>,
            status: AdminEventStatusFilter,
            _now: DateTime<Utc>,
        ) -> DomainResult<Vec<AdminEventListItem>> {
            *self.last_filter.lock().expect("lock") = Some((keyword.map(String::from), status));
            Ok(self.list.clone())
        }
        async fn find_admin_event_detail(
            &self,
            _event_id: AdminEventId,
            _now: DateTime<Utc>,
        ) -> DomainResult<Option<AdminEventDetail>> {
            Ok(self.detail.clone())
        }
        async fn list_admin_calendar_events(
            &self,
            range_start: DateTime<Utc>,
            range_end: DateTime<Utc>,
            _now: DateTime<Utc>,
        ) -> DomainResult<Vec<AdminEventCalendarItem>> {
            *self.last_range.lock().expect("lock") = Some((range_start, range_end));
            Ok(self.calendar.clone())
        }
        async fn list_participating_event_ids(&self, _user_id: UserId) -> DomainResult<Vec<i64>> {
            Ok(vec![])
        }
        async fn list_calendar_visible_by_ids_in_period(
            &self,
            _event_ids: &[i64],
            _viewer_id: UserId,
            _period: crate::domain::calendar::CalendarPeriod,
            _now: DateTime<Utc>,
        ) -> DomainResult<Vec<crate::domain::calendar::CalendarEventItem>> {
            Ok(vec![])
        }
        async fn list_calendar_visible_in_period(
            &self,
            _viewer_id: UserId,
            _period: crate::domain::calendar::CalendarPeriod,
            _now: DateTime<Utc>,
        ) -> DomainResult<Vec<crate::domain::calendar::CalendarEventItem>> {
            Ok(vec![])
        }
        async fn list_upcoming_user_events(
            &self,
            _viewer: &crate::domain::post::PostViewer,
            _now: DateTime<Utc>,
        ) -> DomainResult<Vec<crate::domain::search::NextScheduleCandidate>> {
            Ok(vec![])
        }
        async fn search_visible_events(
            &self,
            _viewer: &crate::domain::post::PostViewer,
            _keyword: &str,
            _limit: i64,
            _offset: i64,
        ) -> DomainResult<Vec<crate::domain::search::SearchEventItem>> {
            Ok(vec![])
        }
        async fn count_today_visible_events_by_facility(
            &self,
            _viewer: &crate::domain::post::PostViewer,
            _facility_ids: &[crate::domain::facility::FacilityId],
            _day_start_utc: DateTime<Utc>,
            _day_end_utc: DateTime<Utc>,
        ) -> DomainResult<std::collections::HashMap<crate::domain::facility::FacilityId, i64>>
        {
            Ok(std::collections::HashMap::new())
        }
    }

    #[tokio::test]
    async fn sd36_一覧の検索キーワードは空白をトリムし空はnoneとして渡す() {
        let repo = Arc::new(FakeEvents {
            list: vec![AdminEventListItem {
                event_id: AdminEventId(1),
                event_title: "学園祭".into(),
                organizer_id: UserId(1),
                organizer_display_name: "実行委".into(),
                starts_at: now(),
                ends_at: now(),
                venue_type: 1,
                place_display: "3号館 1F ホール".into(),
                visibility: 1,
                has_capacity: true,
                capacity: Some(100),
                participant_count: 42,
                event_status: 1,
                display_status: AdminEventDisplayStatus::Upcoming,
                cancel_reason: None,
                report_count: 2,
                pending_report_count: 1,
            }],
            ..Default::default()
        });
        let deps = AdminEventsDeps { events: repo.clone(), clock: Arc::new(FixedClock(now())) };

        let out =
            list_events(&deps, Some("  　 "), AdminEventStatusFilter::Reported).await.expect("ok");
        assert_eq!(out.len(), 1);
        assert_eq!(
            *repo.last_filter.lock().expect("lock"),
            Some((None, AdminEventStatusFilter::Reported))
        );

        assert!(matches!(
            list_events(&deps, Some(&"あ".repeat(256)), AdminEventStatusFilter::All).await,
            Err(DomainError::Invalid(_))
        ));
    }

    #[tokio::test]
    async fn sd38_年月省略時はjstの現在年月を使い片方だけ指定や範囲外は400を返す() {
        let repo = Arc::new(FakeEvents::default());
        let deps = AdminEventsDeps { events: repo.clone(), clock: Arc::new(FixedClock(now())) };

        // 2026-12-31T16:00:00Z は JST で 2027年1月
        let cal = list_calendar_events(&deps, None, None).await.expect("default jst month");
        assert_eq!(cal.year, 2027);
        assert_eq!(cal.month, 1);
        assert_eq!(
            *repo.last_range.lock().expect("lock"),
            Some((
                Utc.with_ymd_and_hms(2026, 12, 31, 15, 0, 0).single().expect("s"),
                Utc.with_ymd_and_hms(2027, 1, 31, 15, 0, 0).single().expect("e"),
            ))
        );

        assert!(matches!(
            list_calendar_events(&deps, Some(2026), None).await,
            Err(DomainError::Invalid(_))
        ));
        assert!(matches!(
            list_calendar_events(&deps, Some(2026), Some(13)).await,
            Err(DomainError::Invalid(_))
        ));
    }

    #[tokio::test]
    async fn sd36_sd38_存在しないイベントの詳細は404を返す() {
        let repo = Arc::new(FakeEvents::default());
        let deps = AdminEventsDeps { events: repo, clock: Arc::new(FixedClock(now())) };
        assert!(matches!(
            get_event_detail(&deps, AdminEventId(999)).await,
            Err(DomainError::NotFound)
        ));
    }
}
