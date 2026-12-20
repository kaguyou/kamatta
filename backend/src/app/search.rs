//! 検索画面ctl(sd15)。
//! - `get_discover`: sd15-2〜15(最近の検索・学内で話題のキーワード・次の予定: product-specs/検索.md)
//! - `search`: sd15-16〜40(検索履歴の登録・施設と混雑度・投稿(人気/最新)・ユーザー・イベント)
use std::sync::Arc;

use chrono::Duration;

use crate::domain::calendar::UserScheduleRepo;
use crate::domain::clock::Clock;
use crate::domain::error::{DomainError, DomainResult};
use crate::domain::event::EventQueryRepo;
use crate::domain::facility::{CONGESTION_WINDOW_MINUTES, FacilityId};
use crate::domain::media::{MediaStorage, is_event_cover_storage_path, is_profile_storage_path};
use crate::domain::post::{PostFilter, PostItem, PostMediaItem, StoredPostItem};
use crate::domain::search::{
    DEFAULT_SEARCH_LIMIT, FACILITY_SEARCH_LIMIT, MAX_SEARCH_LIMIT, NextScheduleCandidate,
    NextScheduleKind, RECENT_SEARCH_LIMIT, SearchDiscoverOutcome, SearchFacilityQueryRepo,
    SearchHistoryRepo, SearchOutcome, SearchPostQueryRepo, SearchPostSort, SearchTab,
    SearchUserQueryRepo, TRENDING_KEYWORD_LIMIT, TRENDING_POST_SCAN_LIMIT, TRENDING_WINDOW_DAYS,
    aggregate_trending_keywords, jst_day_bounds_utc, normalize_search_keyword, pick_next_schedule,
};
use crate::domain::user::UserId;

/// 検索画面ctl の依存まとめ(ADR-0085)。
#[derive(Clone)]
pub struct SearchDeps {
    pub search_histories: Arc<dyn SearchHistoryRepo>,
    pub posts: Arc<dyn SearchPostQueryRepo>,
    pub facilities: Arc<dyn SearchFacilityQueryRepo>,
    pub users: Arc<dyn SearchUserQueryRepo>,
    pub schedules: Arc<dyn UserScheduleRepo>,
    pub events: Arc<dyn EventQueryRepo>,
    pub media_storage: Arc<dyn MediaStorage>,
    pub clock: Arc<dyn Clock>,
}

