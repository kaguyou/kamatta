//! 検索(sd15)のドメイン型・純粋な計算・DM の trait。
//! - 検索履歴(ADR-0044・product-specs/検索.md)
//! - 次の予定の選定(product-specs/検索.md)
//! - 文字列一致のエスケープ(ADR-0091)
use std::collections::{HashMap, HashSet};

use async_trait::async_trait;
use chrono::{DateTime, FixedOffset, NaiveDate, TimeZone, Utc};
use serde::{Deserialize, Serialize};

use crate::domain::error::{DomainError, DomainResult};
use crate::domain::facility::{BuildingId, CongestionSummary, FacilityId};
use crate::domain::post::{PostFilter, PostItem, PostViewer, PostVisibility, StoredPostItem};
use crate::domain::user::{UserId, UserType};

/// 検索キーワードの最大文字数(`search_histories.keyword VARCHAR(255)`)。
pub const MAX_SEARCH_KEYWORD_CHARS: usize = 255;
/// 最近の検索履歴の既定取得件数(sd15-3)。
pub const RECENT_SEARCH_LIMIT: i64 = 10;
/// 話題のキーワード集計対象期間(直近 7 日間)。
pub const TRENDING_WINDOW_DAYS: i64 = 7;
/// 話題のキーワード集計で走査する直近の公開範囲内投稿件数上限。
pub const TRENDING_POST_SCAN_LIMIT: i64 = 200;
/// 話題のキーワードの表示上限件数。
pub const TRENDING_KEYWORD_LIMIT: usize = 5;
/// 検索結果の既定取得件数。
pub const DEFAULT_SEARCH_LIMIT: i64 = 20;
/// 検索結果の最大取得件数。
pub const MAX_SEARCH_LIMIT: i64 = 100;
/// 施設検索の一致上限件数。
pub const FACILITY_SEARCH_LIMIT: i64 = 10;

const JST_OFFSET_SECS: i32 = 9 * 3600;

/// 日本時間(UTC+9)のオフセット。
pub fn jst_offset() -> FixedOffset {
    FixedOffset::east_opt(JST_OFFSET_SECS).expect("JST +09:00 is valid")
}

/// 日本時間(JST)における指定時刻の当日 00:00:00〜翌日 00:00:00 を UTC で返す。
pub fn jst_day_bounds_utc(now: DateTime<Utc>) -> (DateTime<Utc>, DateTime<Utc>) {
    let jst = jst_offset();
    let today = now.with_timezone(&jst).date_naive();
    let start_jst = jst
        .from_local_datetime(&today.and_hms_opt(0, 0, 0).expect("00:00:00 is valid"))
        .single()
        .expect("fixed offset is unambiguous");
    let start_utc = start_jst.with_timezone(&Utc);
    let end_utc = start_utc + chrono::Duration::days(1);
    (start_utc, end_utc)
}

/// product-specs/検索.md: 前後の半角スペースと全角スペース(`U+3000`)を取り除く。
/// 空になった場合は検索も履歴保存もしない(`DomainError::Invalid`)。
/// 大文字・小文字や全角・半角はそろえない。
pub fn normalize_search_keyword(raw: &str) -> DomainResult<String> {
    let trimmed = raw.trim_matches([' ', '\u{3000}']);
    if trimmed.is_empty() || trimmed.trim().is_empty() {
        return Err(DomainError::Invalid("検索キーワードを入力してください".into()));
    }
    if trimmed.chars().any(char::is_control) {
        return Err(DomainError::Invalid("検索キーワードに制御文字は使えない".into()));
    }
    if trimmed.chars().count() > MAX_SEARCH_KEYWORD_CHARS {
        return Err(DomainError::Invalid(format!(
            "検索キーワードは {MAX_SEARCH_KEYWORD_CHARS} 文字以内で入力してください"
        )));
    }
    Ok(trimmed.to_string())
}

/// ADR-0091: PostgreSQL の `ILIKE ... ESCAPE '\'` 用の部分一致パターンを作る。
/// キーワード中の `\`・`%`・`_` をエスケープしてリテラル一致させる。
pub fn escape_like_pattern(keyword: &str) -> String {
    let mut out = String::with_capacity(keyword.len() + 2);
    out.push('%');
    for ch in keyword.chars() {
        match ch {
            '\\' | '%' | '_' => {
                out.push('\\');
                out.push(ch);
            }
            other => out.push(other),
        }
    }
    out.push('%');
    out
}

/// sd15-32〜33: 検索結果画面のタブ。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SearchTab {
    Popular,
    Latest,
    Users,
    Events,
}

