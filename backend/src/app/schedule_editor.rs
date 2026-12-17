//! sd12 予定の追加・編集画面ctl(`docs/references/seqdiag/sd12-予定の追加-編集画面.md`・`ctl-user.puml` C12)。
use std::sync::Arc;

use chrono::{DateTime, Utc};

use crate::domain::calendar::{
    ScheduleId, UserScheduleItem, UserScheduleRepo, ValidatedScheduleInput,
};
use crate::domain::clock::Clock;
use crate::domain::error::{DomainError, DomainResult};
use crate::domain::user::UserId;
use crate::domain::user_operation_log::{UserOperation, UserOperationLogRepo};

#[derive(Clone)]
pub struct ScheduleEditorDeps {
    pub schedules: Arc<dyn UserScheduleRepo>,
    pub user_operation_logs: Arc<dyn UserOperationLogRepo>,
    pub clock: Arc<dyn Clock>,
}

/// sd12-15: 予定の登録・更新の入力内容。
#[derive(Debug, Clone)]
pub struct UpsertScheduleCommand {
    pub title: String,
    pub category: i32,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    pub all_day: bool,
    pub place: Option<String>,
    pub memo: Option<String>,
}

/// sd12-2〜5: 編集対象の予定(本人のみ・未削除)を取得する。
pub async fn get_schedule(
    deps: &ScheduleEditorDeps,
    user_id: UserId,
    schedule_id: ScheduleId,
) -> DomainResult<UserScheduleItem> {
    deps.schedules.find_owned(user_id, schedule_id).await?.ok_or(DomainError::NotFound)
}

/// sd12-15〜19・23〜25: 新しい個人予定を登録し、ユーザー操作ログ(種別 35)に記録する。
pub async fn create_schedule(
    deps: &ScheduleEditorDeps,
    user_id: UserId,
    cmd: UpsertScheduleCommand,
) -> DomainResult<UserScheduleItem> {
    // sd12-16: カテゴリ(1〜6)・タイトル・日時・文字数上限を検証する
    let input = ValidatedScheduleInput::new(
        &cmd.title,
        cmd.category,
        cmd.starts_at,
        cmd.ends_at,
        cmd.all_day,
        cmd.place.as_deref(),
        cmd.memo.as_deref(),
    )?;

    // sd12-17〜19: ユーザー予定を登録する
    let created = deps.schedules.create(user_id, &input).await?;

    // sd12-23〜25: 予定の追加をユーザー操作ログに記録する
    let now = deps.clock.now();
    let detail = format!("schedule_id={}", created.schedule_id.0);
    deps.user_operation_logs
        .record(user_id, UserOperation::CreateSchedule, Some(&detail), now)
        .await?;

    Ok(created)
}