/// sd15-17・33: 検索実行の入力。
#[derive(Debug, Clone)]
pub struct SearchCommand {
    pub query: String,
    pub tab: SearchTab,
    pub filter: PostFilter,
    pub record_history: bool,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

/// sd15-2〜15: 検索前に表示する情報(最近の検索・話題・次の予定)を取得する。
pub async fn get_discover(
    deps: &SearchDeps,
    viewer_id: UserId,
) -> DomainResult<SearchDiscoverOutcome> {
    let viewer = deps.posts.find_viewer(viewer_id).await?.ok_or(DomainError::Unauthorized)?;
    let now = deps.clock.now();

    // sd15-3〜5: 最近の検索を取得する
    let recent_keywords = deps.search_histories.list_recent(viewer_id, RECENT_SEARCH_LIMIT).await?;

    // sd15-6〜8: 公開範囲内の直近投稿から学内で話題のキーワードを集計する
    let trending_since = now - Duration::days(TRENDING_WINDOW_DAYS);
    let post_texts = deps
        .posts
        .list_recent_visible_post_texts(&viewer, trending_since, TRENDING_POST_SCAN_LIMIT)
        .await?;
    let trending = aggregate_trending_keywords(&post_texts, TRENDING_KEYWORD_LIMIT);

    // product-specs/検索.md(sd15-9〜14 の新しい仕様):
    // ユーザー予定の全カテゴリ + 参加・主催イベント(中止・削除除外)から次の予定を 1 件選ぶ
    let (jst_today_start, _) = jst_day_bounds_utc(now);
    let mut candidates: Vec<NextScheduleCandidate> = deps
        .schedules
        .list_upcoming(viewer_id, jst_today_start)
        .await?
        .into_iter()
        .map(|s| NextScheduleCandidate {
            kind: NextScheduleKind::UserSchedule,
            id: s.schedule_id.0,
            title: s.title,
            starts_at: s.starts_at,
            ends_at: s.ends_at,
            all_day: s.all_day,
            category: Some(s.category),
            place: s.place,
        })
        .collect();
    let event_candidates = deps.events.list_upcoming_user_events(&viewer, now).await?;
    candidates.extend(event_candidates);
    let next_schedule = pick_next_schedule(candidates, now);

    Ok(SearchDiscoverOutcome { recent_keywords, trending, next_schedule })
}

/// sd15-16〜40: キーワードで検索し、必要に応じて検索履歴を更新する。
pub async fn search(
    deps: &SearchDeps,
    viewer_id: UserId,
    cmd: SearchCommand,
) -> DomainResult<SearchOutcome> {
    let viewer = deps.posts.find_viewer(viewer_id).await?.ok_or(DomainError::Unauthorized)?;
    // product-specs/検索.md: 前後の半角・全角スペースを取り除き、空なら検索も履歴保存もしない
    let keyword = normalize_search_keyword(&cmd.query)?;
    let (limit, offset) = normalize_pagination(cmd.limit, cmd.offset)?;
    let now = deps.clock.now();

    // sd15-18〜20: 検索したキーワードを登録する(同じ言葉は検索日時のみ更新: ADR-0044)
    if cmd.record_history {
        deps.search_histories.upsert(viewer_id, &keyword, now).await?;
    }

    match cmd.tab {
        SearchTab::Popular | SearchTab::Latest => {
            // sd15-21〜26: 施設名・建物名に一致する施設と混雑度を取得する
            let congestion_since = now - Duration::minutes(CONGESTION_WINDOW_MINUTES);
            let mut facilities = deps
                .facilities
                .search_facilities(&keyword, viewer_id, congestion_since, FACILITY_SEARCH_LIMIT)
                .await?;
            if !facilities.is_empty() {
                let ids: Vec<FacilityId> = facilities.iter().map(|f| f.facility_id).collect();
                let (day_start, day_end) = jst_day_bounds_utc(now);
                let counts = deps
                    .events
                    .count_today_visible_events_by_facility(&viewer, &ids, day_start, day_end)
                    .await?;
                for facility in &mut facilities {
                    facility.today_event_count =
                        counts.get(&facility.facility_id).copied().unwrap_or(0);
                }
            }

            // sd15-27〜29・34〜36: 公開範囲内の投稿を検索する
            let sort = if cmd.tab == SearchTab::Latest {
                SearchPostSort::Latest
            } else {
                SearchPostSort::Popular
            };
            let stored_posts = deps
                .posts
                .search_visible_posts(&viewer, &keyword, sort, &cmd.filter, limit, offset)
                .await?;
            let posts = sign_post_list(deps, viewer_id, stored_posts).await;

            Ok(SearchOutcome {
                keyword,
                tab: cmd.tab,
                facilities,
                posts,
                users: Vec::new(),
                events: Vec::new(),
            })
        }
        SearchTab::Users => {
            // sd15-37〜39: 退会済みを除くユーザーを検索する
            let mut users =
                deps.users.search_active_users(&keyword, &cmd.filter, limit, offset).await?;
            sign_search_user_icons(deps, &mut users).await;
            Ok(SearchOutcome {
                keyword,
                tab: cmd.tab,
                facilities: Vec::new(),
                posts: Vec::new(),
                users,
                events: Vec::new(),
            })
        }
        SearchTab::Events => {
            // 公開範囲内のイベントを検索する
            let mut events =
                deps.events.search_visible_events(&viewer, &keyword, limit, offset).await?;
            sign_search_event_covers(deps, &mut events).await;
            Ok(SearchOutcome {
                keyword,
                tab: cmd.tab,
                facilities: Vec::new(),
                posts: Vec::new(),
                users: Vec::new(),
                events,
            })
        }
    }
}

fn normalize_pagination(limit: Option<i64>, offset: Option<i64>) -> DomainResult<(i64, i64)> {
    let limit = match limit {
        None => DEFAULT_SEARCH_LIMIT,
        Some(v) if v <= 0 => {
            return Err(DomainError::Invalid("limit は 1 以上にする".into()));
        }
        Some(v) => v.min(MAX_SEARCH_LIMIT),
    };
    let offset = match offset {
        None => 0,
        Some(v) if v < 0 => {
            return Err(DomainError::Invalid("offset は 0 以上にする".into()));
        }
        Some(v) => v,
    };
    Ok((limit, offset))
}

/// 検索結果の投稿一覧に添付と投稿者アイコン(`profiles/...`)の署名付き閲覧 URL を 1 回の一括署名で付与する(ADR-0069)。
/// 1 件または全体の署名失敗で一覧全体を 500 にせず、失敗した添付は外しアイコンは `None` で投稿を返す(`social.rs` と同じ方針)。
async fn sign_post_list(
    deps: &SearchDeps,
    viewer_id: UserId,
    stored_list: Vec<StoredPostItem>,
) -> Vec<PostItem> {
    let mut paths = Vec::new();
    for s in &stored_list {
        for m in &s.media {
            paths.push(m.storage_path.clone());
        }
        if let Some(icon) = s.author.icon_url.as_deref()
            && is_profile_storage_path(icon)
        {
            paths.push(icon.to_string());
        }
    }
    let urls = if paths.is_empty() {
        Vec::new()
    } else {
        match deps.media_storage.issue_download_urls(&paths).await {
            Ok(urls) if urls.len() == paths.len() => urls,
            _ => vec![None; paths.len()],
        }
    };
    let mut urls = urls.into_iter();
    let mut out = Vec::with_capacity(stored_list.len());
    for mut stored in stored_list {
        let mut media = Vec::with_capacity(stored.media.len());
        for item in &stored.media {
            if let Some(url) = urls.next().flatten() {
                media.push(PostMediaItem {
                    sort_order: item.sort_order,
                    file_kind: item.file_kind,
                    url,
                });
            }
        }
        if stored.author.icon_url.as_deref().is_some_and(is_profile_storage_path) {
            stored.author.icon_url = urls.next().flatten();
        } else {
            stored.author.icon_url = None;
        }
        out.push(stored.into_post_item(viewer_id, media));
    }
    out
}

/// ユーザー検索結果のアイコン(`profiles/...`)を 1 回の一括署名で URL に変換する(ADR-0069)。
async fn sign_search_user_icons(
    deps: &SearchDeps,
    users: &mut [crate::domain::search::SearchUserItem],
) {
    let mut paths = Vec::new();
    let mut indices = Vec::new();
    for (idx, user) in users.iter_mut().enumerate() {
        if let Some(icon) = user.icon_url.as_deref()
            && is_profile_storage_path(icon)
        {
            indices.push(idx);
            paths.push(icon.to_string());
        } else {
            user.icon_url = None;
        }
    }
    if paths.is_empty() {
        return;
    }
    let signed = match deps.media_storage.issue_download_urls(&paths).await {
        Ok(urls) if urls.len() == paths.len() => urls,
        _ => vec![None; paths.len()],
    };
    for (idx, url_opt) in indices.into_iter().zip(signed) {
        users[idx].icon_url = url_opt;
    }
}

/// イベント検索結果のカバー画像(`events/...`)を 1 回の一括署名で URL に変換する(ADR-0069・app/events.rs と同方針)。
/// `events/` 配下以外の値(外部 URL 等)はそのまま返さず `None` に落とす。
async fn sign_search_event_covers(
    deps: &SearchDeps,
    events: &mut [crate::domain::search::SearchEventItem],
) {
    let mut paths = Vec::new();
    let mut indices = Vec::new();
    for (idx, ev) in events.iter_mut().enumerate() {
        if let Some(raw) = ev.cover_image_url.as_deref()
            && is_event_cover_storage_path(raw)
        {
            indices.push(idx);
            paths.push(raw.to_string());
        } else {
            ev.cover_image_url = None;
        }
    }
    if paths.is_empty() {
        return;
    }
    let signed = match deps.media_storage.issue_download_urls(&paths).await {
        Ok(urls) if urls.len() == paths.len() => urls,
        _ => vec![None; paths.len()],
    };
    for (idx, url_opt) in indices.into_iter().zip(signed) {
        events[idx].cover_image_url = url_opt;
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use async_trait::async_trait;
    use chrono::{DateTime, TimeZone, Utc};

    use super::*;
    use crate::domain::department::DepartmentId;
    use crate::domain::facility::{BuildingId, CongestionLevel, CongestionSummary};
    use crate::domain::media::{IssuedUploadUrl, MediaKind, StoredObjectInfo};
    use crate::domain::post::{PostAuthor, PostId, PostViewer, PostVisibility, StoredPostMedia};
    use crate::domain::search::{
        NextScheduleCandidate, NextScheduleKind, SearchEventItem, SearchFacilityItem,
        SearchUserItem,
    };
    use crate::domain::user::UserType;

    fn utc(y: i32, m: u32, d: u32, h: u32, min: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(y, m, d, h, min, 0).single().expect("valid utc")
    }

    struct FixedClock(DateTime<Utc>);
    impl Clock for FixedClock {
        fn now(&self) -> DateTime<Utc> {
            self.0
        }
    }

    struct FakeHistoryRepo {
        items: Mutex<Vec<(UserId, String, DateTime<Utc>)>>,
    }

    impl FakeHistoryRepo {
        fn new(initial: Vec<(UserId, String, DateTime<Utc>)>) -> Self {
            Self { items: Mutex::new(initial) }
        }
    }

    #[async_trait]
    impl SearchHistoryRepo for FakeHistoryRepo {
        async fn list_recent(&self, user_id: UserId, limit: i64) -> DomainResult<Vec<String>> {
            let guard = self.items.lock().expect("lock");
            let mut mine: Vec<_> =
                guard.iter().filter(|(u, _, _)| *u == user_id).cloned().collect();
            mine.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.1.cmp(&b.1)));
            mine.truncate(limit as usize);
            Ok(mine.into_iter().map(|(_, k, _)| k).collect())
        }

        async fn upsert(
            &self,
            user_id: UserId,
            keyword: &str,
            searched_at: DateTime<Utc>,
        ) -> DomainResult<()> {
            let mut guard = self.items.lock().expect("lock");
            if let Some(entry) = guard.iter_mut().find(|(u, k, _)| *u == user_id && k == keyword) {
                entry.2 = searched_at;
            } else {
                guard.push((user_id, keyword.to_string(), searched_at));
            }
            Ok(())
        }
    }

