package jp.kamatta.app.ui

// sd15 検索画面(検索前の発見画面 + 検索結果画面)。
// レイアウト参照: docs/references/android-layout/.../fragment_search_discover.xml・fragment_search_results.xml
import androidx.compose.foundation.BorderStroke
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
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import jp.kamatta.app.data.NextScheduleItem
import jp.kamatta.app.data.PostFilter
import jp.kamatta.app.data.SearchEventItem
import jp.kamatta.app.data.SearchFacilityItem
import jp.kamatta.app.data.SearchTab
import jp.kamatta.app.data.SearchUserItem
import jp.kamatta.app.util.formatJstMonthDayTime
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
        Surface(color = KamattaColors.Surface, modifier = Modifier.fillMaxWidth()) {
            Column(modifier = Modifier.padding(horizontal = 16.dp, vertical = 10.dp)) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    if (state.isShowingResults) {
                        TextButton(
                            onClick = { scope.launch { presenter.backToDiscover() } },
                            contentPadding = PaddingValues(horizontal = 8.dp, vertical = 4.dp),
                        ) {
                            Text("戻る", fontWeight = FontWeight.Bold, color = KamattaColors.TextPrimary)
                        }
                    }
                    OutlinedTextField(
                        value = state.queryInput,
                        onValueChange = presenter::updateQueryInput,
                        placeholder = {
                            Text(
                                text = "人・場所・授業・イベントを検索",
                                fontSize = 13.sp,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        },
                        singleLine = true,
                        modifier = Modifier.weight(1f),
                    )
                    Button(
                        onClick = { scope.launch { presenter.submitSearch() } },
                        colors = ButtonDefaults.buttonColors(
                            containerColor = KamattaColors.Primary,
                            contentColor = KamattaColors.TextPrimary,
                        ),
                        contentPadding = PaddingValues(horizontal = 12.dp, vertical = 10.dp),
                    ) {
                        Text("検索", fontWeight = FontWeight.Bold, fontSize = 13.sp)
                    }
                }
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(top = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    OutlinedButton(
                        onClick = { onOpenFilter(state.filter) },
                        contentPadding = PaddingValues(horizontal = 12.dp, vertical = 4.dp),
                    ) {
                        val label = if (state.filter.isActive) {
                            "絞り込み: ${state.filter.summaryLabel()}"
                        } else {
                            "絞り込み"
                        }
                        Text(label, fontSize = 12.sp, color = KamattaColors.TextPrimary)
                    }
                    if (state.filter.isActive) {
                        TextButton(onClick = { scope.launch { presenter.applyFilter(PostFilter()) } }) {
                            Text("条件解除", fontSize = 12.sp, color = KamattaColors.TextSecondary)
                        }
                    }
                }
            }
        }
        HorizontalDivider(color = KamattaColors.Border)

        state.errorMessage?.let { msg ->
            Surface(
                color = KamattaColors.ErrorContainer,
                modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp),
                shape = RoundedCornerShape(10.dp),
            ) {
                Text(
                    text = msg,
                    color = KamattaColors.ErrorDark,
                    fontSize = 13.sp,
                    modifier = Modifier.padding(12.dp),
                )
            }
        }
        state.infoMessage?.let { msg ->
            Surface(
                color = KamattaColors.PrimaryContainer,
                modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp),
                shape = RoundedCornerShape(10.dp),
            ) {
                Text(
                    text = msg,
                    color = KamattaColors.OnPrimaryContainer,
                    fontSize = 13.sp,
                    modifier = Modifier.padding(12.dp),
                )
            }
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
        Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
            CircularProgressIndicator()
        }
        return
    }

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(16.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        // 最近の検索チップ(sd15-3〜5)
        if (state.recentKeywords.isNotEmpty()) {
            item {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(
                        text = "最近の検索",
                        fontSize = 14.sp,
                        fontWeight = FontWeight.Bold,
                        color = KamattaColors.TextPrimary,
                    )
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        state.recentKeywords.forEach { keyword ->
                            Surface(
                                shape = RoundedCornerShape(16.dp),
                                color = KamattaColors.Surface,
                                border = BorderStroke(1.dp, KamattaColors.Border),
                                modifier = Modifier.clickable { onClickKeyword(keyword) },
                            ) {
                                Text(
                                    text = keyword,
                                    fontSize = 12.sp,
                                    color = KamattaColors.TextSecondary,
                                    modifier = Modifier.padding(horizontal = 13.dp, vertical = 7.dp),
                                )
                            }
                        }
                    }
                }
            }
        }

        // いま学内で話題(sd15-6〜8)
        item {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text(
                        text = "いま学内で話題",
                        fontSize = 14.sp,
                        fontWeight = FontWeight.Bold,
                        color = KamattaColors.TextPrimary,
                    )
                    TextButton(onClick = onRefresh) {
                        Text("更新", fontSize = 12.sp, color = KamattaColors.TextSecondary)
                    }
                }
                Surface(
                    shape = RoundedCornerShape(16.dp),
                    color = KamattaColors.Surface,
                    border = BorderStroke(1.dp, KamattaColors.Border),
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    if (state.trending.isEmpty()) {
                        Text(
                            text = "話題のキーワードはまだありません",
                            fontSize = 13.sp,
                            color = KamattaColors.TextSecondary,
                            modifier = Modifier.padding(16.dp),
                        )
                    } else {
                        Column {
                            state.trending.forEachIndexed { idx, item ->
                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .clickable { onClickKeyword(item.keyword) }
                                        .padding(horizontal = 14.dp, vertical = 12.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    Text(
                                        text = "${idx + 1}",
                                        fontSize = 14.sp,
                                        fontWeight = FontWeight.Bold,
                                        color = KamattaColors.OnPrimaryContainer,
                                        modifier = Modifier.width(24.dp),
                                    )
                                    Text(
                                        text = item.keyword,
                                        fontSize = 14.sp,
                                        color = KamattaColors.TextPrimary,
                                        modifier = Modifier.weight(1f),
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                    Text(
                                        text = "${item.postCount}件",
                                        fontSize = 12.sp,
                                        color = KamattaColors.TextSecondary,
                                    )
                                }
                                if (idx < state.trending.lastIndex) {
                                    HorizontalDivider(color = KamattaColors.Border)
                                }
                            }
                        }
                    }
                }
            }
        }

        // 次の予定(product-specs/検索.md: 無ければこの欄を出さない)
        state.nextSchedule?.let { next ->
            item {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(
                        text = "次の予定",
                        fontSize = 14.sp,
                        fontWeight = FontWeight.Bold,
                        color = KamattaColors.TextPrimary,
                    )
                    Surface(
                        shape = RoundedCornerShape(16.dp),
                        color = KamattaColors.Surface,
                        border = BorderStroke(1.dp, KamattaColors.Border),
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Row(
                            modifier = Modifier.padding(14.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    text = if (next.allDay) "終日" else formatJstMonthDayTime(next.startsAt),
                                    fontSize = 12.sp,
                                    color = KamattaColors.OnPrimaryContainer,
                                    fontWeight = FontWeight.Bold,
                                )
                                Spacer(modifier = Modifier.height(2.dp))
                                Text(
                                    text = next.title,
                                    fontSize = 14.sp,
                                    fontWeight = FontWeight.Bold,
                                    color = KamattaColors.TextPrimary,
                                )
                                next.place?.takeIf { it.isNotBlank() }?.let { place ->
                                    Text(
                                        text = place,
                                        fontSize = 12.sp,
                                        color = KamattaColors.TextSecondary,
                                    )
                                }
                            }
                            Spacer(modifier = Modifier.width(12.dp))
                            Button(
                                onClick = { onOpenNextSchedule(next) },
                                colors = ButtonDefaults.buttonColors(
                                    containerColor = KamattaColors.Primary,
                                    contentColor = KamattaColors.TextPrimary,
                                ),
                                contentPadding = PaddingValues(horizontal = 14.dp, vertical = 8.dp),
                            ) {
                                Text("見る", fontSize = 13.sp, fontWeight = FontWeight.Bold)
                            }
                        }
                    }
                }
            }
        }
    }
}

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
        // タブ切替(人気 / 最新 / ユーザー / イベント)
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp, vertical = 10.dp),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            SearchTab.entries.forEach { tab ->
                val selected = state.selectedTab == tab
                Surface(
                    shape = RoundedCornerShape(10.dp),
                    color = if (selected) KamattaColors.Primary else KamattaColors.Surface,
                    border = BorderStroke(1.dp, KamattaColors.Border),
                    modifier = Modifier
                        .weight(1f)
                        .clickable { onSelectTab(tab) },
                ) {
                    Box(
                        modifier = Modifier.padding(vertical = 8.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        Text(
                            text = tab.label,
                            fontSize = 12.sp,
                            fontWeight = FontWeight.Bold,
                            color = if (selected) KamattaColors.TextPrimary else KamattaColors.TextSecondary,
                            maxLines = 1,
                        )
                    }
                }
            }
        }

        if (state.isLoading) {
            Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                CircularProgressIndicator()
            }
            return
        }

        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(horizontal = 16.dp, vertical = 8.dp),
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

