//! カレンダーのユーザー予定エンティティと DM trait(sd11・sd12)。
//! 仕様: `docs/product-specs/予定.md`・`docs/product-specs/イベント.md`・`docs/product-specs/アカウントと設定.md`・ADR-0029。
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::domain::error::{DomainError, DomainResult};
use crate::domain::facility::FacilityId;
use crate::domain::user::UserId;

/// 予定ID(`user_schedules.schedule_id`)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ScheduleId(pub i64);

/// タイトルの最大文字数(`user_schedules.schedule_title VARCHAR(255)`)。
pub const SCHEDULE_TITLE_MAX_CHARS: usize = 255;

/// 場所の最大文字数(`user_schedules.schedule_place VARCHAR(255)`)。
pub const SCHEDULE_PLACE_MAX_CHARS: usize = 255;

/// メモの最大文字数(`user_schedules.memo VARCHAR(200)`)。
pub const SCHEDULE_MEMO_MAX_CHARS: usize = 200;

/// 予定カテゴリ(固定の 6 つ: ADR-0029・`docs/product-specs/予定.md`・マイグレーション 0001)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(i32)]
pub enum ScheduleCategory {
    /// 1: 授業
    Class = 1,
    /// 2: 課題・試験
    Assignment = 2,
    /// 3: イベント
    Event = 3,
    /// 4: バイト
    PartTime = 4,
    /// 5: プライベート
    Private = 5,
    /// 6: その他(追加時の初期値)
    Other = 6,
}

impl ScheduleCategory {
    pub fn code(self) -> i32 {
        self as i32
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Class => "授業",
            Self::Assignment => "課題・試験",
            Self::Event => "イベント",
            Self::PartTime => "バイト",
            Self::Private => "プライベート",
            Self::Other => "その他",
        }
    }
}

impl TryFrom<i32> for ScheduleCategory {
    type Error = DomainError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::Class),
            2 => Ok(Self::Assignment),
            3 => Ok(Self::Event),
            4 => Ok(Self::PartTime),
            5 => Ok(Self::Private),
            6 => Ok(Self::Other),
            other => {
                Err(DomainError::Invalid(format!("カテゴリは 1〜6 のいずれかを指定する: {other}")))
            }
        }
    }
}

/// カレンダーの表示期間(`[from, to)`)。`to > from` を満たす。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CalendarPeriod {
    pub from: DateTime<Utc>,
    pub to: DateTime<Utc>,
}

impl CalendarPeriod {
    pub fn new(from: DateTime<Utc>, to: DateTime<Utc>) -> DomainResult<Self> {
        if to <= from {
            return Err(DomainError::Invalid("期間の終了は開始より後にする".to_string()));
        }
        Ok(Self { from, to })
    }
}

/// sd12: 検証済みのユーザー予定の登録・更新内容。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedScheduleInput {
    pub title: String,
    pub category: ScheduleCategory,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    pub all_day: bool,
    pub place: Option<String>,
    pub memo: Option<String>,
}

impl ValidatedScheduleInput {
    /// `docs/product-specs/予定.md` と DB 制約(0001・0011)の不変条件を検証して生成する。
    pub fn new(
        raw_title: &str,
        raw_category: i32,
        starts_at: DateTime<Utc>,
        ends_at: DateTime<Utc>,
        all_day: bool,
        raw_place: Option<&str>,
        raw_memo: Option<&str>,
    ) -> DomainResult<Self> {
        // sd12-16: カテゴリが 6 つのどれかか確認する
        let category = ScheduleCategory::try_from(raw_category)?;

        let title = raw_title.trim();
        if title.is_empty() {
            return Err(DomainError::Invalid("タイトルは必須".to_string()));
        }
        if title.chars().count() > SCHEDULE_TITLE_MAX_CHARS {
            return Err(DomainError::Invalid(format!(
                "タイトルは {SCHEDULE_TITLE_MAX_CHARS} 文字以内で入力する"
            )));
        }

        // 終了は開始より後(終日予定は 1 日だけなら同じ日時を許可: product-specs/予定.md・0011)
        if all_day {
            if ends_at < starts_at {
                return Err(DomainError::Invalid("終了日は開始日以降にする".to_string()));
            }
        } else if ends_at <= starts_at {
            return Err(DomainError::Invalid("終了日時は開始日時より後にする".to_string()));
        }

        let place = normalize_optional_text(raw_place, SCHEDULE_PLACE_MAX_CHARS, "場所")?;
        let memo = normalize_optional_text(raw_memo, SCHEDULE_MEMO_MAX_CHARS, "メモ")?;

        Ok(Self { title: title.to_string(), category, starts_at, ends_at, all_day, place, memo })
    }
}