impl SearchTab {
    pub fn parse(raw: Option<&str>) -> DomainResult<Self> {
        match raw.map(str::trim).filter(|s| !s.is_empty()) {
            None | Some("popular") => Ok(Self::Popular),
            Some("latest") => Ok(Self::Latest),
            Some("users") => Ok(Self::Users),
            Some("events") => Ok(Self::Events),
            Some(other) => Err(DomainError::Invalid(format!(
                "tab は popular・latest・users・events のいずれかを指定する: {other}"
            ))),
        }
    }
}

/// 投稿検索の並び順(sd15-17・34)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchPostSort {
    Popular,
    Latest,
}

/// sd15-6〜8: 学内で話題のキーワード 1 件。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrendingKeyword {
    pub keyword: String,
    pub post_count: i64,
}

/// sd15-6〜8: 公開範囲内の直近投稿群(本文・場所)から話題のキーワードを集計する。
/// 1 件の投稿に同じ語が複数回出ても 1 件として数え、出現投稿数降順・辞書順で上位を返す。
pub fn aggregate_trending_keywords(
    post_texts: &[(String, Option<String>)],
    limit: usize,
) -> Vec<TrendingKeyword> {
    if limit == 0 || post_texts.is_empty() {
        return Vec::new();
    }
    let mut counts: HashMap<String, i64> = HashMap::new();
    for (body, place) in post_texts {
        let mut seen_in_post: HashSet<String> = HashSet::new();
        for token in extract_candidate_tokens(body) {
            seen_in_post.insert(token);
        }
        if let Some(p) = place.as_deref() {
            let trimmed = p.trim_matches([' ', '\u{3000}']);
            let len = trimmed.chars().count();
            if (2..=30).contains(&len) {
                seen_in_post.insert(trimmed.to_string());
            }
        }
        for tok in seen_in_post {
            *counts.entry(tok).or_insert(0) += 1;
        }
    }
    let mut items: Vec<TrendingKeyword> = counts
        .into_iter()
        .map(|(keyword, post_count)| TrendingKeyword { keyword, post_count })
        .collect();
    items.sort_by(|a, b| b.post_count.cmp(&a.post_count).then_with(|| a.keyword.cmp(&b.keyword)));
    items.truncate(limit);
    items
}

fn extract_candidate_tokens(text: &str) -> Vec<String> {
    text.split(|c: char| {
        c.is_whitespace()
            || matches!(
                c,
                '、' | '。'
                    | ','
                    | '.'
                    | '!'
                    | '?'
                    | '！'
                    | '？'
                    | '('
                    | ')'
                    | '（'
                    | '）'
                    | '「'
                    | '」'
                    | '『'
                    | '』'
                    | '['
                    | ']'
                    | '【'
                    | '】'
                    | '・'
                    | '/'
                    | ':'
                    | '：'
                    | ';'
                    | '；'
            )
    })
    .filter_map(|raw| {
        let stripped = raw.trim_start_matches(['#', '＃']).trim();
        let len = stripped.chars().count();
        if (2..=30).contains(&len) { Some(stripped.to_string()) } else { None }
    })
    .collect()
}

/// 次の予定の種別(product-specs/検索.md)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NextScheduleKind {
    UserSchedule,
    Event,
}

/// 次の予定の候補(DM から取得し、純粋関数 `pick_next_schedule` で 1 件を選ぶ)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NextScheduleCandidate {
    pub kind: NextScheduleKind,
    pub id: i64,
    pub title: String,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    pub all_day: bool,
    pub category: Option<i32>,
    pub place: Option<String>,
}

/// sd15 / product-specs/検索.md: 検索前画面に表示する「次の予定」1 件。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NextScheduleItem {
    pub kind: NextScheduleKind,
    pub id: i64,
    pub title: String,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    pub all_day: bool,
    pub category: Option<i32>,
    pub place: Option<String>,
}

