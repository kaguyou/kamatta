//! sd11 カレンダー画面ctl(`docs/references/seqdiag/sd11-カレンダー画面.md`・`ctl-user.puml` C11)。
use std::sync::Arc;

use chrono::{DateTime, Utc};

use crate::domain::calendar::{
    AllCalendarResponse, CalendarPeriod, DeleteScheduleOutcome, PersonalCalendarResponse,
    ScheduleId, UserScheduleRepo,
};
use crate::domain::clock::Clock;
use crate::domain::error::{DomainError, DomainResult};
use crate::domain::event::EventQueryRepo;
use crate::domain::user::UserId;

#[derive(Clone)]
pub struct CalendarDeps {
    /// ユーザー予定DM。削除は操作ログの記録と 1 つのトランザクションで行う(ADR-0086 の形 1)
    pub schedules: Arc<dyn UserScheduleRepo>,
    pub events: Arc<dyn EventQueryRepo>,
    pub clock: Arc<dyn Clock>,
}

/// sd11-2〜12・23〜30(個人): 個人カレンダーの予定(自分の予定 + 参加中イベント)を取得する。
pub async fn get_personal_calendar(
    deps: &CalendarDeps,
    viewer_id: UserId,
    from: DateTime<Utc>,
    to: DateTime<Utc>,
) -> DomainResult<PersonalCalendarResponse> {
    let period = CalendarPeriod::new(from, to)?;
    // sd11-3〜5: 自分で追加したユーザー予定を取得する(期間)
    let schedules = deps.schedules.list_by_period(viewer_id, period).await?;
    // sd11-6〜8: 参加しているイベントID一覧を取得する
    let event_ids = deps.events.list_participating_event_ids(viewer_id).await?;
    // sd11-9〜11: 参加イベントのうち期間内・公開範囲内・中止は開催日当日までのものを取得する
    let events = if event_ids.is_empty() {
        Vec::new()
    } else {
        let now = deps.clock.now();
        deps.events
            .list_calendar_visible_by_ids_in_period(&event_ids, viewer_id, period, now)
            .await?
    };
    Ok(PersonalCalendarResponse { schedules, events })
}

/// sd11-14〜18・23〜30(全体): 全体カレンダーのイベント(公開範囲内)を取得する。
pub async fn get_all_calendar(
    deps: &CalendarDeps,
    viewer_id: UserId,
    from: DateTime<Utc>,
    to: DateTime<Utc>,
) -> DomainResult<AllCalendarResponse> {
    let period = CalendarPeriod::new(from, to)?;
    let now = deps.clock.now();
    // sd11-15〜17: 学内の公開範囲内イベントを取得する(中止は開催日当日まで)
    let events = deps.events.list_calendar_visible_in_period(viewer_id, period, now).await?;
    Ok(AllCalendarResponse { events })
}