    struct FakePostQueryRepo {
        viewers: HashMap<UserId, PostViewer>,
        posts: Vec<StoredPostItem>,
    }

    #[async_trait]
    impl SearchPostQueryRepo for FakePostQueryRepo {
        async fn find_viewer(&self, user_id: UserId) -> DomainResult<Option<PostViewer>> {
            Ok(self.viewers.get(&user_id).cloned())
        }

        async fn list_recent_visible_post_texts(
            &self,
            viewer: &PostViewer,
            since: DateTime<Utc>,
            limit: i64,
        ) -> DomainResult<Vec<(String, Option<String>)>> {
            let mut out: Vec<_> = self
                .posts
                .iter()
                .filter(|p| {
                    p.posted_at >= since
                        && viewer.can_view(
                            p.author.user_id,
                            p.visibility,
                            &p.visibility_department_ids,
                            None,
                        )
                })
                .map(|p| (p.body.clone(), p.place.clone()))
                .collect();
            out.truncate(limit as usize);
            Ok(out)
        }

        async fn search_visible_posts(
            &self,
            viewer: &PostViewer,
            keyword: &str,
            sort: SearchPostSort,
            _filter: &PostFilter,
            limit: i64,
            offset: i64,
        ) -> DomainResult<Vec<StoredPostItem>> {
            let kw = keyword.to_lowercase();
            let mut matched: Vec<_> = self
                .posts
                .iter()
                .filter(|p| {
                    viewer.can_view(
                        p.author.user_id,
                        p.visibility,
                        &p.visibility_department_ids,
                        None,
                    ) && (p.body.to_lowercase().contains(&kw)
                        || p.place.as_deref().is_some_and(|pl| pl.to_lowercase().contains(&kw)))
                })
                .cloned()
                .collect();
            match sort {
                SearchPostSort::Popular => matched.sort_by(|a, b| {
                    (b.like_count + b.share_count)
                        .cmp(&(a.like_count + a.share_count))
                        .then_with(|| b.posted_at.cmp(&a.posted_at))
                }),
                SearchPostSort::Latest => matched.sort_by_key(|a| std::cmp::Reverse(a.posted_at)),
            }
            Ok(matched.into_iter().skip(offset as usize).take(limit as usize).collect())
        }
    }

    struct FakeFacilityQueryRepo {
        facilities: Vec<SearchFacilityItem>,
    }

    #[async_trait]
    impl SearchFacilityQueryRepo for FakeFacilityQueryRepo {
        async fn search_facilities(
            &self,
            keyword: &str,
            _viewer_id: UserId,
            _congestion_since: DateTime<Utc>,
            limit: i64,
        ) -> DomainResult<Vec<SearchFacilityItem>> {
            let kw = keyword.to_lowercase();
            Ok(self
                .facilities
                .iter()
                .filter(|f| {
                    f.facility_name.to_lowercase().contains(&kw)
                        || f.building_name
                            .as_deref()
                            .is_some_and(|b| b.to_lowercase().contains(&kw))
                })
                .take(limit as usize)
                .cloned()
                .collect())
        }
    }