fn normalize_optional_text(
    raw: Option<&str>,
    max_chars: usize,
    field_name: &str,
) -> DomainResult<Option<String>> {
    let Some(s) = raw else {
        return Ok(None);
    };
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if trimmed.chars().count() > max_chars {
        return Err(DomainError::Invalid(format!("{field_name}は {max_chars} 文字以内で入力する")));
    }
    Ok(Some(trimmed.to_string()))
}

/// ユーザー予定 1 件(`user_schedules` 表)。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UserScheduleItem {
    pub schedule_id: ScheduleId,
    pub user_id: UserId,
    pub title: String,
    pub category: i32,
    pub category_label: String,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    pub all_day: bool,
    pub place: Option<String>,
    pub memo: Option<String>,
}

/// sd11: カレンダーに表示するイベント 1 件(`events` 表の読み取り結果)。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CalendarEventItem {
    pub event_id: i64,
    pub event_title: String,
    pub organizer_id: UserId,
    pub organizer_display_name: String,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    /// 開催形式: 1=学内, 2=学外, 3=オンライン
    pub venue_type: i32,
    pub facility_id: Option<FacilityId>,
    /// 表示用の場所(学内なら施設名、学外・オンラインなら入力された場所)
    pub place: String,
    /// イベント状態: 1=開催予定, 2=中止
    pub event_status: i32,
    pub cancel_reason: Option<String>,
    /// 閲覧者が参加中(`participation_status = 1` かつ未削除)かどうか
    pub is_participating: bool,
    pub is_mine: bool,
}

/// sd11-2〜12: 個人カレンダーの予定・参加イベント一覧。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PersonalCalendarResponse {
    pub schedules: Vec<UserScheduleItem>,
    pub events: Vec<CalendarEventItem>,
}

/// sd11-14〜18: 全体カレンダーのイベント一覧。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AllCalendarResponse {
    pub events: Vec<CalendarEventItem>,
}

/// sd11-43〜49: 予定削除の結果。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DeleteScheduleOutcome {
    pub schedule_id: ScheduleId,
    pub deleted: bool,
}

/// ユーザー予定DM(`user_schedules`、`dm.puml` D24)。
#[async_trait]
pub trait UserScheduleRepo: Send + Sync {
    /// sd11-3〜5・24〜26: 本人が追加した指定期間内のユーザー予定(未削除)を取得する。
    async fn list_by_period(
        &self,
        user_id: UserId,
        period: CalendarPeriod,
    ) -> DomainResult<Vec<UserScheduleItem>>;

    /// sd12-3〜5: 本人のユーザー予定(未削除)を 1 件取得する。
    async fn find_owned(
        &self,
        user_id: UserId,
        schedule_id: ScheduleId,
    ) -> DomainResult<Option<UserScheduleItem>>;

    /// sd12-17〜19・23〜25: ユーザー予定を新規登録し、予定の追加(種別 35)のユーザー操作ログも書く。
    /// 図では「ユーザー予定DM: ユーザー予定を登録する」と「ユーザー操作ログDM: 予定の追加・編集を記録する」に
    /// 分かれるが、1 つのトランザクションで行う(ADR-0086 の形 1)。ログが書けなければ予定も残さない。
    async fn create(
        &self,
        user_id: UserId,
        input: &ValidatedScheduleInput,
        now: DateTime<Utc>,
    ) -> DomainResult<UserScheduleItem>;

