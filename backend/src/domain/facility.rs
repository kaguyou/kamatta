//! 施設・建物・階・混雑度状況・施設利用予定のエンティティと DM trait(sd13・sd14・sd37)。
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::domain::error::{DomainError, DomainResult};
use crate::domain::user::UserId;

/// 建物ID(`buildings.building_id`)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct BuildingId(pub i64);

/// 施設ID(`facilities.facility_id`)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct FacilityId(pub i64);

/// 施設利用予定ID(`facility_use_plans.use_plan_id`)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct FacilityUsePlanId(pub i64);

/// 施設種類(`facilities.facility_kind`: マイグレーション 0009・0014)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(i32)]
pub enum FacilityKind {
    /// 1: 利用予定を書く場所(部屋・屋外)
    UsePlanPlace = 1,
    /// 2: 共有施設(混雑度を選ぶ)
    Shared = 2,
}

impl FacilityKind {
    pub fn code(self) -> i32 {
        self as i32
    }
}

impl TryFrom<i32> for FacilityKind {
    type Error = DomainError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::UsePlanPlace),
            2 => Ok(Self::Shared),
            other => {
                Err(DomainError::Internal(format!("facilities.facility_kind が想定外: {other}")))
            }
        }
    }
}

/// 混雑度(`congestion_statuses.level`: マイグレーション 0009)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(i32)]
pub enum CongestionLevel {
    /// 1: 空いている
    Empty = 1,
    /// 2: やや混雑
    Moderate = 2,
    /// 3: 混雑
    Crowded = 3,
}

impl CongestionLevel {
    pub fn code(self) -> i32 {
        self as i32
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Empty => "空いている",
            Self::Moderate => "やや混雑",
            Self::Crowded => "混雑",
        }
    }
}

impl TryFrom<i32> for CongestionLevel {
    type Error = DomainError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::Empty),
            2 => Ok(Self::Moderate),
            3 => Ok(Self::Crowded),
            other => Err(DomainError::Invalid(format!(
                "混雑度は 1(空いている)・2(やや混雑)・3(混雑) のいずれかを指定する: {other}"
            ))),
        }
    }
}

/// 建物(`buildings` 表)。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Building {
    pub building_id: BuildingId,
    pub building_name: String,
    pub map_position: String,
}

/// 施設(`facilities` 表)。屋外施設は `building_id`・`floor_number` が `None`。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Facility {
    pub facility_id: FacilityId,
    pub building_id: Option<BuildingId>,
    pub floor_number: Option<i32>,
    pub facility_name: String,
    pub facility_kind: i32,
}

impl Facility {
    pub fn kind(&self) -> DomainResult<FacilityKind> {
        FacilityKind::try_from(self.facility_kind)
    }
}

/// 1 共有施設の直近 15 分の混雑集計結果。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CongestionSummary {
    pub facility_id: FacilityId,
    /// 集計結果の混雑度(1=空いている・2=やや混雑・3=混雑)。投票が 0 件なら `None`。
    pub current_level: Option<i32>,
    pub current_level_label: Option<String>,
    pub empty_count: i64,
    pub moderate_count: i64,
    pub crowded_count: i64,
    pub total_votes: i64,
    /// 閲覧者本人の直近 15 分以内の選択(管理者画面では `None`)。
    pub my_level: Option<i32>,
}

/// 直近 15 分の投票数から代表的な混雑度を決める(同数時はより混雑側を優先)。
pub fn compute_congestion_level(
    empty_count: i64,
    moderate_count: i64,
    crowded_count: i64,
) -> Option<CongestionLevel> {
    if empty_count + moderate_count + crowded_count == 0 {
        return None;
    }
    if crowded_count >= moderate_count && crowded_count >= empty_count {
        Some(CongestionLevel::Crowded)
    } else if moderate_count >= empty_count {
        Some(CongestionLevel::Moderate)
    } else {
        Some(CongestionLevel::Empty)
    }
}

impl CongestionSummary {
    pub fn from_counts(
        facility_id: FacilityId,
        empty_count: i64,
        moderate_count: i64,
        crowded_count: i64,
        my_level: Option<CongestionLevel>,
    ) -> Self {
        let total_votes = empty_count + moderate_count + crowded_count;
        let current = compute_congestion_level(empty_count, moderate_count, crowded_count);
        Self {
            facility_id,
            current_level: current.map(CongestionLevel::code),
            current_level_label: current.map(|l| l.label().to_string()),
            empty_count,
            moderate_count,
            crowded_count,
            total_votes,
            my_level: my_level.map(CongestionLevel::code),
        }
    }
}

