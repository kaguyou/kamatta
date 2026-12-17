package jp.kamatta.app.ui

// sd39 投稿へのリアクション(共通)・sd41 投稿の削除(共通) を含む共通の投稿カード UI。
import androidx.compose.foundation.BorderStroke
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
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import jp.kamatta.app.data.PostItem
import jp.kamatta.app.data.PostPoll

@Composable
fun PostCard(
    post: PostItem,
    onClick: (() -> Unit)? = null,
    onToggleLike: () -> Unit,
    onToggleShare: () -> Unit,
    onClickComment: (() -> Unit)? = null,
    onVotePoll: ((Int) -> Unit)? = null,
    onDeleteConfirmed: (() -> Unit)? = null,
    maxBodyLines: Int = Int.MAX_VALUE,
    // sd22-1: 投稿者を押したらユーザープロフィール画面へ(null なら押せない)
    onClickAuthor: ((Long) -> Unit)? = null,
    // sd06-1: 他人の投稿の「通報」(null なら出さない)
    onReport: (() -> Unit)? = null,
    // sd19-25・36: 自分のプロフィールの投稿だけに出す「編集」「固定」などの追加ボタン
    extraActions: (@Composable RowScope.() -> Unit)? = null,
) {
    var showDeleteDialog by remember { mutableStateOf(false) }

    if (showDeleteDialog && onDeleteConfirmed != null) {
        // sd41-2〜3: 削除の確認ダイアログ
        AlertDialog(
            onDismissRequest = { showDeleteDialog = false },
            title = { Text("投稿を削除しますか？", fontWeight = FontWeight.Bold) },
            text = { Text("削除した投稿はタイムラインから消え、元に戻せません。") },
            confirmButton = {
                TextButton(
                    onClick = {
                        showDeleteDialog = false
                        onDeleteConfirmed()
                    },
                    colors = ButtonDefaults.textButtonColors(contentColor = KamattaColors.Error),
                ) {
                    Text("削除", fontWeight = FontWeight.Bold)
                }
            },
            dismissButton = {
                TextButton(onClick = { showDeleteDialog = false }) {
                    Text("キャンセル")
                }
            },
        )
    }

    val cardModifier = Modifier
        .fillMaxWidth()
        .then(if (onClick != null) Modifier.clickable(onClick = onClick) else Modifier)

    Surface(
        modifier = cardModifier,
        shape = RoundedCornerShape(16.dp),
        color = KamattaColors.Surface,
        border = BorderStroke(1.dp, KamattaColors.Border),
    ) {
        Column(modifier = Modifier.padding(14.dp)) {
            if (!post.sharedByDisplayName.isNullOrBlank()) {
                Text(
                    text = "${post.sharedByDisplayName} さんが共有",
                    fontSize = 11.sp,
                    color = KamattaColors.TextSecondary,
                    fontWeight = FontWeight.Bold,
                )
                Spacer(modifier = Modifier.height(6.dp))
            }

            // 投稿者ヘッダー
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .then(
                        if (onClickAuthor != null) {
                            Modifier.clickable { onClickAuthor(post.author.userId) }
                        } else {
                            Modifier
                        },
                    ),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(
                    modifier = Modifier
                        .size(38.dp)
                        .clip(CircleShape)
                        .background(KamattaColors.Avatar),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        text = post.author.displayName.take(1).ifEmpty { "?" },
                        fontSize = 15.sp,
                        fontWeight = FontWeight.Bold,
                        color = KamattaColors.OnPrimaryContainer,
                    )
                }
                Spacer(modifier = Modifier.width(10.dp))
                Column(modifier = Modifier.weight(1f)) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        Text(
                            text = post.author.displayName.ifEmpty { "利用者" },
                            fontSize = 14.sp,
                            fontWeight = FontWeight.Bold,
                            color = KamattaColors.TextPrimary,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        if (post.author.isStaff) {
                            // product-specs/アカウントと設定.md: 教職員バッジ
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
                    val subtitle = buildList {
                        if (!post.author.isStaff) {
                            post.author.affiliationSubtitle()?.let { add(it) }
                        }
                        if (post.visibility == "selected_departments") {
                            add("学科限定")
                        }
                    }.joinToString(" ・ ")
                    if (subtitle.isNotEmpty()) {
                        Text(
                            text = subtitle,
                            fontSize = 11.sp,
                            color = KamattaColors.TextSecondary,
                        )
                    }
                }
                Column(horizontalAlignment = Alignment.End) {
                    Text(
                        text = formatPostedAt(post.postedAt),
                        fontSize = 11.sp,
                        color = KamattaColors.TextSecondary,
                    )
                    if (post.isEdited) {
                        // product-specs/投稿とDM.md: 更新日時が入っていれば「編集済み」表示
                        Text(
                            text = "編集済み",
                            fontSize = 11.sp,
                            fontWeight = FontWeight.Bold,
                            color = KamattaColors.OnPrimaryContainer,
                        )
                    }
                }
            }

            if (!post.place.isNullOrBlank()) {
                Spacer(modifier = Modifier.height(6.dp))
                Surface(
                    shape = RoundedCornerShape(8.dp),
                    color = KamattaColors.SurfaceVariant,
                ) {
                    Text(
                        text = "場所: ${post.place}",
                        fontSize = 11.sp,
                        color = KamattaColors.TextSecondary,
                        modifier = Modifier.padding(horizontal = 8.dp, vertical = 3.dp),
                    )
                }
            }

            Spacer(modifier = Modifier.height(8.dp))
            Text(
                text = post.body,
                fontSize = 14.sp,
                lineHeight = 21.sp,
                color = KamattaColors.TextPrimary,
                maxLines = maxBodyLines,
                overflow = TextOverflow.Ellipsis,
            )

            // 添付写真・動画プレビュー帯
            if (post.media.isNotEmpty()) {
                Spacer(modifier = Modifier.height(8.dp))
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    post.media.forEach { item ->
                        val kindLabel = if (item.fileKind == "video") "動画" else "写真 ${item.sortOrder}"
                        Surface(
                            modifier = Modifier.fillMaxWidth(),
                            shape = RoundedCornerShape(10.dp),
                            color = KamattaColors.PrimaryContainer,
                            border = BorderStroke(1.dp, KamattaColors.Avatar),
                        ) {
                            Row(
                                modifier = Modifier.padding(horizontal = 12.dp, vertical = 10.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.SpaceBetween,
                            ) {
                                Text(
                                    text = "添付: $kindLabel",
                                    fontSize = 12.sp,
                                    fontWeight = FontWeight.Bold,
                                    color = KamattaColors.OnPrimaryContainer,
                                )
                                Text(
                                    text = "署名URL取得済み",
                                    fontSize = 11.sp,
                                    color = KamattaColors.TextSecondary,
                                )
                            }
                        }
                    }
                }
            }

            // アンケート表示・投票(sd39-35〜46)
            if (post.poll != null) {
                Spacer(modifier = Modifier.height(10.dp))
                PollSection(
                    poll = post.poll,
                    onVote = { sortOrder -> onVotePoll?.invoke(sortOrder) },
                )
            }

            Spacer(modifier = Modifier.height(8.dp))
            HorizontalDivider(color = KamattaColors.Divider)

            // アクションバー(いいね・共有・コメント・自分の投稿削除)
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                TextButton(onClick = onToggleLike) {
                    Text(
                        text = if (post.likedByMe) "いいね済 ${post.likeCount}" else "いいね ${post.likeCount}",
                        fontSize = 12.sp,
                        fontWeight = if (post.likedByMe) FontWeight.Bold else FontWeight.Normal,
                        color = if (post.likedByMe) KamattaColors.Error else KamattaColors.TextSecondary,
                    )
                }
                TextButton(onClick = onToggleShare) {
                    Text(
                        text = if (post.sharedByMe) "共有済 ${post.shareCount}" else "共有 ${post.shareCount}",
                        fontSize = 12.sp,
                        fontWeight = if (post.sharedByMe) FontWeight.Bold else FontWeight.Normal,
                        color = if (post.sharedByMe) KamattaColors.OnPrimaryContainer else KamattaColors.TextSecondary,
                    )
                }
                if (onClickComment != null) {
                    TextButton(onClick = onClickComment) {
                        Text(
                            text = "コメント ${post.commentCount}",
                            fontSize = 12.sp,
                            color = KamattaColors.TextSecondary,
                        )
                    }
                }
                if (post.canDelete && onDeleteConfirmed != null) {
                    TextButton(onClick = { showDeleteDialog = true }) {
                        Text(
                            text = "削除",
                            fontSize = 12.sp,
                            fontWeight = FontWeight.Bold,
                            color = KamattaColors.Error,
                        )
                    }
                }
                if (onReport != null && !post.canDelete) {
                    TextButton(onClick = onReport) {
                        Text(
                            text = "通報",
                            fontSize = 12.sp,
                            color = KamattaColors.TextSecondary,
                        )
                    }
                }
            }
            if (extraActions != null) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.End,
                    content = extraActions,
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
                Text(
                    text = if (isMyChoice) "✓ ${option.optionText}" else option.optionText,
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

internal fun formatPostedAt(iso: String): String {
    // ISO 8601 ("2026-12-17T10:30:00Z") を簡潔な "12/17 10:30" 形式に整形
    return if (iso.length >= 16 && iso[4] == '-' && iso[7] == '-' && iso[10] == 'T') {
        "${iso.substring(5, 7)}/${iso.substring(8, 10)} ${iso.substring(11, 16)}"
    } else {
        iso
    }
}
