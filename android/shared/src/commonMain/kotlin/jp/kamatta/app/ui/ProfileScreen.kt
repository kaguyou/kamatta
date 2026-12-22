package jp.kamatta.app.ui

// sd19 プロフィール画面(自分のプロフィール・投稿/イベント/共有タブ・投稿の本文編集・固定/解除・削除・設定・プロフィール編集・フォロー一覧)。
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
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
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import jp.kamatta.app.data.UserProfileDetail
import jp.kamatta.app.generated.resources.Res
import jp.kamatta.app.generated.resources.ic_chevron_right_12
import jp.kamatta.app.generated.resources.ic_edit_18
import jp.kamatta.app.generated.resources.ic_shape_03f28
import jp.kamatta.app.generated.resources.ic_shape_b1c8a
import jp.kamatta.app.generated.resources.ic_shape_d14d0
import jp.kamatta.app.generated.resources.ic_share_20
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

    // sd19-25〜35: 投稿の本文編集ダイアログ(fragment_event_host_cancel.xml と同じ中央のダイアログ)
    if (ui.editingPostId != null) {
        KamattaDialog(
            title = "投稿を編集",
            onDismiss = { presenter.cancelEditPost() },
            confirmText = "保存",
            onConfirm = { scope.launch { presenter.submitEditPost() } },
            confirmColor = KamattaColors.Primary,
            confirmTextColor = KamattaColors.TextPrimary,
            confirmEnabled = !ui.isSavingEdit,
            dismissText = "キャンセル",
        ) {
            KamattaTextField(
                value = ui.editingBody,
                onValueChange = { presenter.updateEditingBody(it) },
                placeholder = "本文を入力してください",
                singleLine = false,
                maxLines = 6,
                minHeight = 110.dp,
                isError = ui.editValidationError != null,
            )
            FieldHelper("${ui.editingBody.trim().codePointLength()}/300")
            ui.editValidationError?.let { FieldError(it) }
        }
    }

    Scaffold(
        containerColor = KamattaColors.Background,
        topBar = {
            // fragment_profile.xml: 戻る(地なし)・「プロフィール」・設定の歯車
            BackTopBar(
                title = "プロフィール",
                onBack = onBack,
                backStyle = TopBarButtonStyle.Plain,
                actions = {
                    // sd19-50〜51: 設定ボタン(設定への導線はここだけ)
                    TopBarIconButton(Res.drawable.ic_shape_03f28, "設定", onOpenSettings)
                },
            )
        },
    ) { innerPadding ->
        when {
            ui.isLoading && ui.profile == null -> {
                LoadingBox(Modifier.padding(innerPadding))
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
                    // fragment_profile.xml: 帯とタブの間・タブと 1 件目の間は 12、投稿カードの間は 10(イベントのカードの間は 12)
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    item {
                        Surface(color = KamattaColors.Surface) {
                            Column(modifier = Modifier.fillMaxWidth()) {
                                // プロフィール上部帯(sd19・fragment_profile.xml: ヘッダー画像 + アイコン画像)
                                ProfileHeaderBanner(headerUrl = profile.headerUrl)
                                Column(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .background(profileGradient())
                                        .bottomBorder(KamattaColors.CD3E4F2)
                                        .padding(start = 16.dp, top = 16.dp, end = 16.dp, bottom = 17.dp),
                                ) {
                                    Row(verticalAlignment = Alignment.CenterVertically) {
                                        // bg_oval_avatar_line_white_2: 78dp・白線 3dp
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
                                                if (profile.isStaff) {
                                                    // bg_r10_saturday_blue(fragment_profile_other_staff.xml と同じ)
                                                    StatusBadge("教職員", KamattaColors.SaturdayBlue, KamattaColors.White)
                                                }
                                            }
                                            // 学生は所属、教職員はカレッジ(fragment_profile_other_staff.xml)
                                            profileSubtitle(profile)?.let { aff ->
                                                Spacer(modifier = Modifier.height(2.dp))
                                                Text(
                                                    text = aff,
                                                    fontSize = KamattaTextSize.T12,
                                                    color = KamattaColors.TextSecondary,
                                                )
                                            }
                                        }
                                    }
                                    if (!profile.bio.isNullOrBlank()) {
                                        Spacer(modifier = Modifier.height(12.dp))
                                        Text(
                                            text = profile.bio.orEmpty(),
                                            fontSize = KamattaTextSize.T14,
                                            color = KamattaColors.TextPrimary,
                                        )
                                    }
                                }

                                // 投稿・フォロー・フォロワー件数(sd19-44〜45)。白の帯の下に border の線(bg_white_edge_b)
                                Column(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .bottomBorder(KamattaColors.Border)
                                        .padding(start = 16.dp, top = 12.dp, end = 16.dp, bottom = 17.dp),
                                ) {
                                    ProfileStatsBox(
                                        profile = profile,
                                        onOpenFollowList = { tab -> onOpenFollowList(profile.userId, tab) },
                                    )
                                    Spacer(modifier = Modifier.height(12.dp))
                                    Row(
                                        modifier = Modifier.fillMaxWidth(),
                                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                                    ) {
                                        // sd19-46〜47: プロフィールを編集(btn6: primary・角丸 12・高さ 44・14sp)
                                        ProfilePrimaryButton(
                                            text = "プロフィールを編集",
                                            onClick = onOpenProfileEdit,
                                            modifier = Modifier.weight(1f),
                                        )
                                        // sd19-48〜49: プロフィールを共有(btn7: 44dp・ic_share_20)
                                        TopBarIconButton(
                                            icon = Res.drawable.ic_share_20,
                                            contentDescription = "プロフィールを共有",
                                            onClick = { presenter.showShareProfileNotice() },
                                            iconSize = 20.dp,
                                        )
                                    }
                                }
                            }
                        }
                    }

                    // 投稿 / イベント / 共有 タブ(fragment_profile.xml btn8〜10)
                    item {
                        SegmentedTabs(
                            labels = ProfileTab.entries.map { it.label },
                            selectedIndex = ProfileTab.entries.indexOf(ui.selectedTab),
                            onSelect = { index -> scope.launch { presenter.selectTab(ProfileTab.entries[index]) } },
                            modifier = Modifier.padding(start = 16.dp, top = 2.dp, end = 16.dp, bottom = 2.dp),
                        )
                    }

                    if (ui.errorMessage != null) {
                        item {
                            ErrorBanner(ui.errorMessage.orEmpty(), Modifier.padding(horizontal = 16.dp))
                        }
                    }

                    if (ui.infoMessage != null) {
                        item {
                            InfoBanner(ui.infoMessage.orEmpty(), Modifier.padding(horizontal = 16.dp))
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
                                    CircularProgressIndicator(color = KamattaColors.Primary)
                                }
                            }
                        } else if (ui.events.isEmpty()) {
                            item {
                                EmptyStateBox("参加・主催するイベントはまだありません。", Modifier.padding(horizontal = 16.dp))
                            }
                        } else {
                            items(ui.events, key = { "event-${it.eventId}" }) { ev ->
                                Box(modifier = Modifier.padding(start = 16.dp, top = 2.dp, end = 16.dp)) {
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
                            EmptyStateBox(
                                text = if (ui.selectedTab == ProfileTab.SHARES) {
                                    "共有した投稿はまだありません。"
                                } else {
                                    "投稿はまだありません。"
                                },
                                modifier = Modifier.padding(horizontal = 16.dp),
                            )
                        }
                    } else {
                        items(displayedPosts, key = { "${ui.selectedTab.name}-${it.postId}" }) { post ->
                            Column(modifier = Modifier.padding(horizontal = 16.dp)) {
                                if (ui.selectedTab == ProfileTab.POSTS && post.isPinned) {
                                    // fragment_profile.xml: ピン 12dp +「固定した投稿」11sp 太字
                                    Row(
                                        modifier = Modifier.padding(start = 4.dp, bottom = 4.dp),
                                        verticalAlignment = Alignment.CenterVertically,
                                    ) {
                                        KamattaIcon(Res.drawable.ic_shape_d14d0, null, 12.dp, KamattaColors.OnPrimaryContainer)
                                        Spacer(Modifier.width(4.dp))
                                        Text(
                                            text = "固定した投稿",
                                            fontSize = KamattaTextSize.T11,
                                            fontWeight = FontWeight.Bold,
                                            color = KamattaColors.OnPrimaryContainer,
                                        )
                                    }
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
                                    // sd19-25・36: 自分の投稿の ⋯ から「固定する」「編集」(fragment_profile_menu.xml)
                                    menuItems = if (ui.selectedTab == ProfileTab.POSTS) {
                                        listOf(
                                            PostMenuItem(
                                                label = if (post.isPinned) "固定を外す" else "固定する",
                                                icon = Res.drawable.ic_shape_b1c8a,
                                                onClick = { scope.launch { presenter.togglePinPost(post.postId) } },
                                            ),
                                            PostMenuItem(
                                                label = "編集",
                                                icon = Res.drawable.ic_edit_18,
                                                onClick = { presenter.startEditPost(post) },
                                            ),
                                        )
                                    } else {
                                        emptyList()
                                    },
                                )
                            }
                        }
                    }
                }
            }
            else -> {
                ErrorBanner(
                    message = ui.errorMessage ?: "プロフィールを読み込めませんでした",
                    onRetry = { scope.launch { presenter.load() } },
                    modifier = Modifier.padding(innerPadding).padding(16.dp),
                )
            }
        }
    }
}

