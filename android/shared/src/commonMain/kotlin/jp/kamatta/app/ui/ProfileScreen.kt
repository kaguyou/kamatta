package jp.kamatta.app.ui

// sd19 プロフィール画面(自分のプロフィール・投稿/イベント/共有タブ・投稿の本文編集・固定/解除・削除・設定・プロフィール編集・フォロー一覧)。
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
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.OutlinedTextField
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
import jp.kamatta.app.util.codePointLength
import kotlinx.coroutines.launch

@Composable
fun ProfileScreen(
    presenter: ProfilePresenter,
    refreshSignal: Int,
    onBack: () -> Unit,
    onOpenSettings: () -> Unit,
    onOpenProfileEdit: () -> Unit,
    onOpenFollowList: (Long, FollowListTab) -> Unit,
    onOpenPostDetail: (Long) -> Unit,
    onOpenUserProfile: (Long) -> Unit,
    onOpenEventDetail: (Long) -> Unit,
    onEditEvent: (Long) -> Unit,
    onReportEvent: (Long) -> Unit,
    onEventDeleted: () -> Unit = {},
    onSessionExpired: () -> Unit,
) {
    val ui by presenter.state.collectAsState()
    val scope = rememberCoroutineScope()

    LaunchedEffect(presenter, refreshSignal) {
        presenter.load()
    }
    LaunchedEffect(ui.sessionExpired) {
        if (ui.sessionExpired) onSessionExpired()
    }

    // sd19-25〜35: 投稿の本文編集ダイアログ
    if (ui.editingPostId != null) {
        AlertDialog(
            onDismissRequest = { presenter.cancelEditPost() },
            title = { Text("投稿を編集", fontWeight = FontWeight.Bold) },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedTextField(
                        value = ui.editingBody,
                        onValueChange = { presenter.updateEditingBody(it) },
                        modifier = Modifier.fillMaxWidth(),
                        minLines = 3,
                        maxLines = 6,
                        placeholder = { Text("本文を入力してください") },
                    )
                    Text(
                        text = "${ui.editingBody.trim().codePointLength()}/300",
                        fontSize = 11.sp,
                        color = KamattaColors.TextSecondary,
                    )
                    if (ui.editValidationError != null) {
                        Text(
                            text = ui.editValidationError.orEmpty(),
                            fontSize = 12.sp,
                            color = KamattaColors.Error,
                        )
                    }
                }
            },
            confirmButton = {
                TextButton(
                    onClick = { scope.launch { presenter.submitEditPost() } },
                    enabled = !ui.isSavingEdit,
                ) {
                    Text("保存", fontWeight = FontWeight.Bold, color = KamattaColors.OnPrimaryContainer)
                }
            },
            dismissButton = {
                TextButton(onClick = { presenter.cancelEditPost() }) {
                    Text("キャンセル")
                }
            },
        )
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
                    // sd19-50〜51: 設定ボタン
                    TextButton(onClick = onOpenSettings) {
                        Text("設定", color = KamattaColors.OnPrimaryContainer, fontWeight = FontWeight.Bold)
                    }
                }
                HorizontalDivider(color = KamattaColors.Border)
            }
        },
    ) { innerPadding ->
        when {
            ui.isLoading && ui.profile == null -> {
                Box(
                    modifier = Modifier.fillMaxSize().padding(innerPadding),
                    contentAlignment = Alignment.Center,
                ) {
                    CircularProgressIndicator()
                }
            }
            ui.profile != null -> {
                val profile = ui.profile!!
                val displayedPosts = when (ui.selectedTab) {
                    ProfileTab.POSTS -> ui.posts
                    ProfileTab.SHARES -> ui.sharedPosts
                    ProfileTab.EVENTS -> emptyList()
                }

                LazyColumn(
                    modifier = Modifier.fillMaxSize().padding(innerPadding),
                    contentPadding = PaddingValues(bottom = 24.dp),
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    item {
                        Surface(color = KamattaColors.Surface) {
                            Column(modifier = Modifier.fillMaxWidth()) {
                                // プロフィール上部帯(fragment_profile.xml)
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
                                                if (profile.isStaff) {
                                                    Surface(
                                                        shape = RoundedCornerShape(6.dp),
                                                        color = KamattaColors.Surface,
                                                    ) {
                                                        Text(
                                                            text = "教職員",
                                                            fontSize = 11.sp,
                                                            fontWeight = FontWeight.Bold,
                                                            color = KamattaColors.OnPrimaryContainer,
                                                            modifier = Modifier.padding(
                                                                horizontal = 6.dp,
                                                                vertical = 2.dp,
                                                            ),
                                                        )
                                                    }
                                                }
                                            }
                                            if (!profile.isStaff) {
                                                profile.affiliationLabel()?.let { aff ->
                                                    Spacer(modifier = Modifier.height(2.dp))
                                                    Text(
                                                        text = aff,
                                                        fontSize = 12.sp,
                                                        color = KamattaColors.TextSecondary,
                                                    )
                                                }
                                            }
                                        }
                                    }
                                    if (!profile.bio.isNullOrBlank()) {
                                        Spacer(modifier = Modifier.height(10.dp))
                                        Text(
                                            text = profile.bio.orEmpty(),
                                            fontSize = 14.sp,
                                            color = KamattaColors.TextPrimary,
                                        )
                                    }
                                }

                                // 投稿・フォロー・フォロワー件数(sd19-44〜45)
                                Column(modifier = Modifier.padding(16.dp)) {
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
                                            ProfileStatCell(
                                                count = profile.followingCount.toString(),
                                                label = "フォロー ›",
                                                modifier = Modifier.weight(1f),
                                                onClick = {
                                                    onOpenFollowList(
                                                        profile.userId,
                                                        FollowListTab.FOLLOWING,
                                                    )
                                                },
                                            )
                                            ProfileStatCell(
                                                count = profile.followerCount.toString(),
                                                label = "フォロワー ›",
                                                modifier = Modifier.weight(1f),
                                                onClick = {
                                                    onOpenFollowList(
                                                        profile.userId,
                                                        FollowListTab.FOLLOWERS,
                                                    )
                                                },
                                            )
                                        }
                                    }

                                    Spacer(modifier = Modifier.height(12.dp))
                                    Row(
                                        modifier = Modifier.fillMaxWidth(),
                                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                                    ) {
                                        // sd19-46〜47: プロフィールを編集
                                        Button(
                                            onClick = onOpenProfileEdit,
                                            modifier = Modifier.weight(1f),
                                            shape = RoundedCornerShape(12.dp),
                                            colors = ButtonDefaults.buttonColors(
                                                containerColor = KamattaColors.Primary,
                                                contentColor = KamattaColors.TextPrimary,
                                            ),
                                        ) {
                                            Text("プロフィールを編集", fontWeight = FontWeight.Bold)
                                        }
                                        // sd19-48〜49: プロフィールを共有
                                        Surface(
                                            shape = RoundedCornerShape(12.dp),
                                            color = KamattaColors.PrimaryContainer,
                                            modifier = Modifier.clickable {
                                                presenter.showShareProfileNotice()
                                            },
                                        ) {
                                            Text(
                                                text = "共有",
                                                fontSize = 13.sp,
                                                fontWeight = FontWeight.Bold,
                                                color = KamattaColors.OnPrimaryContainer,
                                                modifier = Modifier.padding(
                                                    horizontal = 14.dp,
                                                    vertical = 12.dp,
                                                ),
                                            )
                                        }
                                    }
                                }
                                HorizontalDivider(color = KamattaColors.Border)
                            }
                        }
                    }

                    // 投稿 / イベント / 共有 タブ
                    item {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 16.dp)
                                .clip(RoundedCornerShape(12.dp))
                                .background(KamattaColors.SurfaceVariant)
                                .padding(3.dp),
                        ) {
                            ProfileTab.entries.forEach { tab ->
                                val selected = ui.selectedTab == tab
                                Box(
                                    modifier = Modifier
                                        .weight(1f)
                                        .clip(RoundedCornerShape(10.dp))
                                        .background(
                                            if (selected) KamattaColors.Surface else KamattaColors.SurfaceVariant,
                                        )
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

                    if (ui.errorMessage != null) {
                        item {
                            Surface(
                                modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp),
                                shape = RoundedCornerShape(10.dp),
                                color = KamattaColors.ErrorContainer,
                            ) {
                                Text(
                                    text = ui.errorMessage.orEmpty(),
                                    fontSize = 12.sp,
                                    color = KamattaColors.ErrorDark,
                                    modifier = Modifier.padding(10.dp),
                                )
                            }
                        }
                    }

                    if (ui.infoMessage != null) {
                        item {
                            Surface(
                                modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp),
                                shape = RoundedCornerShape(10.dp),
                                color = KamattaColors.PrimaryContainer,
                            ) {
                                Text(
                                    text = ui.infoMessage.orEmpty(),
                                    fontSize = 12.sp,
                                    color = KamattaColors.OnPrimaryContainer,
                                    modifier = Modifier.padding(10.dp),
                                )
                            }
                        }
                    }

                    if (ui.selectedTab == ProfileTab.EVENTS) {
                        // sd19-10〜18・42〜43・ref イベントの削除: 参加するイベントと自分のイベントを日付順で表示する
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
                                Box(
                                    modifier = Modifier.fillMaxWidth().padding(24.dp),
                                    contentAlignment = Alignment.Center,
                                ) {
                                    Text(
                                        text = "参加・主催するイベントはまだありません。",
                                        fontSize = 13.sp,
                                        color = KamattaColors.TextSecondary,
                                    )
                                }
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
                                        onReport = { onReportEvent(ev.eventId) },
                                    )
                                }
                            }
                        }
                    } else if (displayedPosts.isEmpty()) {
                        item {
                            Box(
                                modifier = Modifier.fillMaxWidth().padding(24.dp),
                                contentAlignment = Alignment.Center,
                            ) {
                                Text(
                                    text = if (ui.selectedTab == ProfileTab.SHARES) {
                                        "共有した投稿はまだありません。"
                                    } else {
                                        "投稿はまだありません。"
                                    },
                                    fontSize = 13.sp,
                                    color = KamattaColors.TextSecondary,
                                )
                            }
                        }
                    } else {
                        items(displayedPosts, key = { "${ui.selectedTab.name}-${it.postId}" }) { post ->
                            Column(modifier = Modifier.padding(horizontal = 16.dp)) {
                                if (ui.selectedTab == ProfileTab.POSTS && post.isPinned) {
                                    Text(
                                        text = "固定した投稿",
                                        fontSize = 11.sp,
                                        fontWeight = FontWeight.Bold,
                                        color = KamattaColors.OnPrimaryContainer,
                                        modifier = Modifier.padding(start = 4.dp, bottom = 4.dp),
                                    )
                                }
                                PostCard(
                                    post = post,
                                    onClick = { onOpenPostDetail(post.postId) },
                                    onClickAuthor = { authorId ->
                                        if (authorId != profile.userId) {
                                            onOpenUserProfile(authorId)
                                        }
                                    },
                                    onToggleLike = { scope.launch { presenter.toggleLike(post.postId) } },
                                    onToggleShare = { scope.launch { presenter.toggleShare(post.postId) } },
                                    onClickComment = { onOpenPostDetail(post.postId) },
                                    onVotePoll = { so ->
                                        scope.launch { presenter.votePoll(post.postId, so) }
                                    },
                                    onDeleteConfirmed = {
                                        scope.launch { presenter.deletePost(post.postId) }
                                    },
                                    extraActions = if (ui.selectedTab == ProfileTab.POSTS) {
                                        {
                                            TextButton(onClick = { presenter.startEditPost(post) }) {
                                                Text(
                                                    text = "編集",
                                                    fontSize = 12.sp,
                                                    color = KamattaColors.OnPrimaryContainer,
                                                )
                                            }
                                            TextButton(
                                                onClick = {
                                                    scope.launch { presenter.togglePinPost(post.postId) }
                                                },
                                            ) {
                                                Text(
                                                    text = if (post.isPinned) "固定解除" else "固定",
                                                    fontSize = 12.sp,
                                                    color = KamattaColors.OnPrimaryContainer,
                                                )
                                            }
                                        }
                                    } else {
                                        null
                                    },
                                )
                            }
                        }
                    }
                }
            }
            else -> {
                Box(
                    modifier = Modifier.fillMaxSize().padding(innerPadding).padding(24.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    Column(horizontalAlignment = Alignment.CenterHorizontally) {
                        Text(
                            text = ui.errorMessage ?: "プロフィールを読み込めませんでした",
                            color = KamattaColors.ErrorDark,
                        )
                        Spacer(modifier = Modifier.height(8.dp))
                        TextButton(onClick = { scope.launch { presenter.load() } }) {
                            Text("再読込", color = KamattaColors.OnPrimaryContainer)
                        }
                    }
                }
            }
        }
    }
}

@Composable
internal fun ProfileStatCell(
    count: String,
    label: String,
    modifier: Modifier = Modifier,
    onClick: (() -> Unit)?,
) {
    Column(
        modifier = modifier
            .then(if (onClick != null) Modifier.clickable(onClick = onClick) else Modifier)
            .padding(vertical = 10.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Text(
            text = count,
            fontSize = 18.sp,
            fontWeight = FontWeight.Bold,
            color = KamattaColors.TextPrimary,
        )
        Text(
            text = label,
            fontSize = 12.sp,
            color = KamattaColors.TextSecondary,
        )
    }
}
