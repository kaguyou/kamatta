package jp.kamatta.app.ui

// sd22 ユーザープロフィール画面(他の人のプロフィール・フォローする/フォロー中・通知ベル・投稿/イベントタブ・DM・通報・フォロー一覧へ)。
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import jp.kamatta.app.generated.resources.Res
import jp.kamatta.app.generated.resources.ic_bell_22
import jp.kamatta.app.generated.resources.ic_flag_22
import kotlinx.coroutines.launch

@Composable
fun UserProfileScreen(
    presenter: UserProfilePresenter,
    onBack: () -> Unit,
    onOpenFollowList: (Long, FollowListTab) -> Unit,
    onOpenPostDetail: (Long) -> Unit,
    onOpenEventDetail: (Long) -> Unit,
    onEditEvent: (Long) -> Unit,
    onOpenDm: (Long) -> Unit,
    onOpenReportUser: (Long) -> Unit,
    onOpenReportPost: (Long) -> Unit,
    onOpenReportEvent: (Long) -> Unit,
    onEventDeleted: () -> Unit = {},
    onSessionExpired: () -> Unit,
) {
    val ui by presenter.state.collectAsState()
    val scope = rememberCoroutineScope()

    LaunchedEffect(presenter) {
        presenter.load()
    }
    LaunchedEffect(ui.sessionExpired) {
        if (ui.sessionExpired) onSessionExpired()
    }

    Scaffold(
        containerColor = KamattaColors.Background,
        topBar = {
            // fragment_profile_other.xml: 戻る(地なし)・「プロフィール」・通報の旗
            BackTopBar(
                title = "プロフィール",
                onBack = onBack,
                backStyle = TopBarButtonStyle.Plain,
                actions = {
                    // sd22-56〜57: このユーザーを通報
                    if (ui.profile != null && !ui.isSelf) {
                        TopBarIconButton(
                            icon = Res.drawable.ic_flag_22,
                            contentDescription = "このユーザーを通報",
                            onClick = { onOpenReportUser(ui.targetUserId) },
                            style = TopBarButtonStyle.Plain,
                            tint = KamattaColors.TextSecondary,
                        )
                    }
                },
            )
        },
    ) { innerPadding ->
        val profile = ui.profile
        when {
            ui.isLoading && profile == null -> {
                LoadingBox(Modifier.padding(innerPadding))
            }
            profile == null -> {
                ErrorBanner(
                    message = if (ui.notFound) {
                        "ユーザーが見つかりません"
                    } else {
                        ui.errorMessage ?: "プロフィールを読み込めませんでした"
                    },
                    modifier = Modifier.padding(innerPadding).padding(16.dp),
                )
            }
            else -> {
                LazyColumn(
                    modifier = Modifier.fillMaxSize().padding(innerPadding),
                    contentPadding = PaddingValues(bottom = 24.dp),
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    item {
                        Column(modifier = Modifier.fillMaxWidth()) {
                            ProfileHeaderBanner(headerUrl = profile.headerUrl)
                            // 上部の帯(bg_grad_edge_b)
                            Column(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .background(profileGradient())
                                    .bottomBorder(KamattaColors.CD3E4F2)
                                    .padding(start = 16.dp, top = 16.dp, end = 16.dp, bottom = 17.dp),
                            ) {
                                Row(verticalAlignment = Alignment.CenterVertically) {
                                    UserAvatar(
                                        iconUrl = profile.iconUrl,
                                        displayName = profile.displayName,
                                        size = 72.dp,
                                        contentDescription = "${profile.displayName.ifEmpty { "ユーザー" }}のアイコン",
                                        modifier = Modifier
                                            .clip(CircleShape)
                                            .background(KamattaColors.White)
                                            .padding(3.dp),
                                    )
                                    Spacer(modifier = Modifier.width(14.dp))
                                    Column(modifier = Modifier.weight(1f)) {
                                        Row(
                                            verticalAlignment = Alignment.CenterVertically,
                                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                                        ) {
                                            Text(
                                                text = profile.displayName,
                                                fontSize = KamattaTextSize.T19,
                                                fontWeight = FontWeight.Bold,
                                                color = KamattaColors.TextPrimary,
                                            )
                                            // sd22-19: 教職員なら教職員バッジを付ける(bg_r10_saturday_blue)
                                            if (profile.isStaff) {
                                                StatusBadge("教職員", KamattaColors.SaturdayBlue, KamattaColors.White)
                                            }
                                        }
                                        if (!profile.isStaff) {
                                            profile.affiliationLabel()?.let {
                                                Text(
                                                    text = it,
                                                    fontSize = KamattaTextSize.T12,
                                                    color = KamattaColors.TextSecondary,
                                                    modifier = Modifier.padding(top = 2.dp),
                                                )
                                            }
                                        }
                                    }
                                    if (!ui.isSelf) {
                                        // sd22-17〜18・43〜53: 通知ベル(btn3: 44dp・白・border の線・ic_bell_22)
                                        Spacer(modifier = Modifier.width(14.dp))
                                        ProfileNotifyBellButton(
                                            enabled = ui.notifyEnabled,
                                            busy = ui.isTogglingNotification,
                                            contentDescription = if (ui.notifyEnabled) {
                                                "${profile.displayName}さんの投稿の通知: オン"
                                            } else {
                                                "${profile.displayName}さんの投稿の通知をオンにする"
                                            },
                                            onClick = { scope.launch { presenter.toggleNotification() } },
                                        )
                                    }
                                }
                                if (!profile.bio.isNullOrBlank()) {
                                    Text(
                                        text = profile.bio,
                                        fontSize = KamattaTextSize.T14,
                                        lineHeight = 22.5.sp,
                                        color = KamattaColors.TextPrimary,
                                        modifier = Modifier.padding(top = 12.dp),
                                    )
                                }
                            }
                        }
                    }

                    item {
                        Column(modifier = Modifier.padding(horizontal = 16.dp)) {
                            Surface(
                                shape = RoundedCornerShape(14.dp),
                                color = KamattaColors.Surface,
                                border = BorderStroke(1.dp, KamattaColors.Border),
                            ) {
                                Row(modifier = Modifier.fillMaxWidth()) {
                                    ProfileStatCell(
                                        count = profile.postCount.toString(),
                                        label = "投稿",
                                        modifier = Modifier.weight(1f),
                                        onClick = null,
                                    )
                                    // sd22-58〜59: フォロー数・フォロワー数を押す
                                    ProfileStatCell(
                                        count = profile.followingCount.toString(),
                                        label = "フォロー",
                                        modifier = Modifier.weight(1f),
                                        onClick = { onOpenFollowList(profile.userId, FollowListTab.FOLLOWING) },
                                    )
                                    ProfileStatCell(
                                        count = profile.followerCount.toString(),
                                        label = "フォロワー",
                                        modifier = Modifier.weight(1f),
                                        onClick = { onOpenFollowList(profile.userId, FollowListTab.FOLLOWERS) },
                                    )
                                }
                            }
                            if (!ui.isSelf) {
                                Spacer(modifier = Modifier.height(12.dp))
                                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                    // sd22-15〜16・26〜42: フォローする / フォロー中(btn7: primary・角丸 12・高さ 44)
                                    ProfilePrimaryButton(
                                        text = if (ui.isFollowing) "フォロー中" else "フォローする",
                                        onClick = {
                                            if (!ui.isTogglingFollow) scope.launch { presenter.toggleFollow() }
                                        },
                                        style = if (ui.isFollowing) KamattaButtonStyle.Outlined else KamattaButtonStyle.Primary,
                                        modifier = Modifier.weight(1f),
                                    )
                                    // sd22-54〜55: DM トーク画面(sd18)へ遷移する(btn8: primary_container)
                                    ProfilePrimaryButton(
                                        text = "DMを送る",
                                        onClick = { presenter.openDm(onOpenDm) },
                                        style = KamattaButtonStyle.Secondary,
                                        modifier = Modifier.weight(1f),
                                    )
                                }
                            }
                        }
                    }

                    // 投稿 / イベント タブ
                    item {
                        SegmentedTabs(
                            labels = UserProfileTab.entries.map { it.label },
                            selectedIndex = UserProfileTab.entries.indexOf(ui.selectedTab),
                            onSelect = { index -> scope.launch { presenter.selectTab(UserProfileTab.entries[index]) } },
                            modifier = Modifier.padding(horizontal = 16.dp),
                        )
                    }

                    ui.errorMessage?.let { msg ->
                        item { ErrorBanner(msg, Modifier.padding(horizontal = 16.dp)) }
                    }
                    ui.infoMessage?.let { msg ->
                        item { InfoBanner(msg, Modifier.padding(horizontal = 16.dp)) }
                    }

                    if (ui.selectedTab == UserProfileTab.EVENTS) {
                        // sd22-20〜25: そのユーザーの公開範囲内イベントを日付順に表示する
                        if (ui.isLoading && !ui.eventsLoaded) {
                            item {
                                Box(
                                    modifier = Modifier.fillMaxWidth().padding(24.dp),
                                    contentAlignment = Alignment.Center,
                                ) {
                                    CircularProgressIndicator(color = KamattaColors.Primary)
                                }
                            }
                        } else if (ui.events.isEmpty()) {
                            item {
                                EmptyStateBox("表示できるイベントはまだありません。", Modifier.padding(horizontal = 16.dp))
                            }
                        } else {
                            items(ui.events, key = { "event-${it.eventId}" }) { ev ->
                                Box(modifier = Modifier.padding(horizontal = 16.dp)) {
                                    EventCard(
                                        event = ev,
                                        onClick = { onOpenEventDetail(ev.eventId) },
                                        onToggleLike = { scope.launch { presenter.toggleEventLike(ev.eventId) } },
                                        onToggleShare = { scope.launch { presenter.toggleEventShare(ev.eventId) } },
                                        onEdit = { onEditEvent(ev.eventId) },
                                        onDeleteConfirmed = {
                                            scope.launch {
                                                if (presenter.deleteEvent(ev.eventId)) {
                                                    onEventDeleted()
                                                }
                                            }
                                        },
                                        onReport = { onOpenReportEvent(ev.eventId) },
                                    )
                                }
                            }
                        }
                    } else if (ui.posts.isEmpty()) {
                        item {
                            EmptyStateBox("投稿はまだありません。", Modifier.padding(horizontal = 16.dp))
                        }
                    } else {
                        items(ui.posts, key = { it.postId }) { post ->
                            Box(modifier = Modifier.padding(horizontal = 16.dp)) {
                                PostCard(
                                    post = post,
                                    onClick = { onOpenPostDetail(post.postId) },
                                    onToggleLike = { scope.launch { presenter.toggleLike(post.postId) } },
                                    onToggleShare = { scope.launch { presenter.toggleShare(post.postId) } },
                                    onClickComment = { onOpenPostDetail(post.postId) },
                                    onVotePoll = { so -> scope.launch { presenter.votePoll(post.postId, so) } },
                                    onReport = { onOpenReportPost(post.postId) },
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}

/** 投稿の通知ベル(fragment_profile_other.xml btn3: 44dp・角丸 12・白・border の線・ic_bell_22)。オンのときは primary_container の地。 */
@Composable
private fun ProfileNotifyBellButton(
    enabled: Boolean,
    busy: Boolean,
    contentDescription: String,
    onClick: () -> Unit,
) {
    val shape = RoundedCornerShape(12.dp)
    Box(
        modifier = Modifier
            .size(44.dp)
            .clip(shape)
            .background(if (enabled) KamattaColors.PrimaryContainer else KamattaColors.White)
            .border(1.dp, if (enabled) KamattaColors.PrimaryContainer else KamattaColors.Border, shape)
            .clickable(enabled = !busy, onClick = onClick)
            .semantics { this.contentDescription = contentDescription },
        contentAlignment = Alignment.Center,
    ) {
        KamattaIcon(
            icon = Res.drawable.ic_bell_22,
            contentDescription = null,
            size = 22.dp,
            tint = if (enabled) KamattaColors.OnPrimaryContainer else KamattaColors.TextSecondary,
        )
    }
}