/// 共有施設と現在の混雑状況(sd13・sd37)。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SharedFacilityWithCongestion {
    pub facility_id: FacilityId,
    pub facility_name: String,
    pub floor_number: Option<i32>,
    pub congestion: CongestionSummary,
}

/// sd13-8〜14: 建物の情報(階一覧 + 共有施設一覧と混雑状況)。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildingInfo {
    pub building: Building,
    pub floors: Vec<i32>,
    pub shared_facilities: Vec<SharedFacilityWithCongestion>,
}

/// sd13-30〜32: 学内マップの階/屋外に表示するイベント 1 件。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FloorEventItem {
    pub event_id: i64,
    pub facility_id: FacilityId,
    pub facility_name: String,
    pub event_title: String,
    pub organizer_id: UserId,
    pub organizer_display_name: String,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    /// 1=開催予定, 2=中止
    pub event_status: i32,
    pub is_mine: bool,
}

/// sd13-33〜35・sd14・sd37: 施設利用予定 1 件。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FacilityUsePlanItem {
    pub use_plan_id: FacilityUsePlanId,
    pub facility_id: FacilityId,
    pub facility_name: String,
    pub building_id: Option<BuildingId>,
    pub floor_number: Option<i32>,
    pub author_id: UserId,
    pub author_display_name: Option<String>,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    pub comment: String,
    pub posted_at: DateTime<Utc>,
    pub is_mine: bool,
}

/// sd13-29: 階または屋外のイベント・施設利用予定の一覧。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FloorScheduleResponse {
    pub events: Vec<FloorEventItem>,
    pub use_plans: Vec<FacilityUsePlanItem>,
}

/// 混雑度を集計する窓「直近 15 分」(sd13-12・24、sd37-15・35)。学生のマップと管理画面の両方で使う業務ルール。
pub const CONGESTION_WINDOW_MINUTES: i64 = 15;

/// 利用予定の投稿数を数える窓「直近 1 時間」(sd37-15・35)。
pub const RECENT_USE_PLAN_WINDOW_HOURS: i64 = 1;

/// ひとことの最大文字数(`facility_use_plans.comment VARCHAR(50)`)。
pub const USE_PLAN_COMMENT_MAX_CHARS: usize = 50;

/// sd14: 検証済みの新規施設利用予定。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewFacilityUsePlan {
    pub author_id: UserId,
    pub facility_id: FacilityId,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    pub comment: String,
}

impl NewFacilityUsePlan {
    /// product-specs/施設.md と DB 制約(0006・0011)の不変条件を検証して生成する。
    pub fn new(
        author_id: UserId,
        facility_id: FacilityId,
        starts_at: DateTime<Utc>,
        ends_at: DateTime<Utc>,
        raw_comment: &str,
    ) -> DomainResult<Self> {
        let trimmed = raw_comment.trim();
        if trimmed.is_empty() {
            return Err(DomainError::Invalid("ひとことは必須".to_string()));
        }
        if trimmed.chars().count() > USE_PLAN_COMMENT_MAX_CHARS {
            return Err(DomainError::Invalid(format!(
                "ひとことは {USE_PLAN_COMMENT_MAX_CHARS} 文字以内で入力する"
            )));
        }
        if ends_at <= starts_at {
            return Err(DomainError::Invalid("終了日時は開始日時より後にする".to_string()));
        }
        Ok(Self { author_id, facility_id, starts_at, ends_at, comment: trimmed.to_string() })
    }
}

/// sd37: 管理者画面に表示する混雑状況の個別投稿(直近 15 分以内の未削除行)。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AdminCongestionPostItem {
    pub facility_id: FacilityId,
    pub facility_name: String,
    pub floor_number: Option<i32>,
    pub user_id: UserId,
    pub user_display_name: Option<String>,
    pub level: i32,
    pub level_label: String,
    pub selected_at: DateTime<Utc>,
}

/// sd37-8〜18: 建物の施設状況。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AdminBuildingFacilityStatus {
    pub building: Building,
    pub shared_facilities: Vec<SharedFacilityWithCongestion>,
    pub congestion_posts: Vec<AdminCongestionPostItem>,
    pub use_plans: Vec<FacilityUsePlanItem>,
    pub recent_use_plan_count_1h: i64,
}

/// sd37(屋外): 屋外の施設状況(product-specs/施設.md #85)。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AdminOutdoorFacilityStatus {
    pub facilities: Vec<Facility>,
    pub use_plans: Vec<FacilityUsePlanItem>,
    pub recent_use_plan_count_1h: i64,
}