    /// sd12-20〜25: 本人のユーザー予定(未削除)を更新し、予定の編集(種別 36)のユーザー操作ログも書く。
    /// 図では「ユーザー予定DM: ユーザー予定を更新する」と「ユーザー操作ログDM: 予定の追加・編集を記録する」。
    /// 1 つのトランザクションで行う(ADR-0086 の形 1)。対象が無ければ何も書かず `Ok(None)`。
    async fn update(
        &self,
        user_id: UserId,
        schedule_id: ScheduleId,
        input: &ValidatedScheduleInput,
        now: DateTime<Utc>,
    ) -> DomainResult<Option<UserScheduleItem>>;

    /// sd11-44〜48: 本人のユーザー予定(未削除)を削除(`DELETE`)し、予定の削除(種別 37)のユーザー操作ログも書く。
    /// 図では「ユーザー予定DM: ユーザー予定を削除する」と「ユーザー操作ログDM: 予定の削除を記録する」。
    /// 1 つのトランザクションで行う(ADR-0086 の形 1)。削除できたら `true`、対象が無ければ何も書かず `false`。
    async fn delete(
        &self,
        user_id: UserId,
        schedule_id: ScheduleId,
        now: DateTime<Utc>,
    ) -> DomainResult<bool>;
}

/// 予定のユーザー操作ログ(種別 35〜37)の `operation_detail`(`docs/design-docs/user-operation-types.md`)。
pub fn schedule_log_detail(schedule_id: ScheduleId) -> String {
    format!("schedule_id={}", schedule_id.0)
}

/// sd11 が参照するイベント・イベント参加の読み取り専用 DM(`events`・`event_participations`)。
/// `dm.puml` の D20(イベントDM)・D21(イベント参加DM)の読み取り口に当たる。
/// イベントのスライスで `EventRepo` が実装されたらそちらに統合する(#152)。
#[async_trait]
pub trait CalendarEventRepo: Send + Sync {
    /// sd11-6〜8: 閲覧者が参加しているイベントID一覧(`participation_status = 1` かつ未削除)を取得する。
    async fn list_participating_event_ids(&self, user_id: UserId) -> DomainResult<Vec<i64>>;

    /// sd11-9〜11: 指定イベントID一覧のうち、期間内・公開範囲内・未削除で、中止は開催日(JST)当日までのイベントを取得する。
    async fn list_visible_by_ids_in_period(
        &self,
        event_ids: &[i64],
        viewer_id: UserId,
        period: CalendarPeriod,
        now: DateTime<Utc>,
    ) -> DomainResult<Vec<CalendarEventItem>>;

    /// sd11-15〜17・27〜29: 期間内・公開範囲内・未削除で、中止は開催日(JST)当日までの全イベントを取得する。
    async fn list_visible_in_period(
        &self,
        viewer_id: UserId,
        period: CalendarPeriod,
        now: DateTime<Utc>,
    ) -> DomainResult<Vec<CalendarEventItem>>;
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn カテゴリ番号の変換が固定6種と一致する() {
        assert_eq!(ScheduleCategory::try_from(1).ok(), Some(ScheduleCategory::Class));
        assert_eq!(ScheduleCategory::try_from(2).ok(), Some(ScheduleCategory::Assignment));
        assert_eq!(ScheduleCategory::try_from(3).ok(), Some(ScheduleCategory::Event));
        assert_eq!(ScheduleCategory::try_from(4).ok(), Some(ScheduleCategory::PartTime));
        assert_eq!(ScheduleCategory::try_from(5).ok(), Some(ScheduleCategory::Private));
        assert_eq!(ScheduleCategory::try_from(6).ok(), Some(ScheduleCategory::Other));
        assert_eq!(ScheduleCategory::Class.label(), "授業");
        assert_eq!(ScheduleCategory::Assignment.label(), "課題・試験");
        assert_eq!(ScheduleCategory::Event.label(), "イベント");
        assert_eq!(ScheduleCategory::PartTime.label(), "バイト");
        assert_eq!(ScheduleCategory::Private.label(), "プライベート");
        assert_eq!(ScheduleCategory::Other.label(), "その他");
        assert!(ScheduleCategory::try_from(0).is_err());
        assert!(ScheduleCategory::try_from(7).is_err());
    }