/// product-specs/検索.md のルールに従い、まだ始まっていない予定のうち最も早い 1 件を選ぶ。
/// - 終日の予定は、JST の開始日が終わるまで「まだ始まっていない」とみなす
/// - 時刻のある予定は、`starts_at > now` のみ対象
/// - 同じ JST の日付なら、時刻のある予定(`all_day = false`)を終日の予定(`all_day = true`)より先にする
pub fn pick_next_schedule(
    candidates: Vec<NextScheduleCandidate>,
    now: DateTime<Utc>,
) -> Option<NextScheduleItem> {
    let jst = jst_offset();
    let now_jst_date: NaiveDate = now.with_timezone(&jst).date_naive();

    let mut eligible: Vec<(NaiveDate, bool, DateTime<Utc>, u8, i64, NextScheduleCandidate)> =
        candidates
            .into_iter()
            .filter_map(|c| {
                let start_jst_date = c.starts_at.with_timezone(&jst).date_naive();
                let upcoming =
                    if c.all_day { start_jst_date >= now_jst_date } else { c.starts_at > now };
                if !upcoming {
                    return None;
                }
                let kind_rank = match c.kind {
                    NextScheduleKind::UserSchedule => 0u8,
                    NextScheduleKind::Event => 1u8,
                };
                Some((start_jst_date, c.all_day, c.starts_at, kind_rank, c.id, c))
            })
            .collect();

    eligible.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then_with(|| a.1.cmp(&b.1))
            .then_with(|| a.2.cmp(&b.2))
            .then_with(|| a.3.cmp(&b.3))
            .then_with(|| a.4.cmp(&b.4))
    });

    eligible.into_iter().next().map(|(_, _, _, _, _, c)| NextScheduleItem {
        kind: c.kind,
        id: c.id,
        title: c.title,
        starts_at: c.starts_at,
        ends_at: c.ends_at,
        all_day: c.all_day,
        category: c.category,
        place: c.place,
    })
}

/// sd15-2〜15: 検索前に表示する情報。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SearchDiscoverOutcome {
    pub recent_keywords: Vec<String>,
    pub trending: Vec<TrendingKeyword>,
    pub next_schedule: Option<NextScheduleItem>,
}

/// sd15-21〜26・30: キーワードに一致した施設と現在の混雑状況。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SearchFacilityItem {
    pub facility_id: FacilityId,
    pub facility_name: String,
    pub facility_kind: i32,
    pub building_id: Option<BuildingId>,
    pub building_name: Option<String>,
    pub floor_number: Option<i32>,
    pub congestion: Option<CongestionSummary>,
    pub today_event_count: i64,
}

/// sd15-37〜39: キーワードに一致したユーザー(退会済みを除く。利用停止中の扱いはタイムラインと同じく隠さない: #149)。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SearchUserItem {
    pub user_id: UserId,
    pub display_name: String,
    pub user_type: UserType,
    pub college: Option<String>,
    pub department_name: Option<String>,
    pub grade: Option<i32>,
    pub bio: Option<String>,
    pub icon_url: Option<String>,
}

/// sd15: キーワードに一致した公開範囲内のイベント(削除済み・退会済み主催者を除く)。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SearchEventItem {
    pub event_id: i64,
    pub event_title: String,
    pub organizer_id: UserId,
    pub organizer_display_name: String,
    pub cover_image_url: Option<String>,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    /// 1=学内, 2=学外, 3=オンライン
    pub venue_type: i32,
    pub facility_name: Option<String>,
    pub event_place: Option<String>,
    /// 1=開催予定, 2=中止
    pub event_status: i32,
    pub visibility: PostVisibility,
}

/// sd15-17〜40: 検索結果応答。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SearchOutcome {
    pub keyword: String,
    pub tab: SearchTab,
    pub facilities: Vec<SearchFacilityItem>,
    pub posts: Vec<PostItem>,
    pub users: Vec<SearchUserItem>,
    pub events: Vec<SearchEventItem>,
}

/// sd15 検索履歴DM(`search_histories`)。
#[async_trait]
pub trait SearchHistoryRepo: Send + Sync {
    /// sd15-3〜5: 最近の検索キーワードを新しい順に取得する。
    async fn list_recent(&self, user_id: UserId, limit: i64) -> DomainResult<Vec<String>>;

    /// sd15-18〜20: 検索キーワードを登録する(同じ言葉なら検索日時だけを上書き: ADR-0044)。
    async fn upsert(
        &self,
        user_id: UserId,
        keyword: &str,
        searched_at: DateTime<Utc>,
    ) -> DomainResult<()>;
}

/// sd15 の投稿検索・話題集計 DM(`posts`。公開範囲・削除・下書きの絞り込みはタイムラインと同じ)。
#[async_trait]
pub trait SearchPostQueryRepo: Send + Sync {
    /// 閲覧者の公開範囲判定に必要な最小情報(区分・所属学科)を取得する。
    async fn find_viewer(&self, user_id: UserId) -> DomainResult<Option<PostViewer>>;