@Composable
private fun SearchFacilityCard(facility: SearchFacilityItem) {
    Surface(
        shape = RoundedCornerShape(16.dp),
        color = KamattaColors.Surface,
        border = BorderStroke(1.dp, KamattaColors.Border),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Column(modifier = Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Text(
                    text = facility.facilityName,
                    fontSize = 16.sp,
                    fontWeight = FontWeight.Bold,
                    color = KamattaColors.TextPrimary,
                )
                Text(
                    text = facility.locationLabel(),
                    fontSize = 12.sp,
                    color = KamattaColors.TextSecondary,
                )
            }
            facility.congestion?.let { c ->
                val label = c.currentLevelLabel ?: "データなし"
                Text(
                    text = "いまの混雑: $label (${c.totalVotes}件)",
                    fontSize = 13.sp,
                    fontWeight = FontWeight.Bold,
                    color = KamattaColors.OnPrimaryContainer,
                )
            }
            if (facility.todayEventCount > 0) {
                Text(
                    text = "今日のイベント ${facility.todayEventCount}件",
                    fontSize = 12.sp,
                    color = KamattaColors.TextSecondary,
                )
            }
        }
    }
}

@Composable
private fun SearchUserCard(
    user: SearchUserItem,
    onClick: () -> Unit,
    onStartDm: () -> Unit,
) {
    Surface(
        onClick = onClick,
        shape = RoundedCornerShape(16.dp),
        color = KamattaColors.Surface,
        border = BorderStroke(1.dp, KamattaColors.Border),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Row(
            modifier = Modifier.padding(14.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            UserAvatar(
                iconUrl = user.iconUrl,
                displayName = user.displayName,
                size = 40.dp,
                fontSize = 15.sp,
            )
            Spacer(modifier = Modifier.width(12.dp))
            Column(modifier = Modifier.weight(1f)) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    Text(
                        text = user.displayName,
                        fontSize = 14.sp,
                        fontWeight = FontWeight.Bold,
                        color = KamattaColors.TextPrimary,
                    )
                    if (user.isStaff) {
                        Surface(
                            shape = RoundedCornerShape(6.dp),
                            color = KamattaColors.PrimaryContainer,
                        ) {
                            Text(
                                text = "教職員",
                                fontSize = 11.sp,
                                fontWeight = FontWeight.Bold,
                                color = KamattaColors.OnPrimaryContainer,
                                modifier = Modifier.padding(horizontal = 6.dp, vertical = 2.dp),
                            )
                        }
                    }
                }
                user.affiliationLabel()?.let {
                    Text(text = it, fontSize = 12.sp, color = KamattaColors.TextSecondary)
                }
                user.bio?.takeIf { it.isNotBlank() }?.let {
                    Text(
                        text = it,
                        fontSize = 12.sp,
                        color = KamattaColors.TextSecondary,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
            Spacer(modifier = Modifier.width(8.dp))
            OutlinedButton(
                onClick = onStartDm,
                contentPadding = PaddingValues(horizontal = 10.dp, vertical = 6.dp),
            ) {
                Text("DM", fontSize = 12.sp, fontWeight = FontWeight.Bold)
            }
        }
    }
}

@Composable
private fun SearchEventCard(
    event: SearchEventItem,
    onClick: () -> Unit,
) {
    Surface(
        onClick = onClick,
        shape = RoundedCornerShape(16.dp),
        color = KamattaColors.Surface,
        border = BorderStroke(1.dp, KamattaColors.Border),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Column(modifier = Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            val coverUrl = resolveMediaUrl(LocalApiBaseUrl.current, event.coverImageUrl)
            if (coverUrl != null) {
                KamattaAsyncImage(
                    model = coverUrl,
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
                    Surface(
                        shape = RoundedCornerShape(6.dp),
                        color = KamattaColors.ErrorContainer,
                    ) {
                        Text(
                            text = "中止",
                            fontSize = 11.sp,
                            fontWeight = FontWeight.Bold,
                            color = KamattaColors.ErrorDark,
                            modifier = Modifier.padding(horizontal = 6.dp, vertical = 2.dp),
                        )
                    }
                }
                Text(
                    text = event.eventTitle,
                    fontSize = 15.sp,
                    fontWeight = FontWeight.Bold,
                    color = KamattaColors.TextPrimary,
                )
            }
            Text(
                text = "${formatJstMonthDayTime(event.startsAt)} 〜 ${formatJstMonthDayTime(event.endsAt)}",
                fontSize = 12.sp,
                color = KamattaColors.OnPrimaryContainer,
            )
            Text(
                text = "${event.placeLabel()} ・ 主催: ${event.organizerDisplayName}",
                fontSize = 12.sp,
                color = KamattaColors.TextSecondary,
            )
        }
    }
}

@Composable
private fun EmptySearchMessage(text: String) {
    Box(
        modifier = Modifier.fillMaxWidth().padding(vertical = 32.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(text = text, fontSize = 13.sp, color = KamattaColors.TextSecondary)
    }
}