/// sd37-21〜38: 施設状況の投稿削除後の最新状態。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AdminDeleteFacilityPostOutcome {
    pub deleted_kind: &'static str,
    pub shared_facilities: Vec<SharedFacilityWithCongestion>,
    pub recent_use_plan_count_1h: i64,
}

/// 施設DM(`buildings`・`floors`・`facilities`)。
#[async_trait]
pub trait FacilityRepo: Send + Sync {
    /// sd13-3・sd14-3・sd37-3: 建物と位置を取得する。
    async fn list_buildings(&self) -> DomainResult<Vec<Building>>;

    /// 建物 ID で 1 件取得する。
    async fn find_building(&self, building_id: BuildingId) -> DomainResult<Option<Building>>;

    /// sd13-9・sd14-12: 建物の階一覧を取得する。
    async fn list_floors(&self, building_id: BuildingId) -> DomainResult<Vec<i32>>;

    /// 指定の建物・階が存在するか確認する。
    async fn floor_exists(&self, building_id: BuildingId, floor_number: i32) -> DomainResult<bool>;

    /// sd13-9・sd37-9: 建物の共有施設(`facility_kind = 2`)を取得する。
    async fn list_shared_facilities(&self, building_id: BuildingId) -> DomainResult<Vec<Facility>>;

    /// C14(sd14): 階の部屋施設(`facility_kind = 1`)を取得する。
    async fn list_floor_use_plan_facilities(
        &self,
        building_id: BuildingId,
        floor_number: i32,
    ) -> DomainResult<Vec<Facility>>;

    /// C14(sd14)・C40(sd37): 屋外の施設(`building_id IS NULL`)を取得する。
    async fn list_outdoor_facilities(&self) -> DomainResult<Vec<Facility>>;

    /// 施設 ID で 1 件取得する。
    async fn find_facility(&self, facility_id: FacilityId) -> DomainResult<Option<Facility>>;
}

/// 混雑度状況DM(`congestion_statuses`)。
#[async_trait]
pub trait CongestionStatusRepo: Send + Sync {
    /// sd13-12・24・sd37-12・32: 直近 15 分(`selected_at >= since` かつ未削除)の選択を集計する。
    async fn aggregate_recent(
        &self,
        facility_ids: &[FacilityId],
        viewer_id: Option<UserId>,
        since: DateTime<Utc>,
    ) -> DomainResult<Vec<CongestionSummary>>;

    /// sd13-18〜20・ADR-0012・ADR-0043: なければ INSERT、あれば削除フラグを外して UPDATE する。
    async fn upsert(
        &self,
        facility_id: FacilityId,
        user_id: UserId,
        level: CongestionLevel,
        selected_at: DateTime<Utc>,
    ) -> DomainResult<()>;

    /// sd37-12〜18: 建物の共有施設における直近 15 分以内の未削除の混雑度投稿一覧を取得する。
    async fn list_recent_by_building(
        &self,
        building_id: BuildingId,
        since: DateTime<Utc>,
    ) -> DomainResult<Vec<AdminCongestionPostItem>>;

    /// sd37-23〜25: 混雑度状況の投稿を論理削除する。未削除の行を更新できたら `true`。
    async fn soft_delete(
        &self,
        facility_id: FacilityId,
        user_id: UserId,
        deleted_at: DateTime<Utc>,
    ) -> DomainResult<bool>;
}

/// 施設利用予定DM(`facility_use_plans`)。
#[async_trait]
pub trait FacilityUsePlanRepo: Send + Sync {
    /// sd13-33: その階の施設利用予定(未削除)を取得する。
    async fn list_by_floor(
        &self,
        building_id: BuildingId,
        floor_number: i32,
        viewer_id: UserId,
    ) -> DomainResult<Vec<FacilityUsePlanItem>>;

    /// C13(sd13): 屋外の施設利用予定(未削除)を取得する。
    async fn list_outdoor(&self, viewer_id: UserId) -> DomainResult<Vec<FacilityUsePlanItem>>;

    /// sd14-19〜21: 施設利用予定を登録し、作成された 1 件を返す。
    async fn create(
        &self,
        plan: &NewFacilityUsePlan,
        posted_at: DateTime<Utc>,
    ) -> DomainResult<FacilityUsePlanItem>;

    /// sd37-15: 建物の施設利用予定一覧(未削除、新しい順)を取得する。
    async fn list_by_building(
        &self,
        building_id: BuildingId,
    ) -> DomainResult<Vec<FacilityUsePlanItem>>;