/// sd11-43〜49: 自分で追加した予定を削除し、ユーザー操作ログ(種別 37)に記録する。
pub async fn delete_schedule(
    deps: &CalendarDeps,
    user_id: UserId,
    schedule_id: ScheduleId,
) -> DomainResult<DeleteScheduleOutcome> {
    // sd11-44〜48: ユーザー予定を削除し(本人かつ未削除の行のみ)、予定の削除を記録する。
    // 削除と記録は 1 つのトランザクション(ADR-0086 の形 1。`UserScheduleRepo::delete`)
    let now = deps.clock.now();
    let deleted = deps.schedules.delete(user_id, schedule_id, now).await?;
    if !deleted {
        return Err(DomainError::NotFound);
    }
    Ok(DeleteScheduleOutcome { schedule_id, deleted: true })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    use async_trait::async_trait;
    use chrono::{TimeDelta, TimeZone};

    use crate::domain::calendar::{
        CalendarEventItem, UserScheduleItem, ValidatedScheduleInput, schedule_log_detail,
    };
    use crate::domain::user_operation_log::UserOperation;

    struct FixedClock(DateTime<Utc>);
    impl Clock for FixedClock {
        fn now(&self) -> DateTime<Utc> {
            self.0
        }
    }

    #[derive(Default)]
    struct FakeStore {
        schedules: Vec<UserScheduleItem>,
        participating_ids: Vec<(UserId, i64)>,
        events: Vec<CalendarEventItem>,
        by_ids_calls: usize,
        logs: Vec<(UserId, UserOperation, Option<String>)>,
    }

    #[derive(Clone)]
    struct FakeRepos(Arc<Mutex<FakeStore>>);

    #[async_trait]
    impl UserScheduleRepo for FakeRepos {
        async fn list_by_period(
            &self,
            user_id: UserId,
            period: CalendarPeriod,
        ) -> DomainResult<Vec<UserScheduleItem>> {
            let s = self.0.lock().expect("lock");
            Ok(s.schedules
                .iter()
                .filter(|item| {
                    item.user_id == user_id
                        && item.starts_at < period.to
                        && (item.ends_at > period.from
                            || (item.all_day && item.ends_at >= period.from))
                })
                .cloned()
                .collect())
        }

        async fn list_upcoming(
            &self,
            user_id: UserId,
            jst_today_start_utc: DateTime<Utc>,
        ) -> DomainResult<Vec<UserScheduleItem>> {
            let s = self.0.lock().expect("lock");
            Ok(s.schedules
                .iter()
                .filter(|item| item.user_id == user_id && item.starts_at >= jst_today_start_utc)
                .cloned()
                .collect())
        }

        async fn find_owned(
            &self,
            _user_id: UserId,
            _schedule_id: ScheduleId,
        ) -> DomainResult<Option<UserScheduleItem>> {
            Ok(None)
        }

        async fn create(
            &self,
            _user_id: UserId,
            _input: &ValidatedScheduleInput,
            _now: DateTime<Utc>,
        ) -> DomainResult<UserScheduleItem> {
            Err(DomainError::Internal("unused".into()))
        }

        async fn update(
            &self,
            _user_id: UserId,
            _schedule_id: ScheduleId,
            _input: &ValidatedScheduleInput,
            _now: DateTime<Utc>,
        ) -> DomainResult<Option<UserScheduleItem>> {
            Ok(None)
        }

        async fn delete(
            &self,
            user_id: UserId,
            schedule_id: ScheduleId,
            _now: DateTime<Utc>,
        ) -> DomainResult<bool> {
            let mut s = self.0.lock().expect("lock");
            let before = s.schedules.len();
            s.schedules
                .retain(|item| !(item.user_id == user_id && item.schedule_id == schedule_id));
            let deleted = s.schedules.len() < before;
            if deleted {
                // 本物と同じく、削除できたときだけ同じ書き込みで操作ログ 37 を残す
                s.logs.push((
                    user_id,
                    UserOperation::DeleteSchedule,
                    Some(schedule_log_detail(schedule_id)),
                ));
            }
            Ok(deleted)
        }
    }

    #[async_trait]
    impl EventQueryRepo for FakeRepos {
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
            _keyword: Option<&str>,
            _status: crate::domain::admin_event::AdminEventStatusFilter,
            _now: DateTime<Utc>,
        ) -> DomainResult<Vec<crate::domain::admin_event::AdminEventListItem>> {
            Ok(vec![])
        }

        async fn find_admin_event_detail(
            &self,
            _event_id: crate::domain::admin_event::AdminEventId,
            _now: DateTime<Utc>,
        ) -> DomainResult<Option<crate::domain::admin_event::AdminEventDetail>> {
            Ok(None)
        }

        async fn list_admin_calendar_events(
            &self,
            _range_start: DateTime<Utc>,
            _range_end: DateTime<Utc>,
            _now: DateTime<Utc>,
        ) -> DomainResult<Vec<crate::domain::admin_event::AdminEventCalendarItem>> {
            Ok(vec![])
        }

        async fn list_participating_event_ids(&self, user_id: UserId) -> DomainResult<Vec<i64>> {
            let s = self.0.lock().expect("lock");
            Ok(s.participating_ids
                .iter()
                .filter(|(u, _)| *u == user_id)
                .map(|(_, eid)| *eid)
                .collect())
        }

        async fn list_calendar_visible_by_ids_in_period(
            &self,
            event_ids: &[i64],
            _viewer_id: UserId,
            period: CalendarPeriod,
            _now: DateTime<Utc>,
        ) -> DomainResult<Vec<CalendarEventItem>> {
            let mut s = self.0.lock().expect("lock");
            s.by_ids_calls += 1;
            Ok(s.events
                .iter()
                .filter(|e| {
                    event_ids.contains(&e.event_id)
                        && e.starts_at < period.to
                        && e.ends_at > period.from
                })
                .cloned()
                .collect())
        }

        async fn list_calendar_visible_in_period(
            &self,
            _viewer_id: UserId,
            period: CalendarPeriod,
            _now: DateTime<Utc>,
        ) -> DomainResult<Vec<CalendarEventItem>> {
            let s = self.0.lock().expect("lock");
            Ok(s.events
                .iter()
                .filter(|e| e.starts_at < period.to && e.ends_at > period.from)
                .cloned()
                .collect())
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

    fn setup() -> (CalendarDeps, Arc<Mutex<FakeStore>>, DateTime<Utc>) {
        let now = Utc.with_ymd_and_hms(2026, 12, 17, 3, 0, 0).single().expect("valid");
        let store = Arc::new(Mutex::new(FakeStore {
            schedules: vec![
                UserScheduleItem {
                    schedule_id: ScheduleId(1),
                    user_id: UserId(10),
                    title: "レポート提出".into(),
                    category: 2,
                    category_label: "課題・試験".into(),
                    starts_at: now + TimeDelta::hours(1),
                    ends_at: now + TimeDelta::hours(2),
                    all_day: false,
                    place: Some("Teams".into()),
                    memo: None,
                },
                UserScheduleItem {
                    schedule_id: ScheduleId(2),
                    user_id: UserId(20),
                    title: "他人の予定".into(),
                    category: 5,
                    category_label: "プライベート".into(),
                    starts_at: now + TimeDelta::hours(1),
                    ends_at: now + TimeDelta::hours(2),
                    all_day: false,
                    place: None,
                    memo: None,
                },
            ],
            participating_ids: vec![(UserId(10), 100)],
            events: vec![
                CalendarEventItem {
                    event_id: 100,
                    event_title: "トーク会".into(),
                    organizer_id: UserId(99),
                    organizer_display_name: "図書委員".into(),
                    starts_at: now + TimeDelta::hours(3),
                    ends_at: now + TimeDelta::hours(4),
                    venue_type: 1,
                    facility_id: None,
                    place: "3号館 3F 305".into(),
                    event_status: 1,
                    cancel_reason: None,
                    is_participating: true,
                    is_mine: false,
                },
                CalendarEventItem {
                    event_id: 101,
                    event_title: "全体説明会".into(),
                    organizer_id: UserId(99),
                    organizer_display_name: "学生会".into(),
                    starts_at: now + TimeDelta::hours(5),
                    ends_at: now + TimeDelta::hours(6),
                    venue_type: 3,
                    facility_id: None,
                    place: "https://meet.example.com".into(),
                    event_status: 1,
                    cancel_reason: None,
                    is_participating: false,
                    is_mine: false,
                },
            ],
            ..Default::default()
        }));
        let repos = FakeRepos(store.clone());
        let deps = CalendarDeps {
            schedules: Arc::new(repos.clone()),
            events: Arc::new(repos),
            clock: Arc::new(FixedClock(now)),
        };
        (deps, store, now)
    }

    #[tokio::test]
    async fn 個人カレンダーは本人の予定と参加イベントを返す() {
        let (deps, store, now) = setup();
        let res = get_personal_calendar(
            &deps,
            UserId(10),
            now - TimeDelta::hours(1),
            now + TimeDelta::hours(10),
        )
        .await
        .expect("ok");

        assert_eq!(res.schedules.len(), 1);
        assert_eq!(res.schedules[0].schedule_id, ScheduleId(1));
        assert_eq!(res.events.len(), 1);
        assert_eq!(res.events[0].event_id, 100);
        assert_eq!(store.lock().expect("lock").by_ids_calls, 1);
    }

    #[tokio::test]
    async fn 参加イベントが無い場合はイベントid検索を呼ばず空一覧を返す() {
        let (deps, store, now) = setup();
        let res = get_personal_calendar(
            &deps,
            UserId(20),
            now - TimeDelta::hours(1),
            now + TimeDelta::hours(10),
        )
        .await
        .expect("ok");

        assert_eq!(res.schedules.len(), 1);
        assert_eq!(res.schedules[0].schedule_id, ScheduleId(2));
        assert!(res.events.is_empty());
        assert_eq!(store.lock().expect("lock").by_ids_calls, 0);
    }

    #[tokio::test]
    async fn 全体カレンダーは期間内の公開範囲イベントを返す() {
        let (deps, _, now) = setup();
        let res = get_all_calendar(
            &deps,
            UserId(10),
            now - TimeDelta::hours(1),
            now + TimeDelta::hours(10),
        )
        .await
        .expect("ok");

        assert_eq!(res.events.len(), 2);
    }

    #[tokio::test]
    async fn 期間が不正な場合は400相当のエラーを返す() {
        let (deps, _, now) = setup();
        let err = get_personal_calendar(&deps, UserId(10), now, now).await.expect_err("invalid");
        assert!(matches!(err, DomainError::Invalid(_)));

        let err = get_all_calendar(&deps, UserId(10), now + TimeDelta::hours(1), now)
            .await
            .expect_err("invalid");
        assert!(matches!(err, DomainError::Invalid(_)));
    }

    #[tokio::test]
    async fn 本人の予定を削除すると操作ログ37が記録され他人や不在の予定は404になる() {
        let (deps, store, _) = setup();

        // 他人の予定は NotFound(ログは増えない)
        let err = delete_schedule(&deps, UserId(10), ScheduleId(2)).await.expect_err("not found");
        assert!(matches!(err, DomainError::NotFound));
        assert!(store.lock().expect("lock").logs.is_empty());

        // 本人の予定は削除成功し操作ログ 37 が残る
        let out = delete_schedule(&deps, UserId(10), ScheduleId(1)).await.expect("deleted");
        assert_eq!(out, DeleteScheduleOutcome { schedule_id: ScheduleId(1), deleted: true });

        {
            let logs = &store.lock().expect("lock").logs;
            assert_eq!(logs.len(), 1);
            assert_eq!(logs[0].0, UserId(10));
            assert_eq!(logs[0].1, UserOperation::DeleteSchedule);
            assert_eq!(logs[0].2.as_deref(), Some("schedule_id=1"));
        }

        // 二重削除は NotFound
        let err = delete_schedule(&deps, UserId(10), ScheduleId(1)).await.expect_err("gone");
        assert!(matches!(err, DomainError::NotFound));
    }
}
