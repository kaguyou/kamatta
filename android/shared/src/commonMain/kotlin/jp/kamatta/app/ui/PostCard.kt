package jp.kamatta.app.ui

// sd39 投稿へのリアクション(共通)・sd41 投稿の削除(共通) を含む共通の投稿カード UI(fragment_timeline.xml の 1 件)。
// 白・border の線・角丸 16。投稿詳細のコメントは小さいカード(CommentCard)。
// 頭(アバター 40dp・名前 14sp 太字・相対時刻 12sp)→ 本文 14sp → 写真 → いいね/共有/コメント/通報(自分の投稿は ⋯)。
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.material3.minimumInteractiveComponentSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.layout.layout
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import jp.kamatta.app.data.PostItem
import jp.kamatta.app.data.PostPoll
import jp.kamatta.app.generated.resources.Res
import jp.kamatta.app.generated.resources.ic_delete
import jp.kamatta.app.generated.resources.ic_flag
import jp.kamatta.app.generated.resources.ic_heart
import jp.kamatta.app.generated.resources.ic_more
import jp.kamatta.app.generated.resources.ic_question
import jp.kamatta.app.generated.resources.ic_shape_7fb9b
import jp.kamatta.app.generated.resources.ic_shape_a0d22
import jp.kamatta.app.generated.resources.ic_share
import jp.kamatta.app.util.formatJstMonthDayTime
import jp.kamatta.app.util.formatRelativeTime
import org.jetbrains.compose.resources.DrawableResource

/** 自分の投稿の ⋯ メニューの 1 行(fragment_profile_menu.xml: アイコン 18dp + 14sp・高さ 48)。 */
data class PostMenuItem(
    val label: String,
    val icon: DrawableResource,
    val onClick: () -> Unit,
    val danger: Boolean = false,
)

