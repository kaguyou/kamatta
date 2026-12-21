package jp.kamatta.app.ui

// sd21 フォロー一覧画面(フォロー中/フォロワー切替・名前検索・所属絞り込み・未フォロー/相互フォロー分け・フォロー切替・ユーザープロフィール遷移)。
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import jp.kamatta.app.data.FollowUserItem
import jp.kamatta.app.data.PostFilter
import kotlinx.coroutines.launch

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun FollowListScreen(
    presenter: FollowListPresenter,
    onBack: () -> Unit,
    onOpenUserProfile: (Long) -> Unit,
    onSessionExpired: () -> Unit,
) {
    val ui by presenter.state.collectAsState()
    val scope = rememberCoroutineScope()
    var showFilterDialog by remember { mutableStateOf(false) }

    LaunchedEffect(presenter) {
        presenter.load()
    }
    LaunchedEffect(ui.sessionExpired) {
        if (ui.sessionExpired) onSessionExpired()
    }

    if (showFilterDialog) {
        var selectedCollege by remember(ui.filter) { mutableStateOf(ui.filter.college) }
        var selectedGrade by remember(ui.filter) { mutableStateOf(ui.filter.grade) }
        val colleges = remember(ui.departments) { ui.departments.map { it.college }.distinct() }
        KamattaDialog(
            title = "所属・学年で絞り込む",
            onDismiss = { showFilterDialog = false },
            confirmText = "適用",
            onConfirm = {
                showFilterDialog = false
                scope.launch {
                    presenter.applyFilter(
                        PostFilter(college = selectedCollege, grade = selectedGrade),
                    )
                }
            },
            confirmColor = KamattaColors.Primary,
            confirmTextColor = KamattaColors.TextPrimary,
            dismissText = "閉じる",
        ) {
            FieldLabel("カレッジ")
            FlowRow(
                modifier = Modifier.padding(top = 6.dp, bottom = 10.dp),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                OptionChip(
                    label = "指定なし",
                    selected = selectedCollege == null,
                    onClick = { selectedCollege = null },
                )
                colleges.take(3).forEach { col ->
                    OptionChip(
                        label = col,
                        selected = selectedCollege == col,
                        onClick = { selectedCollege = col },
                    )
                }
            }
            FieldLabel("学年")
            FlowRow(
                modifier = Modifier.padding(top = 6.dp),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                OptionChip(
                    label = "すべて",
                    selected = selectedGrade == null,
                    onClick = { selectedGrade = null },
                )
                listOf(1, 2, 3, 4).forEach { g ->
                    OptionChip(
                        label = "${g}年",
                        selected = selectedGrade == g,
                        onClick = { selectedGrade = g },
                    )
                }
            }
        }
    }

    Scaffold(
        containerColor = KamattaColors.Background,
        topBar = {
            // fragment_follow.xml: 戻る(地なし)+その人の名前
            BackTopBar(
                title = ui.targetDisplayName.ifEmpty { "フォロー一覧" },
                onBack = onBack,
                backStyle = TopBarButtonStyle.Plain,
            )
        },
    ) { innerPadding ->
        Column(modifier = Modifier.fillMaxSize().padding(innerPadding)) {
            // フォロー中 / フォロワー タブ(fragment_follow.xml)
            SegmentedTabs(
                labels = FollowListTab.entries.map { tab ->
                    val count = if (tab == FollowListTab.FOLLOWING) ui.followingCount else ui.followerCount
                    "${tab.label} $count"
                },
                selectedIndex = FollowListTab.entries.indexOf(ui.selectedTab),
                onSelect = { index -> scope.launch { presenter.selectTab(FollowListTab.entries[index]) } },
                modifier = Modifier.padding(start = 16.dp, top = 12.dp, end = 16.dp),
            )

            // 名前検索 + 絞り込みボタン(sd21-22〜29。検索はキーボードの検索キーか、欄の右端の検索ボタンで実行する)
            KamattaSearchField(
                value = ui.searchQuery,
                onValueChange = { presenter.updateSearchQuery(it) },
                placeholder = "名前で探す",
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
                keyboardActions = KeyboardActions(onSearch = { scope.launch { presenter.submitSearch() } }),
                modifier = Modifier.padding(start = 16.dp, top = 12.dp, end = 16.dp),
                trailing = {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        SearchSubmitButton(onClick = { scope.launch { presenter.submitSearch() } })
                        FilterIconButton(
                            active = ui.filter.isActive,
                            onClick = { showFilterDialog = true },
                            contentDescription = "カレッジ・学科で絞り込む",
                        )
                    }
                },
            )

            if (ui.filter.isActive) {
                // 絞り込み中の条件(btn4: 押すと外す)
                RemovableChip(
                    label = ui.filter.summaryLabel(),
                    onRemove = { scope.launch { presenter.clearFilter() } },
                    modifier = Modifier.padding(start = 16.dp, top = 8.dp, end = 16.dp),
                )
            }

            ui.errorMessage?.let {
                ErrorBanner(it, Modifier.padding(start = 16.dp, top = 8.dp, end = 16.dp))
            }

            when {
                ui.isLoading -> {
                    LoadingBox()
                }
                ui.notFound -> {
                    EmptyStateBox("ユーザーが見つかりません", Modifier.padding(16.dp))
                }
                ui.users.isEmpty() -> {
                    EmptyStateBox("該当するユーザーはいません", Modifier.padding(16.dp))
                }
                ui.selectedTab == FollowListTab.FOLLOWERS -> {
                    // sd21-12: まだフォローしていない人と相互フォローを分けて表示する
                    LazyColumn(
                        modifier = Modifier.fillMaxSize(),
                        contentPadding = PaddingValues(start = 16.dp, top = 12.dp, end = 16.dp, bottom = 16.dp),
                        verticalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        if (ui.notFollowingUsers.isNotEmpty()) {
                            item {
                                Text(
                                    text = "まだフォローしていない人 (${ui.notFollowingUsers.size}人)",
                                    fontSize = KamattaTextSize.T12,
                                    fontWeight = FontWeight.Bold,
                                    color = KamattaColors.TextSecondary,
                                    modifier = Modifier.padding(horizontal = 4.dp),
                                )
                            }
                            items(ui.notFollowingUsers, key = { "nf-${it.userId}" }) { user ->
                                FollowUserRow(
                                    user = user,
                                    highlighted = true,
                                    onClickUser = { onOpenUserProfile(user.userId) },
                                    onToggleFollow = { scope.launch { presenter.toggleFollow(user.userId) } },
                                )
                            }
                        }
                        if (ui.mutualUsers.isNotEmpty()) {
                            item {
                                Spacer(modifier = Modifier.height(4.dp))
                                Text(
                                    text = "相互フォロー (${ui.mutualUsers.size}人)",
                                    fontSize = KamattaTextSize.T12,
                                    fontWeight = FontWeight.Bold,
                                    color = KamattaColors.TextSecondary,
                                    modifier = Modifier.padding(horizontal = 4.dp),
                                )
                            }
                            items(ui.mutualUsers, key = { "m-${it.userId}" }) { user ->
                                FollowUserRow(
                                    user = user,
                                    highlighted = false,
                                    onClickUser = { onOpenUserProfile(user.userId) },
                                    onToggleFollow = { scope.launch { presenter.toggleFollow(user.userId) } },
                                )
                            }
                        }
                        if (ui.otherUsers.isNotEmpty()) {
                            item {
                                Spacer(modifier = Modifier.height(4.dp))
                                Text(
                                    text = "その他 (${ui.otherUsers.size}人)",
                                    fontSize = KamattaTextSize.T12,
                                    fontWeight = FontWeight.Bold,
                                    color = KamattaColors.TextSecondary,
                                    modifier = Modifier.padding(horizontal = 4.dp),
                                )
                            }
                            items(ui.otherUsers, key = { "o-${it.userId}" }) { user ->
                                FollowUserRow(
                                    user = user,
                                    highlighted = false,
                                    onClickUser = { onOpenUserProfile(user.userId) },
                                    onToggleFollow = { scope.launch { presenter.toggleFollow(user.userId) } },
                                )
                            }
                        }
                    }
                }
                else -> {
                    LazyColumn(
                        modifier = Modifier.fillMaxSize(),
                        contentPadding = PaddingValues(start = 16.dp, top = 12.dp, end = 16.dp, bottom = 16.dp),
                        verticalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        items(ui.users, key = { "fl-${it.userId}" }) { user ->
                            FollowUserRow(
                                user = user,
                                highlighted = false,
                                onClickUser = { onOpenUserProfile(user.userId) },
                                onToggleFollow = { scope.launch { presenter.toggleFollow(user.userId) } },
                            )
                        }
                    }
                }
            }
        }
    }
}