/** プロフィール上部の地(bg_grad_edge_b: c_bfddf5 → c_eaf4fc の斜めのグラデーション)。 */
internal fun profileGradient(): Brush =
    Brush.linearGradient(listOf(KamattaColors.CBFDDF5, KamattaColors.CEAF4FC))

/** プロフィールの主ボタン(fragment_profile.xml btn6: primary・角丸 12・高さ 44・14sp 太字)。 */
@Composable
internal fun ProfilePrimaryButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    style: KamattaButtonStyle = KamattaButtonStyle.Primary,
) {
    val (bg, fg) = when (style) {
        KamattaButtonStyle.Secondary -> KamattaColors.PrimaryContainer to KamattaColors.OnPrimaryContainer
        KamattaButtonStyle.Outlined -> KamattaColors.White to KamattaColors.TextPrimary
        else -> KamattaColors.Primary to KamattaColors.C000000
    }
    Box(
        modifier = modifier
            .heightIn(min = 44.dp)
            .clip(RoundedCornerShape(12.dp))
            .background(bg)
            .then(
                if (style == KamattaButtonStyle.Outlined) {
                    Modifier.border(1.dp, KamattaColors.BorderStrong, RoundedCornerShape(12.dp))
                } else {
                    Modifier
                },
            )
            .clickable(onClick = onClick)
            .padding(horizontal = 6.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(text, fontSize = KamattaTextSize.T14, fontWeight = FontWeight.Bold, color = fg, maxLines = 1)
    }
}

/** 件数の 1 マス(fragment_profile.xml btn3〜5: 高さ 60・数 18sp 太字・ラベル 12sp + 押せるものは ›(ic_chevron_right_12))。 */
@Composable
internal fun ProfileStatCell(
    count: String,
    label: String,
    modifier: Modifier = Modifier,
    onClick: (() -> Unit)?,
    contentDescription: String? = null,
) {
    Column(
        modifier = modifier
            .fillMaxHeight()
            .heightIn(min = 60.dp)
            .then(if (onClick != null) Modifier.clickable(onClick = onClick) else Modifier)
            // 読み上げは XML の contentDescription(「フォロー 86人の一覧を開く」)。無ければ数とラベルを 1 つに読む
            .then(
                if (contentDescription != null) {
                    Modifier.clearAndSetSemantics { this.contentDescription = contentDescription }
                } else {
                    Modifier.semantics(mergeDescendants = true) {}
                },
            )
            .padding(horizontal = 6.dp, vertical = 1.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        Text(
            text = count,
            fontSize = KamattaTextSize.T18,
            fontWeight = FontWeight.Bold,
            color = KamattaColors.TextPrimary,
        )
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                text = label,
                fontSize = KamattaTextSize.T12,
                color = KamattaColors.TextSecondary,
            )
            if (onClick != null) {
                Spacer(Modifier.width(2.dp))
                KamattaIcon(Res.drawable.ic_chevron_right_12, null, 12.dp, KamattaColors.TextSecondary)
            }
        }
    }
}