    struct FakeUserQueryRepo {
        users: Vec<SearchUserItem>,
    }

    #[async_trait]
    impl SearchUserQueryRepo for FakeUserQueryRepo {
        async fn search_active_users(
            &self,
            keyword: &str,
            _filter: &PostFilter,
            limit: i64,
            offset: i64,
        ) -> DomainResult<Vec<SearchUserItem>> {
            let kw = keyword.to_lowercase();
            Ok(self
                .users
                .iter()
                .filter(|u| {
                    u.display_name.to_lowercase().contains(&kw)
                        || u.bio.as_deref().is_some_and(|b| b.to_lowercase().contains(&kw))
                })
                .skip(offset as usize)
                .take(limit as usize)
                .cloned()
                .collect())
        }
    }

    struct FakeEventQueryRepo {
        schedules: Vec<NextScheduleCandidate>,
        upcoming_events: Vec<NextScheduleCandidate>,
        events: Vec<SearchEventItem>,
        today_counts: HashMap<FacilityId, i64>,
    }

    #[async_trait]
    impl UserScheduleRepo for FakeEventQueryRepo {
        async fn list_by_period(
            &self,
            _user_id: UserId,
            _period: crate::domain::calendar::CalendarPeriod,
        ) -> DomainResult<Vec<crate::domain::calendar::UserScheduleItem>> {
            Ok(vec![])
        }

        async fn list_upcoming(
            &self,
            user_id: UserId,
            _jst_today_start_utc: DateTime<Utc>,
        ) -> DomainResult<Vec<crate::domain::calendar::UserScheduleItem>> {
            Ok(self
                .schedules
                .iter()
                .map(|c| crate::domain::calendar::UserScheduleItem {
                    schedule_id: crate::domain::calendar::ScheduleId(c.id),
                    user_id,
                    title: c.title.clone(),
                    category: c.category.unwrap_or(1),
                    category_label: String::new(),
                    starts_at: c.starts_at,
                    ends_at: c.ends_at,
                    all_day: c.all_day,
                    place: c.place.clone(),
                    memo: None,
                })
                .collect())
        }

        async fn find_owned(
            &self,
            _user_id: UserId,
            _schedule_id: crate::domain::calendar::ScheduleId,
        ) -> DomainResult<Option<crate::domain::calendar::UserScheduleItem>> {
            Ok(None)
        }

        async fn create(
            &self,
            _user_id: UserId,
            _input: &crate::domain::calendar::ValidatedScheduleInput,
            _now: DateTime<Utc>,
        ) -> DomainResult<crate::domain::calendar::UserScheduleItem> {
            Err(DomainError::Internal("unused".into()))
        }

        async fn update(
            &self,
            _user_id: UserId,
            _schedule_id: crate::domain::calendar::ScheduleId,
            _input: &crate::domain::calendar::ValidatedScheduleInput,
            _now: DateTime<Utc>,
        ) -> DomainResult<Option<crate::domain::calendar::UserScheduleItem>> {
            Ok(None)
        }

        async fn delete(
            &self,
            _user_id: UserId,
            _schedule_id: crate::domain::calendar::ScheduleId,
            _now: DateTime<Utc>,
        ) -> DomainResult<bool> {
            Ok(false)
        }
    }

    #[async_trait]
    impl EventQueryRepo for FakeEventQueryRepo {
        async fn list_visible_by_floor(
            &self,
            _building_id: BuildingId,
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
            _viewer: &PostViewer,
            _now: DateTime<Utc>,
        ) -> DomainResult<Vec<NextScheduleCandidate>> {
            Ok(self.upcoming_events.clone())
        }

        async fn search_visible_events(
            &self,
            _viewer: &PostViewer,
            keyword: &str,
            limit: i64,
            offset: i64,
        ) -> DomainResult<Vec<SearchEventItem>> {
            let kw = keyword.to_lowercase();
            Ok(self
                .events
                .iter()
                .filter(|e| e.event_title.to_lowercase().contains(&kw))
                .skip(offset as usize)
                .take(limit as usize)
                .cloned()
                .collect())
        }

        async fn count_today_visible_events_by_facility(
            &self,
            _viewer: &PostViewer,
            facility_ids: &[FacilityId],
            _day_start_utc: DateTime<Utc>,
            _day_end_utc: DateTime<Utc>,
        ) -> DomainResult<HashMap<FacilityId, i64>> {
            Ok(facility_ids
                .iter()
                .filter_map(|id| self.today_counts.get(id).map(|&c| (*id, c)))
                .collect())
        }
    }

    struct FakeMediaStorage {
        missing_paths: Vec<String>,
        fail_download: bool,
    }

    #[async_trait]
    impl MediaStorage for FakeMediaStorage {
        async fn issue_upload_url(
            &self,
            _storage_path: &str,
            _content_type: &str,
            _max_bytes: u64,
        ) -> DomainResult<IssuedUploadUrl> {
            unreachable!()
        }

        async fn issue_download_urls(
            &self,
            storage_paths: &[String],
        ) -> DomainResult<Vec<Option<String>>> {
            if self.fail_download {
                return Err(DomainError::Internal("storage unavailable".into()));
            }
            Ok(storage_paths
                .iter()
                .map(|p| {
                    if self.missing_paths.contains(p) {
                        None
                    } else {
                        Some(format!("https://signed.example/{p}"))
                    }
                })
                .collect())
        }