/** 1 人分の行(fragment_follow.xml: アバター 44・名前 14sp 太字・所属 12sp、右に「フォローする」(r10・高さ 36)/「フォロー中」(白・border_strong))。 */
@Composable
private fun FollowUserRow(
    user: FollowUserItem,
    highlighted: Boolean,
    onClickUser: () -> Unit,
    onToggleFollow: () -> Unit,
) {
    // まだフォローしていない人は bg_r16_primary_container_line_avatar、それ以外は bg_r16_white_line_border
    KamattaCard(
        background = if (highlighted) KamattaColors.PrimaryContainer else KamattaColors.White,
        borderColor = if (highlighted) KamattaColors.Avatar else KamattaColors.Border,
        onClick = onClickUser,
    ) {
        Row(
            modifier = Modifier.fillMaxWidth().padding(start = 14.dp, top = 10.dp, end = 12.dp, bottom = 11.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            UserAvatar(
                iconUrl = user.iconUrl,
                displayName = user.displayName,
                size = 44.dp,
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
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.weight(1f, fill = false),
                    )
                    if (user.isStaff) {
                        // bg_r8_saturday_blue(fragment_profile_other_staff.xml)
                        StatusBadge("教職員", KamattaColors.SaturdayBlue, KamattaColors.White, cornerRadius = 8.dp)
                    }
                    if (user.isMutual) {
                        // bg_r8_success_container
                        StatusBadge("相互", KamattaColors.SuccessContainer, KamattaColors.Success, cornerRadius = 8.dp)
                    }
                }
                if (!user.isStaff) {
                    user.affiliationLabel()?.let { aff ->
                        Text(
                            text = aff,
                            fontSize = KamattaTextSize.T12,
                            color = KamattaColors.TextSecondary,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }
            }
            if (!user.isSelf) {
                Spacer(modifier = Modifier.width(12.dp))
                KamattaButton(
                    text = if (user.isFollowing) "フォロー中" else "フォローする",
                    onClick = onToggleFollow,
                    style = if (user.isFollowing) KamattaButtonStyle.Outlined else KamattaButtonStyle.Primary,
                    size = KamattaButtonSize.Small,
                )
            }
        }
    }
}