@Composable
fun PostCard(
    post: PostItem,
    onClick: (() -> Unit)? = null,
    onToggleLike: () -> Unit,
    onToggleShare: () -> Unit,
    onClickComment: (() -> Unit)? = null,
    onVotePoll: ((Int) -> Unit)? = null,
    onDeleteConfirmed: (() -> Unit)? = null,
    // タイムラインは 3 行で切る(fragment_timeline.xml の maxLines=3)。詳細は全文
    maxBodyLines: Int = Int.MAX_VALUE,
    // sd22-1: 投稿者を押したらユーザープロフィール画面へ(null なら押せない)
    onClickAuthor: ((Long) -> Unit)? = null,
    // sd06-1: 他人の投稿の「通報」(null なら出さない)
    onReport: (() -> Unit)? = null,
    // sd19-25・36: 自分のプロフィールの投稿だけに出す「固定する」「編集」(⋯ メニューに入れる。削除は自動で最後に付く)
    menuItems: List<PostMenuItem> = emptyList(),
) {
    var showDeleteDialog by remember { mutableStateOf(false) }

    if (showDeleteDialog && onDeleteConfirmed != null) {
        PostDeleteDialog(onConfirm = onDeleteConfirmed, onDismiss = { showDeleteDialog = false })
    }

    val allMenuItems = buildList {
        addAll(menuItems)
        if (post.canDelete && onDeleteConfirmed != null) {
            add(PostMenuItem("削除", Res.drawable.ic_shape_a0d22, { showDeleteDialog = true }, danger = true))
        }
    }

    KamattaCard(onClick = onClick) {
        if (!post.sharedByDisplayName.isNullOrBlank()) {
            Row(
                modifier = Modifier.padding(start = 14.dp, top = 10.dp, end = 14.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                KamattaIcon(Res.drawable.ic_share, null, 14.dp, KamattaColors.TextSecondary)
                Spacer(Modifier.width(4.dp))
                Text(
                    text = "${post.sharedByDisplayName} さんが共有",
                    fontSize = KamattaTextSize.T11,
                    color = KamattaColors.TextSecondary,
                    fontWeight = FontWeight.Bold,
                )
            }
        }

        // 投稿者ヘッダー(アバター 40dp・名前・時刻)
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .then(
                    if (onClickAuthor != null) {
                        Modifier.clickable { onClickAuthor(post.author.userId) }
                    } else {
                        Modifier
                    },
                )
                .padding(start = 14.dp, top = 12.dp, end = 14.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            UserAvatar(
                iconUrl = post.author.iconUrl,
                displayName = post.author.displayName,
                size = 40.dp,
            )
            Spacer(modifier = Modifier.width(10.dp))
            Column(modifier = Modifier.weight(1f)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    // 名前+バッジが残りの幅を取り、時刻は右端(fragment_timeline.xml の SP w=1)
                    Row(modifier = Modifier.weight(1f), verticalAlignment = Alignment.CenterVertically) {
                    Text(
                        text = post.author.displayName.ifEmpty { "利用者" },
                        fontSize = KamattaTextSize.T14,
                        fontWeight = FontWeight.Bold,
                        color = KamattaColors.TextPrimary,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.weight(1f, fill = false),
                    )
                    if (post.author.isStaff) {
                        // product-specs/アカウントと設定.md: 教職員バッジ(fragment_profile_other_staff.xml)
                        Spacer(Modifier.width(6.dp))
                        StatusBadge("教職員", KamattaColors.PrimaryContainer, KamattaColors.OnPrimaryContainer)
                    }
                    }
                    Spacer(Modifier.width(8.dp))
                    Text(
                        text = formatRelativeTime(post.postedAt),
                        fontSize = KamattaTextSize.T12,
                        color = KamattaColors.TextSecondary,
                    )
                }
                val subtitle = postSubtitle(post)
                if (subtitle.isNotEmpty()) {
                    Text(
                        text = subtitle,
                        fontSize = KamattaTextSize.T11,
                        color = KamattaColors.TextSecondary,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
        }

        if (!post.place.isNullOrBlank()) {
            StatusBadge(
                label = post.place,
                background = KamattaColors.SurfaceVariant,
                foreground = KamattaColors.TextSecondary,
                modifier = Modifier.padding(start = 14.dp, top = 8.dp),
            )
        }

        Text(
            text = post.body,
            fontSize = KamattaTextSize.T14,
            lineHeight = 22.5.sp,
            color = KamattaColors.TextPrimary,
            maxLines = maxBodyLines,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.fillMaxWidth().padding(start = 14.dp, top = 8.dp, end = 14.dp),
        )

        // 添付写真・動画表示(sd03・sd05・ADR-0095。写真枠は角丸 12・高さ 185.5)
        if (post.media.isNotEmpty()) {
            val sortedMedia = post.media.sortedBy { it.sortOrder }
            Box(Modifier.padding(start = 14.dp, top = 10.dp, end = 14.dp)) {
                if (sortedMedia.any { it.fileKind == "video" }) {
                    VideoPlaceholderBox(height = 185.5.dp, cornerRadius = 12.dp)
                } else {
                    PhotoGrid(photoUrls = sortedMedia.map { it.url }, singleHeight = 185.5.dp, cornerRadius = 12.dp)
                }
            }
        }

        // アンケート表示・投票(sd39-35〜46)
        if (post.poll != null) {
            Box(Modifier.padding(start = 14.dp, top = 10.dp, end = 14.dp)) {
                PollSection(
                    poll = post.poll,
                    onVote = { sortOrder -> onVotePoll?.invoke(sortOrder) },
                )
            }
        }

        // アクションバー(いいね・共有・コメント・通報 / 自分の投稿は ⋯)
        Row(
            modifier = Modifier.fillMaxWidth().padding(start = 4.dp, top = 2.dp, end = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            PostActionButton(
                icon = Res.drawable.ic_heart,
                label = "いいね ${post.likeCount}",
                active = post.likedByMe,
                activeColor = KamattaColors.Error,
                contentDescription = if (post.likedByMe) "いいねを取り消す" else "いいね",
                onClick = onToggleLike,
            )
            PostActionButton(
                icon = Res.drawable.ic_share,
                label = "共有 ${post.shareCount}",
                active = post.sharedByMe,
                activeColor = KamattaColors.OnPrimaryContainer,
                contentDescription = if (post.sharedByMe) "共有を取り消す" else "共有",
                onClick = onToggleShare,
            )
            PostActionButton(
                icon = Res.drawable.ic_question,
                label = "コメント ${post.commentCount}",
                active = false,
                activeColor = KamattaColors.TextSecondary,
                contentDescription = "コメント",
                // 押す先が無い画面(投稿詳細の本体とコメント)では押せない数だけの表示にする
                onClick = commentActionClick(onClickComment, onClick),
            )
            when {
                allMenuItems.isNotEmpty() -> PostMenuButton(allMenuItems)
                onReport != null && !post.canDelete -> ReportFlagButton(onReport)
            }
        }
    }
}

/** sd41-2〜3: 削除の確認ダイアログ(fragment_event_host_delete.xml と同じ形)。 */
@Composable
private fun PostDeleteDialog(onConfirm: () -> Unit, onDismiss: () -> Unit) {
    KamattaDialog(
        title = "投稿を削除しますか？",
        message = "削除した投稿はタイムラインから消え、元に戻せません。",
        icon = Res.drawable.ic_delete,
        confirmText = "削除する",
        onConfirm = {
            onDismiss()
            onConfirm()
        },
        onDismiss = onDismiss,
    )
}

/**
 * 名前の下の小さい行(所属・「学科限定」・「編集済み」を「 · 」でつなぐ)。教職員は所属の代わりに名前の横のバッジを出す。
 * 何も無ければ空文字(行を出さない)。投稿カードとコメントのカードで使う。
 */
internal fun postSubtitle(post: PostItem): String = buildList {
    if (!post.author.isStaff) {
        post.author.affiliationSubtitle()?.let { add(it) }
    }
    if (post.visibility == "selected_departments") add("学科限定")
    // product-specs/投稿とDM.md: 更新日時が入っていれば「編集済み」表示
    if (post.isEdited) add("編集済み")
}.joinToString(" · ")

/**
 * 投稿詳細のコメント 1 件(fragment_post_detail.xml: 白・border の線・角丸 16・内側 15/13/15/1)。
 * 左にアバター 40dp、右に名前と相対時刻(高さ 22 以上)・本文 14sp・いいね/共有/コメントの数(幅は中身なり)と、右端の旗(自分のコメントは ⋯)。
 * コメントの「コメント N」は押す先が無いので数だけ出す。
 */
@Composable
fun CommentCard(
    post: PostItem,
    onToggleLike: () -> Unit,
    onToggleShare: () -> Unit,
    onDeleteConfirmed: (() -> Unit)? = null,
    onClickAuthor: ((Long) -> Unit)? = null,
    onReport: (() -> Unit)? = null,
    modifier: Modifier = Modifier,
) {
    var showDeleteDialog by remember { mutableStateOf(false) }
    if (showDeleteDialog && onDeleteConfirmed != null) {
        PostDeleteDialog(onConfirm = onDeleteConfirmed, onDismiss = { showDeleteDialog = false })
    }
    val shape = RoundedCornerShape(16.dp)
    Row(
        modifier = modifier
            .fillMaxWidth()
            .clip(shape)
            .background(KamattaColors.White)
            .border(1.dp, KamattaColors.Border, shape)
            .padding(start = 15.dp, top = 13.dp, end = 15.dp, bottom = 1.dp),
    ) {
        UserAvatar(
            iconUrl = post.author.iconUrl,
            displayName = post.author.displayName,
            size = 40.dp,
        )
        Column(modifier = Modifier.weight(1f).padding(start = 10.dp)) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(min = 22.dp)
                    .then(if (onClickAuthor != null) Modifier.clickable { onClickAuthor(post.author.userId) } else Modifier),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Row(modifier = Modifier.weight(1f), verticalAlignment = Alignment.CenterVertically) {
                    Text(
                        text = post.author.displayName.ifEmpty { "利用者" },
                        fontSize = KamattaTextSize.T14,
                        fontWeight = FontWeight.Bold,
                        color = KamattaColors.TextPrimary,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.weight(1f, fill = false),
                    )
                    if (post.author.isStaff) {
                        Spacer(Modifier.width(6.dp))
                        StatusBadge("教職員", KamattaColors.PrimaryContainer, KamattaColors.OnPrimaryContainer)
                    }
                }
                Spacer(Modifier.width(8.dp))
                Text(formatRelativeTime(post.postedAt), fontSize = KamattaTextSize.T12, color = KamattaColors.TextSecondary)
            }
            val subtitle = postSubtitle(post)
            if (subtitle.isNotEmpty()) {
                Text(
                    text = subtitle,
                    fontSize = KamattaTextSize.T11,
                    color = KamattaColors.TextSecondary,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            Text(
                text = post.body,
                fontSize = KamattaTextSize.T14,
                color = KamattaColors.TextPrimary,
                modifier = Modifier.padding(top = 2.dp),
            )
            // アイコンの並び(XML は上 -8・下 -4・左 -2 で本文と枠に寄せる)
            Row(
                modifier = Modifier.fillMaxWidth().overlapMargins(start = 2.dp, top = 8.dp, bottom = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                CommentActionButton(
                    icon = Res.drawable.ic_heart,
                    label = "いいね ${post.likeCount}",
                    color = if (post.likedByMe) KamattaColors.Error else KamattaColors.TextSecondary,
                    bold = post.likedByMe,
                    contentDescription = if (post.likedByMe) "いいねを取り消す" else "いいね",
                    onClick = onToggleLike,
                )
                CommentActionButton(
                    icon = Res.drawable.ic_share,
                    label = "共有 ${post.shareCount}",
                    color = if (post.sharedByMe) KamattaColors.OnPrimaryContainer else KamattaColors.TextSecondary,
                    bold = post.sharedByMe,
                    contentDescription = if (post.sharedByMe) "共有を取り消す" else "共有",
                    onClick = onToggleShare,
                )
                CommentActionButton(
                    icon = Res.drawable.ic_question,
                    label = "コメント ${post.commentCount}",
                    color = KamattaColors.TextSecondary,
                    bold = false,
                    contentDescription = "コメント",
                    onClick = null,
                )
                Spacer(Modifier.weight(1f))
                // 右端の旗・⋯ は XML で右へ -10dp はみ出す
                Box(Modifier.offset(x = 10.dp)) {
                    when {
                        post.canDelete && onDeleteConfirmed != null ->
                            PostMenuButton(listOf(PostMenuItem("削除", Res.drawable.ic_shape_a0d22, { showDeleteDialog = true }, danger = true)))
                        onReport != null && !post.canDelete -> ReportFlagButton(onReport)
                    }
                }
            }
        }
    }
}

/** コメントのいいね・共有・コメント(16dp アイコン + 12sp・高さ 44・左 2 右 14。onClick が null なら数だけ)。 */
@Composable
private fun CommentActionButton(
    icon: DrawableResource,
    label: String,
    color: androidx.compose.ui.graphics.Color,
    bold: Boolean,
    contentDescription: String,
    onClick: (() -> Unit)?,
) {
    Row(
        modifier = Modifier
            .heightIn(min = 44.dp)
            .then(
                if (onClick != null) {
                    Modifier
                        .minimumInteractiveComponentSize()
                        .clip(RoundedCornerShape(8.dp))
                        .clickable(onClick = onClick)
                        .semantics { this.contentDescription = contentDescription }
                } else {
                    Modifier
                },
            )
            .padding(start = 2.dp, end = 14.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        KamattaIcon(icon, null, 16.dp, color)
        Spacer(Modifier.width(6.dp))
        Text(label, fontSize = KamattaTextSize.T12, color = color, fontWeight = if (bold) FontWeight.Bold else FontWeight.Normal, maxLines = 1)
    }
}

/** 他人の投稿・コメントの旗(44dp・ic_flag 18dp。押せる範囲は 48dp 以上)。 */
@Composable
private fun ReportFlagButton(onReport: () -> Unit) {
    Box(
        modifier = Modifier
            // 見た目は 44dp のまま、押せる範囲は 48dp 以上にする
            .minimumInteractiveComponentSize()
            .width(44.dp)
            .heightIn(min = 44.dp)
            .clip(RoundedCornerShape(8.dp))
            .clickable(onClick = onReport)
            .semantics { contentDescription = "通報" },
        contentAlignment = Alignment.Center,
    ) {
        KamattaIcon(Res.drawable.ic_flag, null, 18.dp, KamattaColors.TextSecondary)
    }
}

/** 負の余白(XML の layout_margin が負の値)の代わり: 並びを上・左へずらし、上下の分だけ高さを詰める。 */
private fun Modifier.overlapMargins(start: Dp = 0.dp, top: Dp = 0.dp, bottom: Dp = 0.dp): Modifier = layout { measurable, constraints ->
    val startPx = start.roundToPx()
    val topPx = top.roundToPx()
    val bottomPx = bottom.roundToPx()
    val placeable = measurable.measure(constraints.copy(maxWidth = constraints.maxWidth + startPx))
    layout(minOf(placeable.width, constraints.maxWidth), (placeable.height - topPx - bottomPx).coerceAtLeast(0)) {
        placeable.place(-startPx, -topPx)
    }
}

/**
 * 「コメント N」を押したときの処理。コメントを開く先(onClickComment)が無ければカードを押したときと同じ所へ。
 * どちらも無い画面(投稿詳細の本体とコメント)では null を返し、押せない数だけの表示にする
 * (空の処理を付けると、押しても何も起きないボタンを TalkBack が押せると読み上げる)。
 */
internal fun commentActionClick(onClickComment: (() -> Unit)?, onClick: (() -> Unit)?): (() -> Unit)? =
    onClickComment ?: onClick

/**
 * いいね・共有・コメントの 1 つ(fragment_timeline.xml btn5: 16dp アイコン + 12sp・高さ 44・幅は均等)。
 * onClick が null なら押せない表示(数だけ。読み上げは「コメント N」の文字のまま)にする。
 */
@Composable
private fun RowScope.PostActionButton(
    icon: DrawableResource,
    label: String,
    active: Boolean,
    activeColor: androidx.compose.ui.graphics.Color,
    contentDescription: String,
    onClick: (() -> Unit)?,
) {
    val color = if (active) activeColor else KamattaColors.TextSecondary
    Row(
        modifier = Modifier
            .weight(1f)
            .minimumInteractiveComponentSize()
            .heightIn(min = 44.dp)
            .then(
                if (onClick != null) {
                    Modifier
                        .clip(RoundedCornerShape(8.dp))
                        .clickable(onClick = onClick)
                        .semantics { this.contentDescription = contentDescription }
                } else {
                    Modifier
                },
            )
            .padding(horizontal = 6.dp, vertical = 1.dp),
        horizontalArrangement = Arrangement.Center,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        KamattaIcon(icon, null, 16.dp, color)
        Spacer(Modifier.width(6.dp))
        Text(
            text = label,
            fontSize = KamattaTextSize.T12,
            color = color,
            fontWeight = if (active) FontWeight.Bold else FontWeight.Normal,
            maxLines = 1,
        )
    }
}

/** 自分の投稿の ⋯ と、開いたメニュー(fragment_profile_menu.xml: 白・角丸 14・影 8・幅 186)。 */
@Composable
private fun PostMenuButton(items: List<PostMenuItem>) {
    var open by remember { mutableStateOf(false) }
    Box {
        Box(
            modifier = Modifier
                .minimumInteractiveComponentSize()
                .width(44.dp)
                .heightIn(min = 44.dp)
                .clip(RoundedCornerShape(8.dp))
                .clickable { open = true }
                .semantics { contentDescription = "メニュー" },
            contentAlignment = Alignment.Center,
        ) {
            KamattaIcon(Res.drawable.ic_more, null, 18.dp, KamattaColors.TextSecondary)
        }
        KamattaDropdownMenu(expanded = open, onDismiss = { open = false }) {
            items.forEach { item ->
                KamattaMenuItem(
                    label = item.label,
                    icon = item.icon,
                    danger = item.danger,
                    onClick = {
                        open = false
                        item.onClick()
                    },
                )
            }
        }
    }
}

@Composable
private fun PollSection(
    poll: PostPoll,
    onVote: (Int) -> Unit,
) {
    val hasVoted = poll.myVote != null
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        poll.options.forEach { option ->
            val pct = if (poll.totalVotes > 0) {
                ((option.voteCount * 100) / poll.totalVotes).toInt()
            } else {
                0
            }
            val isMyChoice = poll.myVote == option.sortOrder
            val bg = if (isMyChoice) KamattaColors.PrimaryContainer else KamattaColors.Background
            val borderColor = if (isMyChoice) KamattaColors.Primary else KamattaColors.Border

            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(10.dp))
                    .background(bg)
                    .border(1.dp, borderColor, RoundedCornerShape(10.dp))
                    .then(
                        if (!hasVoted) {
                            Modifier.clickable { onVote(option.sortOrder) }
                        } else {
                            Modifier
                        },
                    )
                    .padding(horizontal = 12.dp, vertical = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                if (isMyChoice) {
                    KamattaIcon(Res.drawable.ic_shape_7fb9b, "投票した選択肢", 14.dp, KamattaColors.OnPrimaryContainer)
                    Spacer(Modifier.width(6.dp))
                }
                Text(
                    text = option.optionText,
                    fontSize = 13.sp,
                    fontWeight = if (isMyChoice) FontWeight.Bold else FontWeight.Normal,
                    color = KamattaColors.TextPrimary,
                    modifier = Modifier.weight(1f),
                )
                if (hasVoted) {
                    Text(
                        text = "$pct% (${option.voteCount}票)",
                        fontSize = 12.sp,
                        fontWeight = FontWeight.Bold,
                        color = KamattaColors.TextSecondary,
                    )
                }
            }
        }
        Text(
            text = if (hasVoted) "合計 ${poll.totalVotes}票" else "選択肢をタップして投票",
            fontSize = 11.sp,
            color = KamattaColors.TextSecondary,
        )
    }
}

/**
 * 投稿日時(backend は UTC の ISO-8601 で返す)を、日本時間の `M/d HH:mm` にする。
 * 文字列を切り出すと UTC のまま出てしまうので、必ず util/JstDate.kt を通す。
 */
internal fun formatPostedAt(iso: String): String = formatJstMonthDayTime(iso)