        async fn stat(&self, _storage_path: &str) -> DomainResult<Option<StoredObjectInfo>> {
            Ok(None)
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn sample_post(
        id: i64,
        author_id: i64,
        body: &str,
        visibility: PostVisibility,
        depts: Vec<i64>,
        like_count: i32,
        posted_at: DateTime<Utc>,
        media_paths: Vec<&str>,
    ) -> StoredPostItem {
        StoredPostItem {
            post_id: PostId(id),
            reply_to_id: None,
            author: PostAuthor {
                user_id: UserId(author_id),
                display_name: format!("ユーザー{author_id}"),
                user_type: UserType::Student,
                college: Some("IT".into()),
                department_name: Some("情報処理科".into()),
                grade: Some(2),
                icon_url: None,
            },
            body: body.into(),
            place: None,
            visibility,
            visibility_department_ids: depts.into_iter().map(DepartmentId).collect(),
            posted_at,
            updated_at: None,
            is_pinned: false,
            like_count,
            share_count: 0,
            comment_count: 0,
            liked_by_me: false,
            shared_by_me: false,
            shared_by_display_name: None,
            media: media_paths
                .into_iter()
                .enumerate()
                .map(|(i, p)| StoredPostMedia {
                    sort_order: (i + 1) as i32,
                    file_kind: MediaKind::Photo,
                    storage_path: p.into(),
                })
                .collect(),
            poll: None,
        }
    }

    fn build_deps(
        now: DateTime<Utc>,
        posts: Vec<StoredPostItem>,
        missing_media: Vec<String>,
    ) -> SearchDeps {
        let mut viewers = HashMap::new();
        viewers.insert(
            UserId(1),
            PostViewer {
                user_id: UserId(1),
                user_type: UserType::Student,
                department_id: Some(DepartmentId(10)),
            },
        );
        let ev_repo = Arc::new(FakeEventQueryRepo {
            schedules: vec![NextScheduleCandidate {
                kind: NextScheduleKind::UserSchedule,
                id: 100,
                title: "今日の終日予定".into(),
                starts_at: utc(2026, 12, 16, 15, 0),
                ends_at: utc(2026, 12, 16, 15, 0),
                all_day: true,
                category: Some(2),
                place: None,
            }],
            upcoming_events: vec![NextScheduleCandidate {
                kind: NextScheduleKind::Event,
                id: 200,
                title: "放課後LT会".into(),
                starts_at: utc(2026, 12, 17, 7, 0), // 16:00 JST
                ends_at: utc(2026, 12, 17, 9, 0),
                all_day: false,
                category: None,
                place: Some("1号館".into()),
            }],
            events: vec![SearchEventItem {
                event_id: 200,
                event_title: "図書館オリエンテーション".into(),
                organizer_id: UserId(2),
                organizer_display_name: "山田 花子".into(),
                cover_image_url: None,
                starts_at: utc(2026, 12, 17, 7, 0),
                ends_at: utc(2026, 12, 17, 9, 0),
                venue_type: 1,
                facility_name: Some("中央図書館".into()),
                event_place: None,
                event_status: 1,
                visibility: PostVisibility::WholeCampus,
            }],
            today_counts: HashMap::from([(FacilityId(5), 2)]),
        });
        SearchDeps {
            search_histories: Arc::new(FakeHistoryRepo::new(vec![(
                UserId(1),
                "図書館".into(),
                now - Duration::hours(1),
            )])),
            posts: Arc::new(FakePostQueryRepo { viewers, posts }),
            facilities: Arc::new(FakeFacilityQueryRepo {
                facilities: vec![SearchFacilityItem {
                    facility_id: FacilityId(5),
                    facility_name: "中央図書館".into(),
                    facility_kind: 2,
                    building_id: Some(BuildingId(1)),
                    building_name: Some("1号館".into()),
                    floor_number: Some(3),
                    congestion: Some(CongestionSummary::from_counts(
                        FacilityId(5),
                        3,
                        0,
                        0,
                        Some(CongestionLevel::Empty),
                    )),
                    today_event_count: 0,
                }],
            }),
            users: Arc::new(FakeUserQueryRepo {
                users: vec![SearchUserItem {
                    user_id: UserId(2),
                    display_name: "山田 花子".into(),
                    user_type: UserType::Student,
                    college: Some("IT".into()),
                    department_name: Some("情報処理科".into()),
                    grade: Some(2),
                    bio: Some("図書館によくいます".into()),
                    icon_url: None,
                }],
            }),
            schedules: ev_repo.clone(),
            events: ev_repo,
            media_storage: Arc::new(FakeMediaStorage {
                missing_paths: missing_media,
                fail_download: false,
            }),
            clock: Arc::new(FixedClock(now)),
        }
    }

    #[tokio::test]
    async fn sd15_検索前情報は最近の検索と公開範囲内の話題と次の予定を返す() {
        let now = utc(2026, 12, 17, 3, 0); // 12:00 JST
        let posts = vec![
            sample_post(
                1,
                2,
                "図書館 空いてる",
                PostVisibility::WholeCampus,
                vec![],
                5,
                now - Duration::hours(2),
                vec![],
            ),
            // 別学科限定(dept 99)なので viewer(dept 10) の話題には絶対入らない
            sample_post(
                2,
                3,
                "秘密キーワード 秘密キーワード",
                PostVisibility::SelectedDepartments,
                vec![99],
                10,
                now - Duration::hours(1),
                vec![],
            ),
        ];
        let deps = build_deps(now, posts, vec![]);
        let out = get_discover(&deps, UserId(1)).await.expect("discover ok");

        assert_eq!(out.recent_keywords, vec!["図書館"]);
        assert!(out.trending.iter().any(|t| t.keyword == "図書館"));
        assert!(!out.trending.iter().any(|t| t.keyword == "秘密キーワード"));
        // 同日の時刻ありイベントが終日予定より先に選ばれる
        let next = out.next_schedule.expect("next schedule present");
        assert_eq!(next.kind, NextScheduleKind::Event);
        assert_eq!(next.id, 200);
        assert_eq!(next.title, "放課後LT会");
    }

    #[tokio::test]
    async fn sd15_空白だけのキーワードは400で断り履歴も保存しない() {
        let now = utc(2026, 12, 17, 3, 0);
        let deps = build_deps(now, vec![], vec![]);
        let res = search(
            &deps,
            UserId(1),
            SearchCommand {
                query: "  　　 ".into(),
                tab: SearchTab::Popular,
                filter: PostFilter::default(),
                record_history: true,
                limit: None,
                offset: None,
            },
        )
        .await;
        assert!(matches!(res, Err(DomainError::Invalid(_))));
        let recent = deps.search_histories.list_recent(UserId(1), 10).await.expect("list");
        assert_eq!(recent, vec!["図書館"]);
    }

    #[tokio::test]
    async fn sd15_人気検索は履歴更新と施設混雑度と公開範囲内の投稿を返す() {
        let now = utc(2026, 12, 17, 3, 0);
        let posts = vec![
            sample_post(
                1,
                2,
                "図書館 3階 静か",
                PostVisibility::WholeCampus,
                vec![],
                3,
                now - Duration::hours(1),
                vec!["posts/2/ok.jpg", "posts/2/missing.jpg"],
            ),
            sample_post(
                2,
                3,
                "図書館 とても人気",
                PostVisibility::WholeCampus,
                vec![],
                20,
                now - Duration::hours(5),
                vec![],
            ),
            sample_post(
                3,
                4,
                "図書館 別学科限定",
                PostVisibility::SelectedDepartments,
                vec![99],
                99,
                now - Duration::minutes(10),
                vec![],
            ),
        ];
        let deps = build_deps(now, posts, vec!["posts/2/missing.jpg".into()]);
        let out = search(
            &deps,
            UserId(1),
            SearchCommand {
                query: "　図書館 ".into(),
                tab: SearchTab::Popular,
                filter: PostFilter::default(),
                record_history: true,
                limit: None,
                offset: None,
            },
        )
        .await
        .expect("search ok");

        assert_eq!(out.keyword, "図書館");
        assert_eq!(out.facilities.len(), 1);
        assert_eq!(out.facilities[0].facility_name, "中央図書館");
        assert_eq!(out.facilities[0].today_event_count, 2);
        // 範囲外(id=3)は除外され、人気順で id=2, id=1
        assert_eq!(out.posts.len(), 2);
        assert_eq!(out.posts[0].post_id, PostId(2));
        assert_eq!(out.posts[1].post_id, PostId(1));
        // 署名失敗の 1 件だけ外され、もう 1 件の添付は残る(500 にならない)
        assert_eq!(out.posts[1].media.len(), 1);
        assert_eq!(out.posts[1].media[0].url, "https://signed.example/posts/2/ok.jpg");
    }

    #[tokio::test]
    async fn sd15_タブ切替で最新とユーザーとイベントを取得できる() {
        let now = utc(2026, 12, 17, 3, 0);
        let posts = vec![
            sample_post(
                1,
                2,
                "図書館 古いけど人気",
                PostVisibility::WholeCampus,
                vec![],
                50,
                now - Duration::hours(5),
                vec![],
            ),
            sample_post(
                2,
                3,
                "図書館 新しい投稿",
                PostVisibility::WholeCampus,
                vec![],
                1,
                now - Duration::minutes(5),
                vec![],
            ),
        ];
        let deps = build_deps(now, posts, vec![]);

        let latest = search(
            &deps,
            UserId(1),
            SearchCommand {
                query: "図書館".into(),
                tab: SearchTab::Latest,
                filter: PostFilter::default(),
                record_history: false,
                limit: None,
                offset: None,
            },
        )
        .await
        .expect("latest ok");
        assert_eq!(latest.posts[0].post_id, PostId(2));

        let users = search(
            &deps,
            UserId(1),
            SearchCommand {
                query: "山田".into(),
                tab: SearchTab::Users,
                filter: PostFilter::default(),
                record_history: false,
                limit: None,
                offset: None,
            },
        )
        .await
        .expect("users ok");
        assert_eq!(users.users.len(), 1);
        assert_eq!(users.users[0].display_name, "山田 花子");

        let events = search(
            &deps,
            UserId(1),
            SearchCommand {
                query: "図書館".into(),
                tab: SearchTab::Events,
                filter: PostFilter::default(),
                record_history: false,
                limit: None,
                offset: None,
            },
        )
        .await
        .expect("events ok");
        assert_eq!(events.events.len(), 1);
        assert_eq!(events.events[0].event_id, 200);
    }

    #[tokio::test]
    async fn sd15_検索結果の投稿者アイコン・ユーザーアイコン・イベントカバーを一括署名し失敗分だけnoneにする()
     {
        let now = utc(2026, 12, 17, 4, 0);
        let mut p1 = sample_post(
            1,
            2,
            "図書館 カバー確認",
            PostVisibility::WholeCampus,
            vec![],
            3,
            now - Duration::hours(1),
            vec!["posts/2/photo.jpg"],
        );
        p1.author.icon_url = Some("profiles/2/icon.png".into());
        let mut p2 = sample_post(
            2,
            3,
            "図書館 アイコン欠損",
            PostVisibility::WholeCampus,
            vec![],
            1,
            now - Duration::minutes(10),
            vec![],
        );
        p2.author.icon_url = Some("profiles/3/missing.png".into());

        let mut viewers = HashMap::new();
        viewers.insert(
            UserId(1),
            PostViewer {
                user_id: UserId(1),
                user_type: UserType::Student,
                department_id: Some(DepartmentId(10)),
            },
        );
        let deps = SearchDeps {
            search_histories: Arc::new(FakeHistoryRepo::new(vec![])),
            posts: Arc::new(FakePostQueryRepo { viewers, posts: vec![p1, p2] }),
            facilities: Arc::new(FakeFacilityQueryRepo { facilities: vec![] }),
            users: Arc::new(FakeUserQueryRepo {
                users: vec![
                    SearchUserItem {
                        user_id: UserId(2),
                        display_name: "山田 花子".into(),
                        user_type: UserType::Student,
                        college: None,
                        department_name: None,
                        grade: Some(2),
                        bio: None,
                        icon_url: Some("profiles/2/icon.png".into()),
                    },
                    SearchUserItem {
                        user_id: UserId(3),
                        display_name: "山田 次郎".into(),
                        user_type: UserType::Student,
                        college: None,
                        department_name: None,
                        grade: Some(1),
                        bio: None,
                        icon_url: Some("profiles/3/missing.png".into()),
                    },
                ],
            }),
            schedules: Arc::new(FakeEventQueryRepo {
                schedules: vec![],
                upcoming_events: vec![],
                events: vec![],
                today_counts: HashMap::new(),
            }),
            events: Arc::new(FakeEventQueryRepo {
                schedules: vec![],
                upcoming_events: vec![],
                events: vec![
                    SearchEventItem {
                        event_id: 201,
                        event_title: "図書館イベント1".into(),
                        organizer_id: UserId(2),
                        organizer_display_name: "山田 花子".into(),
                        cover_image_url: Some("events/2/cover.png".into()),
                        starts_at: utc(2026, 12, 17, 7, 0),
                        ends_at: utc(2026, 12, 17, 9, 0),
                        venue_type: 1,
                        facility_name: None,
                        event_place: None,
                        event_status: 1,
                        visibility: PostVisibility::WholeCampus,
                    },
                    SearchEventItem {
                        event_id: 202,
                        event_title: "図書館イベント2".into(),
                        organizer_id: UserId(3),
                        organizer_display_name: "山田 次郎".into(),
                        cover_image_url: Some("events/3/missing.png".into()),
                        starts_at: utc(2026, 12, 17, 8, 0),
                        ends_at: utc(2026, 12, 17, 10, 0),
                        venue_type: 1,
                        facility_name: None,
                        event_place: None,
                        event_status: 1,
                        visibility: PostVisibility::WholeCampus,
                    },
                ],
                today_counts: HashMap::new(),
            }),
            media_storage: Arc::new(FakeMediaStorage {
                missing_paths: vec!["profiles/3/missing.png".into(), "events/3/missing.png".into()],
                fail_download: false,
            }),
            clock: Arc::new(FixedClock(now)),
        };

        let posts = search(
            &deps,
            UserId(1),
            SearchCommand {
                query: "図書館".into(),
                tab: SearchTab::Popular,
                filter: PostFilter::default(),
                record_history: false,
                limit: None,
                offset: None,
            },
        )
        .await
        .expect("posts ok");
        assert_eq!(
            posts.posts[0].author.icon_url.as_deref(),
            Some("https://signed.example/profiles/2/icon.png")
        );
        assert_eq!(posts.posts[0].media[0].url, "https://signed.example/posts/2/photo.jpg");
        assert_eq!(posts.posts[1].author.icon_url, None);

        let users = search(
            &deps,
            UserId(1),
            SearchCommand {
                query: "山田".into(),
                tab: SearchTab::Users,
                filter: PostFilter::default(),
                record_history: false,
                limit: None,
                offset: None,
            },
        )
        .await
        .expect("users ok");
        assert_eq!(
            users.users[0].icon_url.as_deref(),
            Some("https://signed.example/profiles/2/icon.png")
        );
        assert_eq!(users.users[1].icon_url, None);

        let events = search(
            &deps,
            UserId(1),
            SearchCommand {
                query: "図書館".into(),
                tab: SearchTab::Events,
                filter: PostFilter::default(),
                record_history: false,
                limit: None,
                offset: None,
            },
        )
        .await
        .expect("events ok");
        assert_eq!(
            events.events[0].cover_image_url.as_deref(),
            Some("https://signed.example/events/2/cover.png")
        );
        assert_eq!(events.events[1].cover_image_url, None);
    }

    #[tokio::test]
    async fn sd15_検索の一括署名自体が失敗しても500にせず画像なしで結果を返す() {
        let now = utc(2026, 12, 17, 4, 0);
        let mut p1 = sample_post(
            101,
            2,
            "図書館の投稿",
            PostVisibility::WholeCampus,
            vec![],
            3,
            utc(2026, 12, 17, 3, 0),
            vec!["posts/2/photo.jpg"],
        );
        p1.author.icon_url = Some("profiles/2/icon.png".into());

        let mut viewers = HashMap::new();
        viewers.insert(
            UserId(1),
            PostViewer {
                user_id: UserId(1),
                user_type: UserType::Student,
                department_id: Some(DepartmentId(1)),
            },
        );
        let deps = SearchDeps {
            search_histories: Arc::new(FakeHistoryRepo::new(vec![])),
            facilities: Arc::new(FakeFacilityQueryRepo { facilities: vec![] }),
            posts: Arc::new(FakePostQueryRepo { viewers, posts: vec![p1] }),
            users: Arc::new(FakeUserQueryRepo {
                users: vec![SearchUserItem {
                    user_id: UserId(2),
                    display_name: "山田 花子".into(),
                    user_type: UserType::Student,
                    college: None,
                    department_name: None,
                    grade: Some(2),
                    bio: None,
                    icon_url: Some("profiles/2/icon.png".into()),
                }],
            }),
            schedules: Arc::new(FakeEventQueryRepo {
                schedules: vec![],
                upcoming_events: vec![],
                events: vec![],
                today_counts: HashMap::new(),
            }),
            events: Arc::new(FakeEventQueryRepo {
                schedules: vec![],
                upcoming_events: vec![],
                events: vec![SearchEventItem {
                    event_id: 201,
                    event_title: "図書館イベント".into(),
                    organizer_id: UserId(2),
                    organizer_display_name: "山田 花子".into(),
                    cover_image_url: Some("events/2/cover.png".into()),
                    starts_at: utc(2026, 12, 17, 7, 0),
                    ends_at: utc(2026, 12, 17, 9, 0),
                    venue_type: 1,
                    facility_name: None,
                    event_place: None,
                    event_status: 1,
                    visibility: PostVisibility::WholeCampus,
                }],
                today_counts: HashMap::new(),
            }),
            media_storage: Arc::new(FakeMediaStorage {
                missing_paths: vec![],
                fail_download: true,
            }),
            clock: Arc::new(FixedClock(now)),
        };

        let posts = search(
            &deps,
            UserId(1),
            SearchCommand {
                query: "図書館".into(),
                tab: SearchTab::Popular,
                filter: PostFilter::default(),
                record_history: false,
                limit: None,
                offset: None,
            },
        )
        .await
        .expect("posts search falls back instead of 500");
        assert_eq!(posts.posts.len(), 1);
        assert!(posts.posts[0].media.is_empty());
        assert_eq!(posts.posts[0].author.icon_url, None);

        let users = search(
            &deps,
            UserId(1),
            SearchCommand {
                query: "山田".into(),
                tab: SearchTab::Users,
                filter: PostFilter::default(),
                record_history: false,
                limit: None,
                offset: None,
            },
        )
        .await
        .expect("users search falls back instead of 500");
        assert_eq!(users.users.len(), 1);
        assert_eq!(users.users[0].icon_url, None);

        let events = search(
            &deps,
            UserId(1),
            SearchCommand {
                query: "図書館".into(),
                tab: SearchTab::Events,
                filter: PostFilter::default(),
                record_history: false,
                limit: None,
                offset: None,
            },
        )
        .await
        .expect("events search falls back instead of 500");
        assert_eq!(events.events.len(), 1);
        assert_eq!(events.events[0].cover_image_url, None);
    }

    #[tokio::test]
    async fn sd15_規定プレフィックス以外のアイコンとカバー値はそのまま返さずnoneにする() {
        let now = utc(2026, 12, 17, 4, 0);
        let mut p1 = sample_post(
            101,
            2,
            "図書館の外部アイコン投稿",
            PostVisibility::WholeCampus,
            vec![],
            3,
            utc(2026, 12, 17, 3, 0),
            vec![],
        );
        p1.author.icon_url = Some("https://example.com/author.png".into());

        let mut viewers = HashMap::new();
        viewers.insert(
            UserId(1),
            PostViewer {
                user_id: UserId(1),
                user_type: UserType::Student,
                department_id: Some(DepartmentId(1)),
            },
        );
        let deps = SearchDeps {
            search_histories: Arc::new(FakeHistoryRepo::new(vec![])),
            facilities: Arc::new(FakeFacilityQueryRepo { facilities: vec![] }),
            posts: Arc::new(FakePostQueryRepo { viewers, posts: vec![p1] }),
            users: Arc::new(FakeUserQueryRepo {
                users: vec![SearchUserItem {
                    user_id: UserId(2),
                    display_name: "山田 花子".into(),
                    user_type: UserType::Student,
                    college: None,
                    department_name: None,
                    grade: Some(2),
                    bio: None,
                    icon_url: Some("https://example.com/user.png".into()),
                }],
            }),
            schedules: Arc::new(FakeEventQueryRepo {
                schedules: vec![],
                upcoming_events: vec![],
                events: vec![],
                today_counts: HashMap::new(),
            }),
            events: Arc::new(FakeEventQueryRepo {
                schedules: vec![],
                upcoming_events: vec![],
                events: vec![
                    SearchEventItem {
                        event_id: 201,
                        event_title: "図書館外部カバーイベント".into(),
                        organizer_id: UserId(2),
                        organizer_display_name: "山田 花子".into(),
                        cover_image_url: Some("https://example.com/cover.png".into()),
                        starts_at: utc(2026, 12, 17, 7, 0),
                        ends_at: utc(2026, 12, 17, 9, 0),
                        venue_type: 1,
                        facility_name: None,
                        event_place: None,
                        event_status: 1,
                        visibility: PostVisibility::WholeCampus,
                    },
                    SearchEventItem {
                        event_id: 202,
                        event_title: "図書館別プレフィックスイベント".into(),
                        organizer_id: UserId(2),
                        organizer_display_name: "山田 花子".into(),
                        cover_image_url: Some("profiles/2/icon.png".into()),
                        starts_at: utc(2026, 12, 17, 8, 0),
                        ends_at: utc(2026, 12, 17, 10, 0),
                        venue_type: 1,
                        facility_name: None,
                        event_place: None,
                        event_status: 1,
                        visibility: PostVisibility::WholeCampus,
                    },
                ],
                today_counts: HashMap::new(),
            }),
            media_storage: Arc::new(FakeMediaStorage {
                missing_paths: vec![],
                fail_download: false,
            }),
            clock: Arc::new(FixedClock(now)),
        };

        let posts = search(
            &deps,
            UserId(1),
            SearchCommand {
                query: "図書館".into(),
                tab: SearchTab::Popular,
                filter: PostFilter::default(),
                record_history: false,
                limit: None,
                offset: None,
            },
        )
        .await
        .expect("posts ok");
        assert_eq!(posts.posts[0].author.icon_url, None);

        let users = search(
            &deps,
            UserId(1),
            SearchCommand {
                query: "山田".into(),
                tab: SearchTab::Users,
                filter: PostFilter::default(),
                record_history: false,
                limit: None,
                offset: None,
            },
        )
        .await
        .expect("users ok");
        assert_eq!(users.users[0].icon_url, None);

        let events = search(
            &deps,
            UserId(1),
            SearchCommand {
                query: "図書館".into(),
                tab: SearchTab::Events,
                filter: PostFilter::default(),
                record_history: false,
                limit: None,
                offset: None,
            },
        )
        .await
        .expect("events ok");
        assert_eq!(events.events[0].cover_image_url, None);
        assert_eq!(events.events[1].cover_image_url, None);
    }
}