    #[test]
    fn 期間の検証は終了が開始以前なら拒否する() {
        let s = Utc.with_ymd_and_hms(2026, 12, 1, 0, 0, 0).single().expect("valid");
        let e = Utc.with_ymd_and_hms(2026, 12, 31, 0, 0, 0).single().expect("valid");
        assert!(CalendarPeriod::new(s, e).is_ok());
        assert!(CalendarPeriod::new(s, s).is_err());
        assert!(CalendarPeriod::new(e, s).is_err());
    }

    #[test]
    fn 予定の入力検証はタイトルと日時と文字数上限を確かめる() {
        let s = Utc.with_ymd_and_hms(2026, 12, 17, 1, 0, 0).single().expect("valid");
        let e = Utc.with_ymd_and_hms(2026, 12, 17, 2, 0, 0).single().expect("valid");

        // 正常(前後空白のトリム・空の場所/メモは None)
        let ok = ValidatedScheduleInput::new(
            "  レポート提出  ",
            2,
            s,
            e,
            false,
            Some("  "),
            Some("  第4章  "),
        )
        .expect("valid");
        assert_eq!(ok.title, "レポート提出");
        assert_eq!(ok.category, ScheduleCategory::Assignment);
        assert_eq!(ok.place, None);
        assert_eq!(ok.memo.as_deref(), Some("第4章"));

        // 終日予定は開始 == 終了を許可(1 日だけの終日予定)
        let all_day_one =
            ValidatedScheduleInput::new("文化祭準備", 3, s, s, true, None, None).expect("all_day");
        assert!(all_day_one.all_day);

        // 終日予定でも終了 < 開始は拒否
        assert!(ValidatedScheduleInput::new("文化祭準備", 3, e, s, true, None, None).is_err());

        // 終日でない予定は終了 == 開始・終了 < 開始を拒否
        assert!(ValidatedScheduleInput::new("ゼミ", 1, s, s, false, None, None).is_err());
        assert!(ValidatedScheduleInput::new("ゼミ", 1, e, s, false, None, None).is_err());

        // タイトル空・不正カテゴリ
        assert!(ValidatedScheduleInput::new("   ", 6, s, e, false, None, None).is_err());
        assert!(ValidatedScheduleInput::new("ゼミ", 0, s, e, false, None, None).is_err());
        assert!(ValidatedScheduleInput::new("ゼミ", 7, s, e, false, None, None).is_err());

        // 文字数上限(コードポイント単位)
        let title255 = "あ".repeat(255);
        assert!(ValidatedScheduleInput::new(&title255, 6, s, e, false, None, None).is_ok());
        let title256 = "あ".repeat(256);
        assert!(ValidatedScheduleInput::new(&title256, 6, s, e, false, None, None).is_err());

        let place255 = "館".repeat(255);
        assert!(ValidatedScheduleInput::new("ゼミ", 1, s, e, false, Some(&place255), None).is_ok());
        let place256 = "館".repeat(256);
        assert!(
            ValidatedScheduleInput::new("ゼミ", 1, s, e, false, Some(&place256), None).is_err()
        );

        let memo200 = "😀".repeat(200);
        assert!(ValidatedScheduleInput::new("ゼミ", 1, s, e, false, None, Some(&memo200)).is_ok());
        let memo201 = "😀".repeat(201);
        assert!(ValidatedScheduleInput::new("ゼミ", 1, s, e, false, None, Some(&memo201)).is_err());
    }
}
