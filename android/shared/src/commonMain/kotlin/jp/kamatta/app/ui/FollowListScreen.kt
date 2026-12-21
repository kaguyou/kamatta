package jp.kamatta.app.ui

// sd21 フォロー一覧画面(フォロー中/フォロワー切替・名前検索・所属絞り込み・未フォロー/相互フォロー分け・フォロー切替・ユーザープロフィール遷移)。
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.minimumInteractiveComponentSize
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
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import jp.kamatta.app.data.FollowUserItem
import jp.kamatta.app.data.PostFilter
import jp.kamatta.app.generated.resources.Res
import jp.kamatta.app.generated.resources.ic_search_18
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

            // 名前検索 + 絞り込み中の条件のチップ + 絞り込みボタン(fragment_follow.xml: チップは欄の中。sd21-22〜29。
            // 検索はキーボードの検索キーか、欄の右の検索ボタンで実行する)
            FollowSearchField(
                value = ui.searchQuery,
                onValueChange = { presenter.updateSearchQuery(it) },
                onSubmit = { scope.launch { presenter.submitSearch() } },
                filterLabel = ui.filter.takeIf { it.isActive }?.summaryLabel(),
                onClearFilter = { scope.launch { presenter.clearFilter() } },
                onOpenFilter = { showFilterDialog = true },
                modifier = Modifier.padding(start = 16.dp, top = 12.dp, end = 16.dp),
            )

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
                else -> {
                    // sd21-12: フォロワーは「まだフォローしていない人」と「相互フォロー」に分けて、まとまりごとに 1 枚のカードにする
                    val filterLabel = ui.filter.takeIf { it.isActive }?.summaryLabel()
                    // 行ごとに item にして、見えている行だけを組み立てる(フォロー一覧はページ送りが無く全員を読むため)。
                    // カードの角丸・枠・行の間の線は、行のまとまりの中の位置(先頭・中間・末尾・1 人だけ)で形を変えて描く
                    LazyColumn(
                        modifier = Modifier.fillMaxSize(),
                        contentPadding = PaddingValues(start = 16.dp, top = 12.dp, end = 16.dp, bottom = 16.dp),
                    ) {
                        followListGroups(ui).forEachIndexed { groupIndex, group ->
                            if (group.title != null) {
                                item(key = "title-${group.key}") {
                                    // 見出し(12sp 太字)と右の「絞り込み中の条件 · N人」(12sp)。下の余白は -4dp
                                    Row(
                                        modifier = Modifier
                                            .fillMaxWidth()
                                            .padding(top = if (groupIndex == 0) 0.dp else 12.dp)
                                            .padding(horizontal = 4.dp)
                                            .offset(y = 4.dp),
                                        verticalAlignment = Alignment.CenterVertically,
                                    ) {
                                        Text(
                                            text = group.title,
                                            fontSize = KamattaTextSize.T12,
                                            fontWeight = FontWeight.Bold,
                                            color = KamattaColors.TextSecondary,
                                            modifier = Modifier.weight(1f),
                                        )
                                        Text(
                                            text = followGroupCountLabel(filterLabel, group.users.size),
                                            fontSize = KamattaTextSize.T12,
                                            color = KamattaColors.TextSecondary,
                                        )
                                    }
                                }
                            }
                            itemsIndexed(group.users, key = { _, user -> "user-${group.key}-${user.userId}" }) { index, user ->
                                val position = followRowPosition(index, group.users.size)
                                // 見出しとカード・カードどうしの間は 12(いちばん上の行の上は 0)
                                val gapAbove = position.roundTop && (group.title != null || groupIndex > 0)
                                FollowUserRow(
                                    user = user,
                                    position = position,
                                    highlighted = group.highlighted,
                                    onClickUser = { onOpenUserProfile(user.userId) },
                                    onToggleFollow = { scope.launch { presenter.toggleFollow(user.userId) } },
                                    modifier = Modifier.padding(top = if (gapAbove) 12.dp else 0.dp),
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}

/** フォロー一覧の 1 まとまり(見出しが null なら見出しを出さない)。 */
internal data class FollowGroup(
    val key: String,
    val title: String?,
    val users: List<FollowUserItem>,
    val highlighted: Boolean,
)

/**
 * フォロー一覧のまとまり(fragment_follow.xml)。フォロワーのタブは sd21-12 のとおり
 * 「まだフォローしていない人」(primary_container のカード)・「相互フォロー」・「その他」(フォロー中だが相互でない人と自分)の順。
 * 空のまとまりは出さない。フォロー中のタブは見出しなしの 1 枚。
 */
internal fun followListGroups(ui: FollowListUiState): List<FollowGroup> =
    if (ui.selectedTab == FollowListTab.FOLLOWERS) {
        listOf(
            FollowGroup("not-following", "まだフォローしていない人", ui.notFollowingUsers, highlighted = true),
            FollowGroup("mutual", "相互フォロー", ui.mutualUsers, highlighted = false),
            FollowGroup("other", "その他", ui.otherUsers, highlighted = false),
        ).filter { it.users.isNotEmpty() }
    } else {
        listOf(FollowGroup("following", null, ui.users, highlighted = false)).filter { it.users.isNotEmpty() }
    }

/** まとまりの見出しの右(fragment_follow.xml「ITカレッジ · 2人」「22人」)。絞り込み中は条件を前に付ける。 */
internal fun followGroupCountLabel(filterLabel: String?, count: Int): String =
    if (filterLabel.isNullOrBlank()) "${count}人" else "$filterLabel · ${count}人"

/**
 * 名前で探す欄(fragment_follow.xml: 白・border の線・角丸 12・高さ 48・左 13 右 5。虫めがね 18dp、絞り込み中の条件のチップ
 * (押すと外す)、14sp の入力、検索ボタン、絞り込みボタン(絞り込み中は点))。
 */
@Composable
private fun FollowSearchField(
    value: String,
    onValueChange: (String) -> Unit,
    onSubmit: () -> Unit,
    filterLabel: String?,
    onClearFilter: () -> Unit,
    onOpenFilter: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val shape = RoundedCornerShape(12.dp)
    Row(
        modifier = modifier
            .fillMaxWidth()
            .heightIn(min = 48.dp)
            .clip(shape)
            .background(KamattaColors.White)
            .border(1.dp, KamattaColors.Border, shape)
            .padding(start = 13.dp, end = 5.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        KamattaIcon(Res.drawable.ic_search_18, null, 18.dp, KamattaColors.TextSecondary)
        if (filterLabel != null) {
            Spacer(Modifier.width(8.dp))
            RemovableChip(label = filterLabel, onRemove = onClearFilter)
        }
        Spacer(Modifier.width(8.dp))
        BasicTextField(
            value = value,
            onValueChange = onValueChange,
            singleLine = true,
            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
            keyboardActions = KeyboardActions(onSearch = { onSubmit() }),
            textStyle = LocalTextStyle.current.copy(fontSize = KamattaTextSize.T14, color = KamattaColors.C000000),
            cursorBrush = SolidColor(KamattaColors.OnPrimaryContainer),
            modifier = Modifier.weight(1f).semantics { contentDescription = "名前で探す" },
            decorationBox = { inner ->
                Box(contentAlignment = Alignment.CenterStart) {
                    if (value.isEmpty()) {
                        Text("名前で探す", fontSize = KamattaTextSize.T14, color = KamattaColors.TextHint, maxLines = 1)
                    }
                    inner()
                }
            },
        )
        SearchSubmitButton(onClick = onSubmit)
        FilterIconButton(
            active = filterLabel != null,
            onClick = onOpenFilter,
            contentDescription = "カレッジ・学科で絞り込む",
        )
    }
}

/** まとまりのカードの中での行の位置。カードの角丸・枠・行の間の線の形を決める。 */
internal enum class FollowRowPosition(val roundTop: Boolean, val roundBottom: Boolean) {
    FIRST(roundTop = true, roundBottom = false),
    MIDDLE(roundTop = false, roundBottom = false),
    LAST(roundTop = false, roundBottom = true),
    SINGLE(roundTop = true, roundBottom = true),
    ;

    /** 行の下に divider の線を引くか(カードの最後の行には引かない)。 */
    val showDivider: Boolean get() = !roundBottom
}

/** [size] 人のまとまりの [index] 番目の行の位置。 */
internal fun followRowPosition(index: Int, size: Int): FollowRowPosition = when {
    size <= 1 -> FollowRowPosition.SINGLE
    index <= 0 -> FollowRowPosition.FIRST
    index >= size - 1 -> FollowRowPosition.LAST
    else -> FollowRowPosition.MIDDLE
}

private val FollowCardRadius = 16.dp

/**
 * 1 まとまりのカードのうち 1 行分(fragment_follow.xml)。まだフォローしていない人は bg_r16_primary_container_line_avatar、
 * それ以外は bg_r16_white_line_border。角丸は先頭の行の上・末尾の行の下だけ。枠は、つながる側の辺を行の外へ出して描かない。
 */
private fun Modifier.followCardSegment(position: FollowRowPosition, highlighted: Boolean): Modifier {
    val top = if (position.roundTop) FollowCardRadius else 0.dp
    val bottom = if (position.roundBottom) FollowCardRadius else 0.dp
    val borderColor = if (highlighted) KamattaColors.Avatar else KamattaColors.Border
    return this
        .clip(RoundedCornerShape(topStart = top, topEnd = top, bottomStart = bottom, bottomEnd = bottom))
        .background(if (highlighted) KamattaColors.PrimaryContainer else KamattaColors.White)
        .drawWithContent {
            drawContent()
            val stroke = 1.dp.toPx()
            val radius = FollowCardRadius.toPx()
            val extendTop = if (position.roundTop) 0f else radius + stroke
            val extendBottom = if (position.roundBottom) 0f else radius + stroke
            clipRect {
                drawRoundRect(
                    color = borderColor,
                    topLeft = Offset(stroke / 2, stroke / 2 - extendTop),
                    size = Size(size.width - stroke, size.height - stroke + extendTop + extendBottom),
                    cornerRadius = CornerRadius(radius - stroke / 2),
                    style = Stroke(stroke),
                )
            }
        }
}

/** 1 人分の行(fragment_follow.xml: 左 14 上 10 右 12 下 11・アバター 44・名前 14sp 太字・所属 12sp、右に「フォローする」(r10・高さ 36)/「フォロー中」(白・border_strong・text_secondary))。 */
@Composable
private fun FollowUserRow(
    user: FollowUserItem,
    position: FollowRowPosition,
    highlighted: Boolean,
    onClickUser: () -> Unit,
    onToggleFollow: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Row(
        modifier = modifier
            .fillMaxWidth()
            .followCardSegment(position, highlighted)
            .then(if (position.showDivider) Modifier.bottomBorder(KamattaColors.Divider) else Modifier)
            .clickable(onClick = onClickUser)
            .padding(start = 14.dp, top = 10.dp, end = 12.dp, bottom = 11.dp),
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
                    // bg_r8_saturday_blue・10sp 太字・左右 7
                    FollowBadge("教職員", KamattaColors.SaturdayBlue, KamattaColors.White, horizontalPadding = 7.dp)
                }
                if (user.isMutual) {
                    // bg_r8_success_container・10sp 太字・左右 6
                    FollowBadge("相互", KamattaColors.SuccessContainer, KamattaColors.Success, horizontalPadding = 6.dp)
                }
            }
            // 学生は所属、教職員はカレッジ(fragment_follow.xml の佐々木 誠「ITカレッジ」)
            followUserSubtitle(user)?.let { aff ->
                Text(
                    text = aff,
                    fontSize = KamattaTextSize.T12,
                    color = KamattaColors.TextSecondary,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
        if (!user.isSelf) {
            Spacer(modifier = Modifier.width(12.dp))
            FollowToggleButton(following = user.isFollowing, onClick = onToggleFollow)
        }
    }
}

/** 「フォローする」(bg_r10_primary・12sp 太字・左右 12)/「フォロー中」(bg_r10_white_line_border_strong・text_secondary・左右 13)。高さ 36。 */
@Composable
private fun FollowToggleButton(following: Boolean, onClick: () -> Unit) {
    val shape = RoundedCornerShape(10.dp)
    Box(
        modifier = Modifier
            .minimumInteractiveComponentSize()
            .heightIn(min = 36.dp)
            .clip(shape)
            .background(if (following) KamattaColors.White else KamattaColors.Primary)
            .then(if (following) Modifier.border(1.dp, KamattaColors.BorderStrong, shape) else Modifier)
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = if (following) 13.dp else 12.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = if (following) "フォロー中" else "フォローする",
            fontSize = KamattaTextSize.T12,
            fontWeight = FontWeight.Bold,
            color = if (following) KamattaColors.TextSecondary else KamattaColors.TextPrimary,
            maxLines = 1,
        )
    }
}

/** 行の名前の下の 1 行。学生は所属、教職員はカレッジがあればカレッジだけ。 */
internal fun followUserSubtitle(user: FollowUserItem): String? =
    if (user.isStaff) user.college?.takeIf { it.isNotBlank() } else user.affiliationLabel()

/** 名前の横の小さい札(fragment_follow.xml「相互」「教職員」: 角丸 8・10sp 太字・上下 1)。 */
@Composable
private fun FollowBadge(label: String, background: Color, foreground: Color, horizontalPadding: Dp) {
    Text(
        text = label,
        fontSize = KamattaTextSize.T10,
        fontWeight = FontWeight.Bold,
        color = foreground,
        maxLines = 1,
        modifier = Modifier
            .clip(RoundedCornerShape(8.dp))
            .background(background)
            .padding(horizontal = horizontalPadding, vertical = 1.dp),
    )
}
