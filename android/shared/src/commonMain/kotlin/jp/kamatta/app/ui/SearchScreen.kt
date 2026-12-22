package jp.kamatta.app.ui

// sd15 検索画面(検索前の発見画面 + 検索結果画面)。
// レイアウト参照: docs/references/android-layout/.../fragment_search_discover.xml・fragment_search_results.xml
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.Text
import androidx.compose.material3.minimumInteractiveComponentSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import jp.kamatta.app.data.NextScheduleItem
import jp.kamatta.app.data.PostFilter
import jp.kamatta.app.data.SearchEventItem
import jp.kamatta.app.data.SearchFacilityItem
import jp.kamatta.app.data.SearchTab
import jp.kamatta.app.data.SearchUserItem
import jp.kamatta.app.generated.resources.Res
import jp.kamatta.app.generated.resources.ic_back
import jp.kamatta.app.generated.resources.ic_calendar_18
import jp.kamatta.app.generated.resources.ic_search_18
import jp.kamatta.app.generated.resources.ic_shape_07fcb
import jp.kamatta.app.generated.resources.ic_shape_9af28
import jp.kamatta.app.util.formatHourMinute
import jp.kamatta.app.util.formatJstMonthDayTime
import jp.kamatta.app.util.nowJstMinuteOfDay
import jp.kamatta.app.util.resolveMediaUrl
import kotlinx.coroutines.launch

@Composable
fun SearchScreen(
    presenter: SearchPresenter,
    onOpenPostDetail: (Long) -> Unit,
    onOpenUserProfile: (Long) -> Unit,
    onOpenEventDetail: (Long) -> Unit,
    onReportPost: (Long) -> Unit,
    onStartDm: (Long) -> Unit,
    onOpenFilter: (PostFilter) -> Unit,
    onOpenNextSchedule: (NextScheduleItem) -> Unit,
    onSessionExpired: () -> Unit,
) {
    val state by presenter.state.collectAsState()
    val scope = rememberCoroutineScope()

    LaunchedEffect(presenter) {
        if (!state.isShowingResults && state.recentKeywords.isEmpty() && state.trending.isEmpty()) {
            presenter.loadDiscover()
        }
    }

    LaunchedEffect(state.sessionExpired) {
        if (state.sessionExpired) onSessionExpired()
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(KamattaColors.Background),
    ) {
        // 検索バー領域
        if (!state.isShowingResults) {
            // fragment_search_discover.xml: 丸いプロフィール・「検索」・通知ベル
            MainTopBar("検索")
            KamattaSearchField(
                value = state.queryInput,
                onValueChange = presenter::updateQueryInput,
                placeholder = "人・場所・授業・イベントを検索",
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
                keyboardActions = KeyboardActions(onSearch = { scope.launch { presenter.submitSearch() } }),
                modifier = Modifier.padding(start = 16.dp, top = 12.dp, end = 16.dp),
                trailing = {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        // キーボードの検索キーと同じ検索(レビュー対応: 見える検索ボタン)
                        SearchSubmitButton(onClick = { scope.launch { presenter.submitSearch() } })
                        FilterIconButton(
                            active = state.filter.isActive,
                            onClick = { onOpenFilter(state.filter) },
                            contentDescription = "検索条件を絞り込む",
                        )
                    }
                },
            )
        } else {
            // fragment_search_results.xml: 戻る(地なし)+角丸の検索欄(background の地)+絞り込み
            SearchResultsTopBar(
                query = state.queryInput,
                onQueryChange = presenter::updateQueryInput,
                onSubmit = { scope.launch { presenter.submitSearch() } },
                onBack = { scope.launch { presenter.backToDiscover() } },
                filterActive = state.filter.isActive,
                onOpenFilter = { onOpenFilter(state.filter) },
            )
        }
        if (!state.isShowingResults && !state.isLoading && state.recentKeywords.isNotEmpty()) {
            // 最近の検索(sd15-3〜5)。fragment_search_discover.xml btn4〜7: 検索欄のすぐ下(上 10)に、時計つきのチップを横に並べる
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState())
                    .padding(start = 16.dp, top = 10.dp, end = 16.dp),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                state.recentKeywords.forEach { keyword ->
                    SuggestionChip(
                        label = keyword,
                        onClick = { scope.launch { presenter.submitSearch(keyword) } },
                        icon = Res.drawable.ic_shape_9af28,
                    )
                }
            }
        }
        if (state.filter.isActive) {
            // 絞り込み中の条件(押すと外す)
            RemovableChip(
                label = state.filter.summaryLabel(),
                onRemove = { scope.launch { presenter.applyFilter(PostFilter()) } },
                modifier = Modifier.padding(start = 16.dp, top = 10.dp, end = 16.dp),
            )
        }

        state.errorMessage?.let { msg ->
            ErrorBanner(msg, Modifier.padding(start = 16.dp, top = 10.dp, end = 16.dp))
        }
        state.infoMessage?.let { msg ->
            InfoBanner(msg, Modifier.padding(start = 16.dp, top = 10.dp, end = 16.dp))
        }

        if (!state.isShowingResults) {
            SearchDiscoverContent(
                state = state,
                onClickKeyword = { kw -> scope.launch { presenter.submitSearch(kw) } },
                onOpenNextSchedule = onOpenNextSchedule,
                onRefresh = { scope.launch { presenter.loadDiscover() } },
            )
        } else {
            SearchResultsContent(
                state = state,
                onSelectTab = { tab -> scope.launch { presenter.selectTab(tab) } },
                onOpenPostDetail = onOpenPostDetail,
                onOpenUserProfile = { userId -> presenter.openUser(userId, onOpenUserProfile) },
                onOpenEventDetail = { eventId -> presenter.openEvent(eventId, onOpenEventDetail) },
                onReportPost = onReportPost,
                onToggleLike = { id -> scope.launch { presenter.toggleLike(id) } },
                onToggleShare = { id -> scope.launch { presenter.toggleShare(id) } },
                onVotePoll = { id, opt -> scope.launch { presenter.votePoll(id, opt) } },
                onDeletePost = { id -> scope.launch { presenter.deletePost(id) } },
                onStartDm = onStartDm,
            )
        }
    }
}

