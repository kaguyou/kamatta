package jp.kamatta.app.ui

// sd22 ユーザープロフィール画面(他の人のプロフィール・フォローする/フォロー中・通知ベル・投稿/イベントタブ・DM・通報・フォロー一覧へ)。
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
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
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Scaffold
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
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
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
            Column(modifier = Modifier.background(KamattaColors.Surface)) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 12.dp, vertical = 10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        TextButton(onClick = onBack) {
                            Text("戻る", color = KamattaColors.OnPrimaryContainer, fontWeight = FontWeight.Bold)
                        }
                        Text(
                            text = "プロフィール",
                            fontSize = 18.sp,
                            fontWeight = FontWeight.Bold,
                            color = KamattaColors.TextPrimary,
                        )
                    }
                    // sd22-56〜57: このユーザーを通報
                    if (ui.profile != null && !ui.isSelf) {
                        TextButton(onClick = { onOpenReportUser(ui.targetUserId) }) {
                            Text("このユーザーを通報", color = KamattaColors.Error, fontSize = 12.sp)
                        }
                    }
                }
                HorizontalDivider(color = KamattaColors.Border)
            }
        },
    ) { innerPadding ->
        val profile = ui.profile
        when {
            ui.isLoading && profile == null -> {
                Box(
                    modifier = Modifier.fillMaxSize().padding(innerPadding),
                    contentAlignment = Alignment.Center,
                ) {
                    CircularProgressIndicator()
                }
            }
            profile == null -> {
                Box(
                    modifier = Modifier.fillMaxSize().padding(innerPadding).padding(24.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        text = if (ui.notFound) {
                            "ユーザーが見つかりません"
                        } else {
                            ui.errorMessage ?: "プロフィールを読み込めませんでした"
                        },
                        color = KamattaColors.ErrorDark,
                    )
                }
            }
            else -> {
                LazyColumn(
                    modifier = Modifier.fillMaxSize().padding(innerPadding),
                    contentPadding = PaddingValues(bottom = 24.dp),
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    item {
                        Column(
                            modifier = Modifier
                                .fillMaxWidth()
                                .background(KamattaColors.PrimaryContainer)
                                .padding(16.dp),
                        ) {
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                Box(
                                    modifier = Modifier
                                        .size(68.dp)
                                        .clip(CircleShape)
                                        .background(KamattaColors.Avatar),
                                    contentAlignment = Alignment.Center,
                                ) {
                                    Text(
                                        text = profile.displayName.take(1).ifEmpty { "?" },
                                        fontSize = 24.sp,
                                        fontWeight = FontWeight.Bold,
                                        color = KamattaColors.OnPrimaryContainer,
                                    )
                                }
                                Spacer(modifier = Modifier.width(14.dp))
                                Column(modifier = Modifier.weight(1f)) {
                                    Row(
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                                    ) {
                                        Text(
                                            text = profile.displayName,
                                            fontSize = 19.sp,
                                            fontWeight = FontWeight.Bold,
                                            color = KamattaColors.TextPrimary,
                                        )
                                        // sd22-19: 教職員なら教職員バッジを付ける
                                        if (profile.isStaff) {
                                            Surface(shape = RoundedCornerShape(6.dp), color = KamattaColors.Surface) {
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
                                    if (!profile.isStaff) {
                                        profile.affiliationLabel()?.let {
                                            Text(text = it, fontSize = 12.sp, color = KamattaColors.TextSecondary)
                                        }
                                    }
                                }
                            }
                            if (!ui.isSelf) {
                                // sd22-17〜18・43〜53: 通知ベル
                                Spacer(modifier = Modifier.height(8.dp))
                                TextButton(
                                    onClick = { scope.launch { presenter.toggleNotification() } },
                                    enabled = !ui.isTogglingNotification,
                                ) {
                                    Text(
                                        text = if (ui.notifyEnabled) {
                                            "${profile.displayName}さんの投稿の通知: オン"
                                        } else {
                                            "${profile.displayName}さんの投稿の通知をオンにする"
                                        },
                                        fontSize = 12.sp,
                                        fontWeight = if (ui.notifyEnabled) FontWeight.Bold else FontWeight.Normal,
                                        color = KamattaColors.OnPrimaryContainer,
                                    )
                                }
                            }
                            if (!profile.bio.isNullOrBlank()) {
                                Spacer(modifier = Modifier.height(6.dp))
                                Text(text = profile.bio, fontSize = 14.sp, color = KamattaColors.TextPrimary)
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
                                        label = "フォロー ›",
                                        modifier = Modifier.weight(1f),
                                        onClick = { onOpenFollowList(profile.userId, FollowListTab.FOLLOWING) },
                                    )
                                    ProfileStatCell(
                                        count = profile.followerCount.toString(),
                                        label = "フォロワー ›",
                                        modifier = Modifier.weight(1f),
                                        onClick = { onOpenFollowList(profile.userId, FollowListTab.FOLLOWERS) },
                                    )
                                }
                            }
                            if (!ui.isSelf) {
                                Spacer(modifier = Modifier.height(12.dp))
                                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                    // sd22-15〜16・26〜42: フォローする / フォロー中
                                    if (ui.isFollowing) {
                                        OutlinedButton(
                                            onClick = { scope.launch { presenter.toggleFollow() } },
                                            enabled = !ui.isTogglingFollow,
                                            modifier = Modifier.weight(1f),
                                        ) {
                                            Text("フォロー中", color = KamattaColors.TextPrimary)
                                        }
                                    } else {
                                        Button(
                                            onClick = { scope.launch { presenter.toggleFollow() } },
                                            enabled = !ui.isTogglingFollow,
                                            modifier = Modifier.weight(1f),
                                            colors = ButtonDefaults.buttonColors(
                                                containerColor = KamattaColors.Primary,
                                                contentColor = KamattaColors.TextPrimary,
                                            ),
                                        ) {
                                            Text("フォローする", fontWeight = FontWeight.Bold)
                                        }
                                    }
                                    // sd22-54〜55: DM トーク画面(sd18)へ遷移する
                                    OutlinedButton(
                                        onClick = { presenter.openDm(onOpenDm) },
                                        modifier = Modifier.weight(1f),
                                    ) {
                                        Text("DMを送る", color = KamattaColors.TextPrimary)
                                    }
                                }
                            }
                        }
                    }

                    // 投稿 / イベント タブ
                    item {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 16.dp)
                                .clip(RoundedCornerShape(12.dp))
                                .background(KamattaColors.SurfaceVariant)
                                .padding(3.dp),
                        ) {
                            UserProfileTab.entries.forEach { tab ->
                                val selected = ui.selectedTab == tab
                                Box(
                                    modifier = Modifier
                                        .weight(1f)
                                        .clip(RoundedCornerShape(10.dp))
                                        .background(if (selected) KamattaColors.Surface else KamattaColors.SurfaceVariant)
                                        .clickable { scope.launch { presenter.selectTab(tab) } }
                                        .padding(vertical = 10.dp),
                                    contentAlignment = Alignment.Center,
                                ) {
                                    Text(
                                        text = tab.label,
                                        fontSize = 13.sp,
                                        fontWeight = FontWeight.Bold,
                                        color = if (selected) KamattaColors.TextPrimary else KamattaColors.TextSecondary,
                                    )
                                }
                            }
                        }
                    }

                    ui.errorMessage?.let { msg ->
                        item { Box(Modifier.padding(horizontal = 16.dp)) { MessageBanner(msg, isError = true) } }
                    }
                    ui.infoMessage?.let { msg ->
                        item { Box(Modifier.padding(horizontal = 16.dp)) { MessageBanner(msg, isError = false) } }
                    }

                    if (ui.selectedTab == UserProfileTab.EVENTS) {
                        // sd22-20〜25: そのユーザーの公開範囲内イベントを日付順に表示する
                        if (ui.isLoading && !ui.eventsLoaded) {
                            item {
                                Box(
                                    modifier = Modifier.fillMaxWidth().padding(24.dp),
                                    contentAlignment = Alignment.Center,
                                ) {
                                    CircularProgressIndicator()
                                }
                            }
                        } else if (ui.events.isEmpty()) {
                            item {
                                Text(
                                    text = "表示できるイベントはまだありません。",
                                    fontSize = 13.sp,
                                    color = KamattaColors.TextSecondary,
                                    modifier = Modifier.padding(24.dp),
                                )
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
                            Text(
                                text = "投稿はまだありません。",
                                fontSize = 13.sp,
                                color = KamattaColors.TextSecondary,
                                modifier = Modifier.padding(24.dp),
                            )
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