/**
 * 名前の下の 1 行。学生は所属(カレッジ・学科 学年)、教職員はカレッジがあればカレッジだけ
 * (fragment_profile_other_staff.xml「ITカレッジ · @sasaki_makoto」。@ID は仕様で出さない: アカウントと設定.md)。
 */
internal fun profileSubtitle(profile: UserProfileDetail): String? =
    if (profile.isStaff) profile.college?.takeIf { it.isNotBlank() } else profile.affiliationLabel()

/**
 * 投稿・フォロー・フォロワーの件数の枠(fragment_profile.xml の GridLayout: bg_r14_clear_line_border・内側 1dp、
 * 2・3 列目は左に border の線(bg_white_edge_l_2))。フォロー・フォロワーは押すとフォロー一覧(sd19-44〜45・sd22-58〜59)。
 */
@Composable
internal fun ProfileStatsBox(
    profile: UserProfileDetail,
    onOpenFollowList: (FollowListTab) -> Unit,
    modifier: Modifier = Modifier,
) {
    val shape = RoundedCornerShape(14.dp)
    Row(
        modifier = modifier
            .fillMaxWidth()
            .height(IntrinsicSize.Min)
            .clip(shape)
            .background(KamattaColors.White)
            .border(1.dp, KamattaColors.Border, shape)
            .padding(1.dp),
    ) {
        ProfileStatCell(
            count = profile.postCount.toString(),
            label = "投稿",
            modifier = Modifier.weight(1f),
            onClick = null,
        )
        ProfileStatDivider()
        ProfileStatCell(
            count = profile.followingCount.toString(),
            label = "フォロー",
            modifier = Modifier.weight(1f),
            onClick = { onOpenFollowList(FollowListTab.FOLLOWING) },
            contentDescription = "フォロー ${profile.followingCount}人の一覧を開く",
        )
        ProfileStatDivider()
        ProfileStatCell(
            count = profile.followerCount.toString(),
            label = "フォロワー",
            modifier = Modifier.weight(1f),
            onClick = { onOpenFollowList(FollowListTab.FOLLOWERS) },
            contentDescription = "フォロワー ${profile.followerCount}人の一覧を開く",
        )
    }
}

/** 件数のマスの間の縦線(bg_white_edge_l_2 の左 1dp・border)。 */
@Composable
private fun ProfileStatDivider() {
    Box(
        modifier = Modifier
            .width(1.dp)
            .fillMaxHeight()
            .background(KamattaColors.Border),
    )
}