    /// sd15-6〜8: 閲覧者の公開範囲内にある直近の公開投稿の本文・場所を取得する。
    async fn list_recent_visible_post_texts(
        &self,
        viewer: &PostViewer,
        since: DateTime<Utc>,
        limit: i64,
    ) -> DomainResult<Vec<(String, Option<String>)>>;

    /// sd15-27〜29・34〜36: 閲覧者の公開範囲内の投稿を検索する(削除・下書き・退会済み投稿者を除く。タイムラインと同じ)。
    async fn search_visible_posts(
        &self,
        viewer: &PostViewer,
        keyword: &str,
        sort: SearchPostSort,
        filter: &PostFilter,
        limit: i64,
        offset: i64,
    ) -> DomainResult<Vec<StoredPostItem>>;
}

/// sd15 の施設検索 DM(`facilities`・`buildings`・`congestion_statuses`)。
#[async_trait]
pub trait SearchFacilityQueryRepo: Send + Sync {
    /// sd15-21〜26: 施設名・建物名に一致する施設と共有施設の現在混雑状況を取得する。
    async fn search_facilities(
        &self,
        keyword: &str,
        viewer_id: UserId,
        congestion_since: DateTime<Utc>,
        limit: i64,
    ) -> DomainResult<Vec<SearchFacilityItem>>;
}

/// sd15 のユーザー検索 DM(`profiles`・`users`)。
#[async_trait]
pub trait SearchUserQueryRepo: Send + Sync {
    /// sd15-37〜39: 退会済みを除くユーザーを氏名・自己紹介で検索する。
    async fn search_active_users(
        &self,
        keyword: &str,
        filter: &PostFilter,
        limit: i64,
        offset: i64,
    ) -> DomainResult<Vec<SearchUserItem>>;
}

/// sd15 のイベント・ユーザー予定の読み取り専用 DM。
/// 並行作業中の S4(イベント)・S5(カレンダー)と trait 定義を奪い合わないために分離しており、
/// S4 の `EventRepo`・S5 の予定リポジトリが揃った段階で統合する(#152)。
#[async_trait]
pub trait SearchEventQueryRepo: Send + Sync {
    /// product-specs/検索.md: 自分のユーザー予定(全カテゴリ、削除済み除く)から当日以降の候補を取得する。
    async fn list_upcoming_user_schedules(
        &self,
        user_id: UserId,
        jst_today_start_utc: DateTime<Utc>,
    ) -> DomainResult<Vec<NextScheduleCandidate>>;

    /// product-specs/検索.md: 参加・主催する今後のイベント(中止・削除・範囲外を除く)を取得する。
    async fn list_upcoming_user_events(
        &self,
        viewer: &PostViewer,
        now: DateTime<Utc>,
    ) -> DomainResult<Vec<NextScheduleCandidate>>;

    /// sd15: 閲覧者の公開範囲内かつ削除済み・退会済み主催者を除くイベントをキーワードで検索する。
    async fn search_visible_events(
        &self,
        viewer: &PostViewer,
        keyword: &str,
        limit: i64,
        offset: i64,
    ) -> DomainResult<Vec<SearchEventItem>>;

    /// sd15-30: 検索に一致した施設の当日(JST)の開催予定イベント件数を数える(公開範囲内・中止/削除除く)。
    async fn count_today_visible_events_by_facility(
        &self,
        viewer: &PostViewer,
        facility_ids: &[FacilityId],
        day_start_utc: DateTime<Utc>,
        day_end_utc: DateTime<Utc>,
    ) -> DomainResult<HashMap<FacilityId, i64>>;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utc(y: i32, m: u32, d: u32, h: u32, min: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(y, m, d, h, min, 0).single().expect("valid utc")
    }

    #[test]
    fn 検索キーワードは前後の半角と全角スペースだけを取り除き空は断る() {
        assert_eq!(normalize_search_keyword("  　図書館　 ").expect("ok"), "図書館");
        // 大文字小文字・全角半角は変えない(product-specs/検索.md)
        assert_eq!(normalize_search_keyword("ＡＢＣ abc").expect("ok"), "ＡＢＣ abc");
        // 空白のみはエラー
        assert!(normalize_search_keyword("").is_err());
        assert!(normalize_search_keyword("   　　 ").is_err());
        assert!(normalize_search_keyword("\t\n").is_err());
        // 255 文字まで許可、256 文字は断る
        let ok_255 = "あ".repeat(255);
        assert_eq!(normalize_search_keyword(&ok_255).expect("255 chars"), ok_255);
        let over_256 = "あ".repeat(256);
        assert!(normalize_search_keyword(&over_256).is_err());
    }