    /// sd37(屋外): 屋外の施設利用予定一覧(未削除、新しい順)を取得する。
    async fn list_outdoor_for_admin(&self) -> DomainResult<Vec<FacilityUsePlanItem>>;

    /// sd37-15・35: 建物内の直近 1 時間(`posted_at >= since` かつ未削除)の投稿数を数える。
    async fn count_recent_by_building(
        &self,
        building_id: BuildingId,
        since: DateTime<Utc>,
    ) -> DomainResult<i64>;

    /// sd37(屋外): 屋外の直近 1 時間(`posted_at >= since` かつ未削除)の投稿数を数える。
    async fn count_recent_outdoor(&self, since: DateTime<Utc>) -> DomainResult<i64>;

    /// 未削除の施設利用予定を ID で 1 件取得する。
    async fn find_active(
        &self,
        use_plan_id: FacilityUsePlanId,
    ) -> DomainResult<Option<FacilityUsePlanItem>>;

    /// sd37-26〜28: 施設利用予定を論理削除する。未削除の行を更新できたら `true`。
    async fn soft_delete(
        &self,
        use_plan_id: FacilityUsePlanId,
        deleted_at: DateTime<Utc>,
    ) -> DomainResult<bool>;
}

/// sd13 が参照するイベントDM の読み取り口(`events` 表)。
#[async_trait]
pub trait FacilityEventRepo: Send + Sync {
    /// sd13-30〜32: その階のイベントを取得する(公開範囲内、学内のみ、中止は開催日当日まで)。
    async fn list_visible_by_floor(
        &self,
        building_id: BuildingId,
        floor_number: i32,
        viewer_id: UserId,
        now: DateTime<Utc>,
    ) -> DomainResult<Vec<FloorEventItem>>;

    /// C13(sd13・施設.md): 屋外のイベントを取得する(公開範囲内、学内のみ、中止は開催日当日まで)。
    async fn list_visible_outdoor(
        &self,
        viewer_id: UserId,
        now: DateTime<Utc>,
    ) -> DomainResult<Vec<FloorEventItem>>;
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn 混雑度集計は最多を選び同数時は混雑側を優先する() {
        assert_eq!(compute_congestion_level(0, 0, 0), None);
        assert_eq!(compute_congestion_level(3, 1, 0), Some(CongestionLevel::Empty));
        assert_eq!(compute_congestion_level(1, 2, 0), Some(CongestionLevel::Moderate));
        assert_eq!(compute_congestion_level(1, 1, 2), Some(CongestionLevel::Crowded));
        // 同数時は混雑側
        assert_eq!(compute_congestion_level(2, 2, 0), Some(CongestionLevel::Moderate));
        assert_eq!(compute_congestion_level(0, 2, 2), Some(CongestionLevel::Crowded));
        assert_eq!(compute_congestion_level(2, 0, 2), Some(CongestionLevel::Crowded));
    }

    #[test]
    fn 施設利用予定の入力検証は空や長すぎるひとことと逆転日時を拒否する() {
        let s = Utc.with_ymd_and_hms(2026, 12, 17, 2, 0, 0).single().expect("valid");
        let e = Utc.with_ymd_and_hms(2026, 12, 17, 4, 0, 0).single().expect("valid");

        assert!(NewFacilityUsePlan::new(UserId(1), FacilityId(10), s, e, "  ").is_err());
        assert!(NewFacilityUsePlan::new(UserId(1), FacilityId(10), s, s, "勉強会").is_err());
        assert!(NewFacilityUsePlan::new(UserId(1), FacilityId(10), e, s, "勉強会").is_err());

        let ok50 = "あ".repeat(50);
        let plan = NewFacilityUsePlan::new(UserId(1), FacilityId(10), s, e, &ok50).expect("50文字");
        assert_eq!(plan.comment.chars().count(), 50);

        let ng51 = "あ".repeat(51);
        assert!(NewFacilityUsePlan::new(UserId(1), FacilityId(10), s, e, &ng51).is_err());
    }

    #[test]
    fn 混雑度コードの変換が仕様と一致する() {
        assert_eq!(CongestionLevel::try_from(1).ok(), Some(CongestionLevel::Empty));
        assert_eq!(CongestionLevel::try_from(2).ok(), Some(CongestionLevel::Moderate));
        assert_eq!(CongestionLevel::try_from(3).ok(), Some(CongestionLevel::Crowded));
        assert!(CongestionLevel::try_from(0).is_err());
        assert!(CongestionLevel::try_from(4).is_err());
    }
}