/// sd12-15〜16・20〜25: 既存の個人予定を更新し、ユーザー操作ログ(種別 36)に記録する。
pub async fn update_schedule(
    deps: &ScheduleEditorDeps,
    user_id: UserId,
    schedule_id: ScheduleId,
    cmd: UpsertScheduleCommand,
) -> DomainResult<UserScheduleItem> {
    // sd12-16: カテゴリ(1〜6)・タイトル・日時・文字数上限を検証する
    let input = ValidatedScheduleInput::new(
        &cmd.title,
        cmd.category,
        cmd.starts_at,
        cmd.ends_at,
        cmd.all_day,
        cmd.place.as_deref(),
        cmd.memo.as_deref(),
    )?;

    // sd12-20〜22: 本人のユーザー予定を更新する(存在しない・他人の予定は 404)
    let updated =
        deps.schedules.update(user_id, schedule_id, &input).await?.ok_or(DomainError::NotFound)?;

    // sd12-23〜25: 予定の編集をユーザー操作ログに記録する
    let now = deps.clock.now();
    let detail = format!("schedule_id={}", updated.schedule_id.0);
    deps.user_operation_logs
        .record(user_id, UserOperation::UpdateSchedule, Some(&detail), now)
        .await?;

    Ok(updated)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    use async_trait::async_trait;
    use chrono::{TimeDelta, TimeZone};

    use crate::domain::calendar::CalendarPeriod;
    use crate::domain::user_operation_log::UserOperationLogEntry;

    struct FixedClock(DateTime<Utc>);
    impl Clock for FixedClock {
        fn now(&self) -> DateTime<Utc> {
            self.0
        }
    }

    #[derive(Default)]
    struct FakeStore {
        next_id: i64,
        schedules: Vec<UserScheduleItem>,
        logs: Vec<(UserId, UserOperation, Option<String>)>,
    }

    #[derive(Clone)]
    struct FakeRepos(Arc<Mutex<FakeStore>>);

    #[async_trait]
    impl UserScheduleRepo for FakeRepos {
        async fn list_by_period(
            &self,
            _user_id: UserId,
            _period: CalendarPeriod,
        ) -> DomainResult<Vec<UserScheduleItem>> {
            Ok(vec![])
        }

        async fn find_owned(
            &self,
            user_id: UserId,
            schedule_id: ScheduleId,
        ) -> DomainResult<Option<UserScheduleItem>> {
            let s = self.0.lock().expect("lock");
            Ok(s.schedules
                .iter()
                .find(|item| item.user_id == user_id && item.schedule_id == schedule_id)
                .cloned())
        }

        async fn create(
            &self,
            user_id: UserId,
            input: &ValidatedScheduleInput,
        ) -> DomainResult<UserScheduleItem> {
            let mut s = self.0.lock().expect("lock");
            s.next_id += 1;
            let item = UserScheduleItem {
                schedule_id: ScheduleId(s.next_id),
                user_id,
                title: input.title.clone(),
                category: input.category.code(),
                category_label: input.category.label().to_string(),
                starts_at: input.starts_at,
                ends_at: input.ends_at,
                all_day: input.all_day,
                place: input.place.clone(),
                memo: input.memo.clone(),
            };
            s.schedules.push(item.clone());
            Ok(item)
        }

        async fn update(
            &self,
            user_id: UserId,
            schedule_id: ScheduleId,
            input: &ValidatedScheduleInput,
        ) -> DomainResult<Option<UserScheduleItem>> {
            let mut s = self.0.lock().expect("lock");
            let Some(item) = s
                .schedules
                .iter_mut()
                .find(|item| item.user_id == user_id && item.schedule_id == schedule_id)
            else {
                return Ok(None);
            };
            item.title = input.title.clone();
            item.category = input.category.code();
            item.category_label = input.category.label().to_string();
            item.starts_at = input.starts_at;
            item.ends_at = input.ends_at;
            item.all_day = input.all_day;
            item.place = input.place.clone();
            item.memo = input.memo.clone();
            Ok(Some(item.clone()))
        }

        async fn delete(&self, _user_id: UserId, _schedule_id: ScheduleId) -> DomainResult<bool> {
            Ok(false)
        }
    }

    #[async_trait]
    impl UserOperationLogRepo for FakeRepos {
        async fn record(
            &self,
            user_id: UserId,
            operation: UserOperation,
            detail: Option<&str>,
            _logged_at: DateTime<Utc>,
        ) -> DomainResult<()> {
            self.0.lock().expect("lock").logs.push((user_id, operation, detail.map(String::from)));
            Ok(())
        }

        async fn list_recent(
            &self,
            _limit: i64,
            _offset: i64,
        ) -> DomainResult<Vec<UserOperationLogEntry>> {
            Ok(vec![])
        }
    }

    fn setup() -> (ScheduleEditorDeps, Arc<Mutex<FakeStore>>, DateTime<Utc>) {
        let now = Utc.with_ymd_and_hms(2026, 12, 17, 1, 0, 0).single().expect("valid");
        let store = Arc::new(Mutex::new(FakeStore::default()));
        let repos = FakeRepos(store.clone());
        let deps = ScheduleEditorDeps {
            schedules: Arc::new(repos.clone()),
            user_operation_logs: Arc::new(repos),
            clock: Arc::new(FixedClock(now)),
        };
        (deps, store, now)
    }

    #[tokio::test]
    async fn 予定を追加し取得し更新でき各操作ログ35と36が記録される() {
        let (deps, store, now) = setup();

        // 追加(sd12-17〜19, 23〜25)
        let created = create_schedule(
            &deps,
            UserId(7),
            UpsertScheduleCommand {
                title: "  経済学入門 休講  ".into(),
                category: 1,
                starts_at: now + TimeDelta::hours(1),
                ends_at: now + TimeDelta::hours(2),
                all_day: false,
                place: Some("3号館 201".into()),
                memo: Some("教科書 4 章".into()),
            },
        )
        .await
        .expect("created");
        assert_eq!(created.schedule_id, ScheduleId(1));
        assert_eq!(created.title, "経済学入門 休講");
        assert_eq!(created.category, 1);
        assert_eq!(created.category_label, "授業");

        // 取得(本人のみ可、他人は 404)
        let fetched = get_schedule(&deps, UserId(7), ScheduleId(1)).await.expect("fetched");
        assert_eq!(fetched, created);
        assert!(matches!(
            get_schedule(&deps, UserId(8), ScheduleId(1)).await.expect_err("other"),
            DomainError::NotFound
        ));

        // 更新(終日に変更・開始 == 終了を許可)
        let updated = update_schedule(
            &deps,
            UserId(7),
            ScheduleId(1),
            UpsertScheduleCommand {
                title: "レポート締切".into(),
                category: 2,
                starts_at: now,
                ends_at: now,
                all_day: true,
                place: Some("  ".into()),
                memo: None,
            },
        )
        .await
        .expect("updated");
        assert_eq!(updated.title, "レポート締切");
        assert_eq!(updated.category, 2);
        assert!(updated.all_day);
        assert_eq!(updated.place, None);

        // 操作ログ確認(35 追加、36 編集)
        let logs = &store.lock().expect("lock").logs;
        assert_eq!(logs.len(), 2);
        assert_eq!(
            logs[0],
            (UserId(7), UserOperation::CreateSchedule, Some("schedule_id=1".into()))
        );
        assert_eq!(
            logs[1],
            (UserId(7), UserOperation::UpdateSchedule, Some("schedule_id=1".into()))
        );
    }

    #[tokio::test]
    async fn 不正な入力や他人の予定更新は拒否し操作ログを書かない() {
        let (deps, store, now) = setup();
        let s = now + TimeDelta::hours(1);
        let e = now + TimeDelta::hours(2);

        // タイトル空
        let err = create_schedule(
            &deps,
            UserId(7),
            UpsertScheduleCommand {
                title: " ".into(),
                category: 6,
                starts_at: s,
                ends_at: e,
                all_day: false,
                place: None,
                memo: None,
            },
        )
        .await
        .expect_err("empty title");
        assert!(matches!(err, DomainError::Invalid(_)));

        // カテゴリ範囲外
        let err = create_schedule(
            &deps,
            UserId(7),
            UpsertScheduleCommand {
                title: "バイト".into(),
                category: 9,
                starts_at: s,
                ends_at: e,
                all_day: false,
                place: None,
                memo: None,
            },
        )
        .await
        .expect_err("bad category");
        assert!(matches!(err, DomainError::Invalid(_)));

        // 終日でないのに開始 == 終了
        let err = create_schedule(
            &deps,
            UserId(7),
            UpsertScheduleCommand {
                title: "バイト".into(),
                category: 4,
                starts_at: s,
                ends_at: s,
                all_day: false,
                place: None,
                memo: None,
            },
        )
        .await
        .expect_err("same time");
        assert!(matches!(err, DomainError::Invalid(_)));

        // 存在しない予定の更新は 404
        let err = update_schedule(
            &deps,
            UserId(7),
            ScheduleId(999),
            UpsertScheduleCommand {
                title: "バイト".into(),
                category: 4,
                starts_at: s,
                ends_at: e,
                all_day: false,
                place: None,
                memo: None,
            },
        )
        .await
        .expect_err("not found");
        assert!(matches!(err, DomainError::NotFound));

        assert!(store.lock().expect("lock").logs.is_empty());
    }
}