    #[test]
    fn ilikeのエスケープはワイルドカードとバックスラッシュをリテラル化する() {
        assert_eq!(escape_like_pattern("100%_a\\b"), "%100\\%\\_a\\\\b%");
        assert_eq!(escape_like_pattern("図書館"), "%図書館%");
    }

    #[test]
    fn 話題キーワード集計は投稿単位で重複を除いて上位を返す() {
        let posts = vec![
            ("#新歓交流会 図書館 図書館 空いてる".into(), Some("中央図書館".into())),
            ("新歓交流会 楽しみ！".into(), None),
            ("3限 休講 らしい".into(), None),
        ];
        let trending = aggregate_trending_keywords(&posts, 3);
        assert_eq!(trending[0], TrendingKeyword { keyword: "新歓交流会".into(), post_count: 2 });
        // 1 件の投稿に 2 回出た「図書館」は 1 件扱い
        let lib = trending.iter().find(|t| t.keyword == "図書館");
        if let Some(t) = lib {
            assert_eq!(t.post_count, 1);
        }
        assert!(trending.len() <= 3);
    }

    #[test]
    fn 次の予定は同日なら時刻ありを終日より優先し過ぎた時刻予定は除外する() {
        // 2026-12-17 12:00 JST = 2026-12-17 03:00 UTC
        let now = utc(2026, 12, 17, 3, 0);
        let candidates = vec![
            // 昨日の終日予定 -> 除外
            NextScheduleCandidate {
                kind: NextScheduleKind::UserSchedule,
                id: 1,
                title: "昨日の終日".into(),
                starts_at: utc(2026, 12, 15, 15, 0), // 12/16 00:00 JST
                ends_at: utc(2026, 12, 15, 15, 0),
                all_day: true,
                category: Some(6),
                place: None,
            },
            // 今日の既に開始した時刻予定(10:00 JST = 01:00 UTC) -> 除外
            NextScheduleCandidate {
                kind: NextScheduleKind::UserSchedule,
                id: 2,
                title: "過ぎた授業".into(),
                starts_at: utc(2026, 12, 17, 1, 0),
                ends_at: utc(2026, 12, 17, 2, 30),
                all_day: false,
                category: Some(1),
                place: None,
            },
            // 今日の終日予定(12/17 00:00 JST = 12/16 15:00 UTC)
            NextScheduleCandidate {
                kind: NextScheduleKind::UserSchedule,
                id: 3,
                title: "レポート締切".into(),
                starts_at: utc(2026, 12, 16, 15, 0),
                ends_at: utc(2026, 12, 16, 15, 0),
                all_day: true,
                category: Some(2),
                place: None,
            },
            // 今日のこれからのイベント(15:00 JST = 06:00 UTC) -> 同日なので終日より優先!
            NextScheduleCandidate {
                kind: NextScheduleKind::Event,
                id: 4,
                title: "新歓交流会".into(),
                starts_at: utc(2026, 12, 17, 6, 0),
                ends_at: utc(2026, 12, 17, 8, 0),
                all_day: false,
                category: None,
                place: Some("講堂".into()),
            },
        ];

        let picked = pick_next_schedule(candidates, now).expect("should pick today's timed event");
        assert_eq!(picked.kind, NextScheduleKind::Event);
        assert_eq!(picked.id, 4);
        assert_eq!(picked.title, "新歓交流会");
    }

    #[test]
    fn 次の予定は今日の時刻予定が終わっていれば今日の終日予定を明日の予定より先に選ぶ() {
        // 2026-12-17 18:00 JST = 2026-12-17 09:00 UTC
        let now = utc(2026, 12, 17, 9, 0);
        let candidates = vec![
            NextScheduleCandidate {
                kind: NextScheduleKind::UserSchedule,
                id: 10,
                title: "今日の終日予定".into(),
                starts_at: utc(2026, 12, 16, 15, 0), // 12/17 00:00 JST
                ends_at: utc(2026, 12, 16, 15, 0),
                all_day: true,
                category: Some(5),
                place: None,
            },
            NextScheduleCandidate {
                kind: NextScheduleKind::UserSchedule,
                id: 11,
                title: "明日の1限".into(),
                starts_at: utc(2026, 12, 18, 0, 0), // 12/18 09:00 JST
                ends_at: utc(2026, 12, 18, 1, 30),
                all_day: false,
                category: Some(1),
                place: None,
            },
        ];
        let picked = pick_next_schedule(candidates, now).expect("should pick today's all-day");
        assert_eq!(picked.id, 10);
        assert!(picked.all_day);
    }
}