@Composable
private fun SearchDiscoverContent(
    state: SearchUiState,
    onClickKeyword: (String) -> Unit,
    onOpenNextSchedule: (NextScheduleItem) -> Unit,
    onRefresh: () -> Unit,
) {
    if (state.isLoading) {
        LoadingBox()
        return
    }

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        // fragment_search_discover.xml: スクロールの中は 16dp の余白、話題と次の予定の間は 16
        contentPadding = PaddingValues(16.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        // いま学内で話題(sd15-6〜8)
        item {
            Column {
                Row(
                    modifier = Modifier.fillMaxWidth().padding(bottom = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = "いま学内で話題",
                        fontSize = KamattaTextSize.T14,
                        fontWeight = FontWeight.Bold,
                        color = KamattaColors.TextPrimary,
                        modifier = Modifier.weight(1f),
                    )
                    // 右の「11:20 更新」(12sp・text_secondary)。押すと読み直す(以前の「更新」ボタンの役目)
                    Text(
                        text = trendingUpdatedLabel(state.discoverLoadedAtEpochSeconds),
                        fontSize = KamattaTextSize.T12,
                        color = KamattaColors.TextSecondary,
                        modifier = Modifier
                            .minimumInteractiveComponentSize()
                            .clickable(role = Role.Button, onClick = onRefresh)
                            .semantics { contentDescription = "話題を読み直す(${trendingUpdatedLabel(state.discoverLoadedAtEpochSeconds)})" },
                    )
                }
                KamattaCard {
                    if (state.trending.isEmpty()) {
                        Text(
                            text = "話題のキーワードはまだありません",
                            fontSize = KamattaTextSize.T13,
                            color = KamattaColors.TextSecondary,
                            modifier = Modifier.padding(16.dp),
                        )
                    } else {
                        // btn8〜11: 高さ 48・順位 16dp 幅(on_primary_container 太字)・言葉 14sp・件数 12sp・間は divider の線(bg_white_edge_b_2)
                        state.trending.forEachIndexed { idx, item ->
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .heightIn(min = 48.dp)
                                    .then(
                                        if (idx < state.trending.lastIndex) {
                                            Modifier.bottomBorder(KamattaColors.Divider)
                                        } else {
                                            Modifier
                                        },
                                    )
                                    .clickable { onClickKeyword(item.keyword) }
                                    .padding(horizontal = 14.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Text(
                                    text = "${idx + 1}",
                                    fontSize = KamattaTextSize.T14,
                                    fontWeight = FontWeight.Bold,
                                    color = KamattaColors.OnPrimaryContainer,
                                    textAlign = TextAlign.Center,
                                    modifier = Modifier.width(16.dp),
                                )
                                Text(
                                    text = item.keyword,
                                    fontSize = KamattaTextSize.T14,
                                    color = KamattaColors.TextPrimary,
                                    modifier = Modifier.weight(1f).padding(start = 12.dp),
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                                // 「急上昇」の札はデータが無いので出さない(#152)。件数はどの行も出す
                                Text(
                                    text = "${item.postCount}件",
                                    fontSize = KamattaTextSize.T12,
                                    color = KamattaColors.TextSecondary,
                                    modifier = Modifier.padding(start = 12.dp),
                                )
                            }
                        }
                    }
                }
            }
        }

        // 次の予定(product-specs/検索.md: 無ければこの欄を出さない。レイアウトの見出しは「次の授業から」だが、
        // 仕様は授業に限らない次の予定なので「次の予定」のまま。2 行目の「質問 3件・資料の共有 1件」はデータが無い(#152))
        state.nextSchedule?.let { next ->
            item {
                Column {
                    Text(
                        text = "次の予定",
                        fontSize = KamattaTextSize.T14,
                        fontWeight = FontWeight.Bold,
                        color = KamattaColors.TextPrimary,
                        modifier = Modifier.padding(bottom = 8.dp),
                    )
                    KamattaCard {
                        Row(
                            modifier = Modifier.padding(horizontal = 15.dp, vertical = 13.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            // fragment_search_discover.xml: 40dp の primary_container の箱に ic_shape_07fcb
                            Box(
                                modifier = Modifier
                                    .size(40.dp)
                                    .clip(RoundedCornerShape(12.dp))
                                    .background(KamattaColors.PrimaryContainer),
                                contentAlignment = Alignment.Center,
                            ) {
                                KamattaIcon(Res.drawable.ic_shape_07fcb, null, 20.dp, KamattaColors.OnPrimaryContainer)
                            }
                            Column(modifier = Modifier.weight(1f).padding(start = 12.dp)) {
                                Text(
                                    text = next.title,
                                    fontSize = KamattaTextSize.T14,
                                    fontWeight = FontWeight.Bold,
                                    color = KamattaColors.TextPrimary,
                                )
                                Text(
                                    text = nextScheduleSubtitle(next),
                                    fontSize = KamattaTextSize.T12,
                                    color = KamattaColors.TextSecondary,
                                )
                            }
                            Spacer(modifier = Modifier.width(12.dp))
                            // btn12: 「見る」(bg_r10_primary・高さ 40・左右 14・13sp 太字・c_000000)
                            Box(
                                modifier = Modifier
                                    .minimumInteractiveComponentSize()
                                    .heightIn(min = 40.dp)
                                    .clip(RoundedCornerShape(10.dp))
                                    .background(KamattaColors.Primary)
                                    .clickable(role = Role.Button) { onOpenNextSchedule(next) }
                                    .padding(horizontal = 14.dp),
                                contentAlignment = Alignment.Center,
                            ) {
                                Text(
                                    text = "見る",
                                    fontSize = KamattaTextSize.T13,
                                    fontWeight = FontWeight.Bold,
                                    color = KamattaColors.C000000,
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}

/** 話題の見出しの右(fragment_search_discover.xml「11:20 更新」)。読み込んだ時刻を日本時間の HH:mm で。まだなら「更新」。 */
internal fun trendingUpdatedLabel(loadedAtEpochSeconds: Long?): String {
    if (loadedAtEpochSeconds == null) return "更新"
    val minuteOfDay = nowJstMinuteOfDay(loadedAtEpochSeconds)
    return "${formatHourMinute(minuteOfDay / 60, minuteOfDay % 60)} 更新"
}

/** 次の予定の 2 行目(終日なら「終日」、それ以外は日本時間の `M/d HH:mm`。場所があれば「 · 場所」を足す)。 */
internal fun nextScheduleSubtitle(next: NextScheduleItem): String {
    val time = if (next.allDay) "終日" else formatJstMonthDayTime(next.startsAt)
    val place = next.place?.takeIf { it.isNotBlank() }
    return if (place != null) "$time · $place" else time
}

/**
 * 施設の「いまの混雑」の棒で塗る数(fragment_search_results.xml の棒)。混雑度は 3 段(1 空いている〜3 混雑)なので 3 本の棒にし、
 * 段の数だけ塗る(レイアウトは 5 本: #151)。まだ集計が無ければ 0。
 */
internal fun congestionBarFilled(level: Int?): Int = (level ?: 0).coerceIn(0, CONGESTION_BAR_COUNT)

internal const val CONGESTION_BAR_COUNT = 3

@Composable
private fun SearchResultsContent(
    state: SearchUiState,
    onSelectTab: (SearchTab) -> Unit,
    onOpenPostDetail: (Long) -> Unit,
    onOpenUserProfile: (Long) -> Unit,
    onOpenEventDetail: (Long) -> Unit,
    onReportPost: (Long) -> Unit,
    onToggleLike: (Long) -> Unit,
    onToggleShare: (Long) -> Unit,
    onVotePoll: (Long, Int) -> Unit,
    onDeletePost: (Long) -> Unit,
    onStartDm: (Long) -> Unit,
) {
    Column(modifier = Modifier.fillMaxSize()) {
        // タブ切替(人気 / 最新 / ユーザー / イベント。fragment_search_results.xml btn4〜6)
        SegmentedTabs(
            labels = SearchTab.entries.map { it.label },
            selectedIndex = SearchTab.entries.indexOf(state.selectedTab),
            onSelect = { index -> onSelectTab(SearchTab.entries[index]) },
            modifier = Modifier.padding(start = 16.dp, top = 12.dp, end = 16.dp),
        )

        if (state.isLoading) {
            LoadingBox()
            return
        }

        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(start = 16.dp, top = 12.dp, end = 16.dp, bottom = 16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            when (state.selectedTab) {
                SearchTab.POPULAR, SearchTab.LATEST -> {
                    // sd15-30: 施設に一致した場合は先頭に表示する
                    items(state.facilities, key = { "facility-${it.facilityId}" }) { facility ->
                        SearchFacilityCard(facility)
                    }
                    if (state.posts.isEmpty() && state.facilities.isEmpty()) {
                        item {
                            EmptySearchMessage("「${state.activeKeyword}」に一致する投稿は見つかりませんでした")
                        }
                    } else {
                        items(state.posts, key = { "post-${it.postId}" }) { post ->
                            PostCard(
                                post = post,
                                onClick = { onOpenPostDetail(post.postId) },
                                onClickAuthor = onOpenUserProfile,
                                onToggleLike = { onToggleLike(post.postId) },
                                onToggleShare = { onToggleShare(post.postId) },
                                onClickComment = { onOpenPostDetail(post.postId) },
                                onVotePoll = { opt -> onVotePoll(post.postId, opt) },
                                onDeleteConfirmed = if (post.canDelete) {
                                    { onDeletePost(post.postId) }
                                } else {
                                    null
                                },
                                onReport = if (!post.canDelete) {
                                    { onReportPost(post.postId) }
                                } else {
                                    null
                                },
                            )
                        }
                    }
                }
                SearchTab.USERS -> {
                    if (state.users.isEmpty()) {
                        item {
                            EmptySearchMessage("「${state.activeKeyword}」に一致するユーザーは見つかりませんでした")
                        }
                    } else {
                        items(state.users, key = { "user-${it.userId}" }) { user ->
                            SearchUserCard(
                                user = user,
                                onClick = { onOpenUserProfile(user.userId) },
                                onStartDm = { onStartDm(user.userId) },
                            )
                        }
                    }
                }
                SearchTab.EVENTS -> {
                    if (state.events.isEmpty()) {
                        item {
                            EmptySearchMessage("「${state.activeKeyword}」に一致するイベントは見つかりませんでした")
                        }
                    } else {
                        items(state.events, key = { "event-${it.eventId}" }) { ev ->
                            SearchEventCard(
                                event = ev,
                                onClick = { onOpenEventDetail(ev.eventId) },
                            )
                        }
                    }
                }
            }
        }
    }
}

/** 検索結果のトップバー(fragment_search_results.xml: 戻る(地なし)・角丸 12 の background の検索欄・絞り込み)。 */
@Composable
private fun SearchResultsTopBar(
    query: String,
    onQueryChange: (String) -> Unit,
    onSubmit: () -> Unit,
    onBack: () -> Unit,
    filterActive: Boolean,
    onOpenFilter: () -> Unit,
) {
    KamattaTopBarContainer {
        TopBarIconButton(
            icon = Res.drawable.ic_back,
            contentDescription = "戻る",
            onClick = onBack,
            style = TopBarButtonStyle.Plain,
            modifier = Modifier.offset(x = (-8).dp),
        )
        BasicTextField(
            value = query,
            onValueChange = onQueryChange,
            singleLine = true,
            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
            keyboardActions = KeyboardActions(onSearch = { onSubmit() }),
            textStyle = LocalTextStyle.current.copy(fontSize = KamattaTextSize.T15, color = KamattaColors.TextPrimary),
            cursorBrush = SolidColor(KamattaColors.OnPrimaryContainer),
            modifier = Modifier.weight(1f).semantics { contentDescription = "検索キーワード" },
            decorationBox = { inner ->
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .heightIn(min = 44.dp)
                        .clip(RoundedCornerShape(12.dp))
                        .background(KamattaColors.Background)
                        .padding(start = 12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    KamattaIcon(Res.drawable.ic_search_18, null, 18.dp, KamattaColors.TextSecondary)
                    Box(Modifier.weight(1f).padding(start = 10.dp)) { inner() }
                    SearchSubmitButton(onClick = onSubmit)
                    FilterIconButton(
                        active = filterActive,
                        onClick = onOpenFilter,
                        contentDescription = "検索結果を絞り込む",
                    )
                }
            },
        )
    }
}

/**
 * 施設に一致したときの先頭のカード(fragment_search_results.xml: 名前 18sp 太字・右に場所 12sp、「いまの混雑」と段の文字、
 * 混雑の棒、今日のイベントの数)。「開館中」の札と「徒歩4分 · 21:00まで」はデータが無いので出さない(#152)。
 */
@Composable
private fun SearchFacilityCard(facility: SearchFacilityItem) {
    KamattaCard {
        Column(modifier = Modifier.padding(start = 14.dp, top = 12.dp, end = 14.dp, bottom = 14.dp)) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = facility.facilityName,
                    fontSize = KamattaTextSize.T18,
                    fontWeight = FontWeight.Bold,
                    color = KamattaColors.TextPrimary,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f),
                )
                Text(
                    text = facility.locationLabel(),
                    fontSize = KamattaTextSize.T12,
                    color = KamattaColors.TextSecondary,
                    modifier = Modifier.padding(start = 8.dp),
                )
            }
            facility.congestion?.let { c ->
                val levelColor = congestionLevelColor(c.currentLevel)
                Row(modifier = Modifier.fillMaxWidth().padding(top = 12.dp)) {
                    Text(
                        text = "いまの混雑",
                        fontSize = KamattaTextSize.T13,
                        color = KamattaColors.TextPrimary,
                        modifier = Modifier.weight(1f),
                    )
                    Text(
                        text = c.currentLevelLabel?.let { "$it (${c.totalVotes}件)" } ?: "データなし",
                        fontSize = KamattaTextSize.T13,
                        fontWeight = FontWeight.Bold,
                        color = levelColor,
                    )
                }
                // 棒(高さ 8・角丸 4・間 4。塗るのは段の数、残りは border)
                val filled = congestionBarFilled(c.currentLevel)
                Row(
                    modifier = Modifier.fillMaxWidth().padding(top = 6.dp),
                    horizontalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    repeat(CONGESTION_BAR_COUNT) { i ->
                        Box(
                            modifier = Modifier
                                .weight(1f)
                                .height(8.dp)
                                .clip(RoundedCornerShape(4.dp))
                                .background(if (i < filled) levelColor else KamattaColors.Border),
                        )
                    }
                }
            }
            if (facility.todayEventCount > 0) {
                // fragment_search_results.xml btn7 は primary_container のボタンだが、押した先が図 sd15 に無いので文字だけにする(#151)
                Row(
                    modifier = Modifier.padding(top = 12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    KamattaIcon(Res.drawable.ic_calendar_18, null, 18.dp, KamattaColors.OnPrimaryContainer)
                    Spacer(Modifier.width(6.dp))
                    Text(
                        text = "今日のイベント ${facility.todayEventCount}",
                        fontSize = KamattaTextSize.T14,
                        fontWeight = FontWeight.Bold,
                        color = KamattaColors.OnPrimaryContainer,
                    )
                }
            }
        }
    }
}

/** 混雑の段の色(空いている=c_2f9e5b の棒・success の文字に近い緑、やや混雑=c_7a5200、混雑=error_dark。学内マップと同じ並び)。 */
private fun congestionLevelColor(level: Int?): Color = when (level) {
    1 -> KamattaColors.C2F9E5B
    2 -> KamattaColors.C7A5200
    3 -> KamattaColors.ErrorDark
    else -> KamattaColors.TextSecondary
}

@Composable
private fun SearchUserCard(
    user: SearchUserItem,
    onClick: () -> Unit,
    onStartDm: () -> Unit,
) {
    KamattaCard(onClick = onClick) {
        Row(
            modifier = Modifier.padding(horizontal = 14.dp, vertical = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            UserAvatar(
                iconUrl = user.iconUrl,
                displayName = user.displayName,
                size = 40.dp,
            )
            Spacer(modifier = Modifier.width(12.dp))
            Column(modifier = Modifier.weight(1f)) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    Text(
                        text = user.displayName,
                        fontSize = KamattaTextSize.T14,
                        fontWeight = FontWeight.Bold,
                        color = KamattaColors.TextPrimary,
                    )
                    if (user.isStaff) {
                        StatusBadge("教職員", KamattaColors.SaturdayBlue, KamattaColors.White, cornerRadius = 8.dp)
                    }
                }
                user.affiliationLabel()?.let {
                    Text(text = it, fontSize = KamattaTextSize.T12, color = KamattaColors.TextSecondary)
                }
                user.bio?.takeIf { it.isNotBlank() }?.let {
                    Text(
                        text = it,
                        fontSize = KamattaTextSize.T12,
                        color = KamattaColors.TextSecondary,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
            Spacer(modifier = Modifier.width(8.dp))
            KamattaButton(
                text = "DM",
                onClick = onStartDm,
                style = KamattaButtonStyle.Secondary,
                size = KamattaButtonSize.Small,
            )
        }
    }
}

@Composable
private fun SearchEventCard(
    event: SearchEventItem,
    onClick: () -> Unit,
) {
    KamattaCard(onClick = onClick) {
        Column(modifier = Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            if (resolveMediaUrl(LocalApiBaseUrl.current, event.coverImageUrl) != null) {
                KamattaAsyncImage(
                    rawUrl = event.coverImageUrl,
                    contentDescription = "${event.eventTitle}のカバー画像",
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(140.dp)
                        .clip(RoundedCornerShape(10.dp)),
                )
                Spacer(modifier = Modifier.height(4.dp))
            }
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                if (event.isCanceled) {
                    StatusBadge("中止", KamattaColors.ErrorContainer, KamattaColors.ErrorDark)
                }
                Text(
                    text = event.eventTitle,
                    fontSize = KamattaTextSize.T15,
                    fontWeight = FontWeight.Bold,
                    color = KamattaColors.TextPrimary,
                )
            }
            Text(
                text = "${formatJstMonthDayTime(event.startsAt)} 〜 ${formatJstMonthDayTime(event.endsAt)}",
                fontSize = KamattaTextSize.T12,
                color = KamattaColors.OnPrimaryContainer,
            )
            Text(
                text = "${event.placeLabel()} ・ 主催: ${event.organizerDisplayName}",
                fontSize = KamattaTextSize.T12,
                color = KamattaColors.TextSecondary,
            )
        }
    }
}

@Composable
private fun EmptySearchMessage(text: String) {
    EmptyStateBox(text)
}
