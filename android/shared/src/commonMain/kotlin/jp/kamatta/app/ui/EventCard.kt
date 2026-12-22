package jp.kamatta.app.ui

// sd07 イベント一覧の 1 件(fragment_events.xml のカード: 白・border の線・角丸 18・内側 15)と、イベント画面で共通に使う小さな部品。
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import jp.kamatta.app.data.EventListItemDto
import jp.kamatta.app.generated.resources.Res
import jp.kamatta.app.generated.resources.ic_calendar_20
import jp.kamatta.app.generated.resources.ic_delete
import jp.kamatta.app.generated.resources.ic_edit_18
import jp.kamatta.app.generated.resources.ic_flag
import jp.kamatta.app.generated.resources.ic_heart_18
import jp.kamatta.app.generated.resources.ic_more
import jp.kamatta.app.generated.resources.ic_shape_a0d22
import jp.kamatta.app.generated.resources.ic_share_18
import jp.kamatta.app.util.formatJstEventDateTime
import jp.kamatta.app.util.resolveMediaUrl

/** 参加人数の表示(「56 / 60人が参加」「27人が参加」)。 */
fun participantLabel(hasCapacity: Boolean, capacity: Int?, participantCount: Long): String =
    if (hasCapacity && capacity != null) "$participantCount / ${capacity}人が参加" else "${participantCount}人が参加"

@Composable
fun EventCard(
    event: EventListItemDto,
    onClick: () -> Unit,
    onToggleLike: () -> Unit,
    onToggleShare: () -> Unit,
    onEdit: () -> Unit,
    onDeleteConfirmed: () -> Unit,
    onReport: (() -> Unit)? = null,
) {
    var menuOpen by remember { mutableStateOf(false) }
    var confirmDelete by remember { mutableStateOf(false) }

    if (confirmDelete) {
        EventDeleteConfirmDialog(
            title = event.title,
            onConfirm = {
                confirmDelete = false
                onDeleteConfirmed()
            },
            onDismiss = { confirmDelete = false },
        )
    }

    // sd07-9: 中止したイベントは薄く(alpha 0.5)して題名に取り消し線と「中止」(fragment_events.xml の 1 件目)
    val canceled = event.isCanceled
    val faded = if (canceled) Modifier.alpha(0.5f) else Modifier
    KamattaCard(
        cornerRadius = 18.dp,
        background = if (canceled) KamattaColors.CFAFBFC else KamattaColors.White,
        onClick = onClick,
    ) {
        Column(modifier = Modifier.padding(15.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Box(
                    modifier = Modifier
                        .size(40.dp)
                        .then(faded)
                        .clip(RoundedCornerShape(12.dp))
                        .background(KamattaColors.PrimaryContainer),
                    contentAlignment = Alignment.Center,
                ) {
                    KamattaIcon(Res.drawable.ic_calendar_20, null, 20.dp, KamattaColors.OnPrimaryContainer)
                }
                Spacer(Modifier.width(10.dp))
                Column(modifier = Modifier.weight(1f)) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text(
                            text = event.title,
                            fontSize = KamattaTextSize.T16,
                            fontWeight = FontWeight.Bold,
                            color = KamattaColors.TextPrimary,
                            textDecoration = if (canceled) TextDecoration.LineThrough else null,
                            // fragment_events.xml: 中止したカードの題は 1 行で切る(ほかは折り返す。長い題は 2 行まで)
                            maxLines = if (canceled) 1 else 2,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.weight(1f, fill = false).then(faded),
                        )
                        if (canceled) {
                            Spacer(Modifier.width(8.dp))
                            StatusBadge("中止", KamattaColors.Error, KamattaColors.White, cornerRadius = 9.dp)
                        }
                    }
                    Text(
                        text = "${formatJstEventDateTime(event.startsAt)} · ${event.venueSummary()}",
                        fontSize = KamattaTextSize.T12,
                        color = KamattaColors.TextSecondary,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.padding(top = 2.dp).then(faded),
                    )
                }
                Column(horizontalAlignment = Alignment.End, verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    if (event.isOrganizer) {
                        StatusBadge("自分のイベント", KamattaColors.PrimaryContainer, KamattaColors.OnPrimaryContainer)
                    }
                    if (!canceled) {
                        if (event.isEntryClosed) {
                            StatusBadge("受付終了", KamattaColors.SurfaceVariant, KamattaColors.TextSecondary)
                        } else if (event.remainingCapacity != null) {
                            // 「残り僅か」の基準は決めていないので、残りの人数をそのまま出す(#149)
                            val rest = event.remainingCapacity
                            StatusBadge(
                                if (rest > 0) "残り${rest}名" else "定員に達しました",
                                KamattaColors.CFFE9C7,
                                KamattaColors.C8A4B00,
                            )
                        }
                    }
                }
            }

            if (canceled && !event.description.isNullOrBlank()) {
                Text(
                    text = event.description,
                    fontSize = KamattaTextSize.T13,
                    lineHeight = 21.sp,
                    color = KamattaColors.TextPrimary,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.padding(top = 10.dp).then(faded),
                )
            } else if (!canceled && !event.description.isNullOrBlank()) {
                Text(
                    text = event.description,
                    fontSize = KamattaTextSize.T13,
                    lineHeight = 21.sp,
                    color = KamattaColors.TextPrimary,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.padding(top = 10.dp),
                )
            }

            if (!canceled && resolveMediaUrl(LocalApiBaseUrl.current, event.coverImageUrl) != null) {
                KamattaAsyncImage(
                    rawUrl = event.coverImageUrl,
                    contentDescription = "${event.title}のカバー画像",
                    modifier = Modifier
                        .padding(top = 10.dp)
                        .fillMaxWidth()
                        .height(166.dp)
                        .clip(RoundedCornerShape(14.dp)),
                )
            }

            Row(modifier = Modifier.padding(top = 10.dp), verticalAlignment = Alignment.CenterVertically) {
                if (canceled) {
                    Text(
                        text = "中止しました",
                        fontSize = KamattaTextSize.T12,
                        fontWeight = FontWeight.Bold,
                        color = KamattaColors.TextSecondary,
                        modifier = Modifier.weight(1f),
                    )
                } else {
                    AvatarStack(count = event.participantCount.toInt())
                    if (event.participantCount > 0) Spacer(Modifier.width(8.dp))
                    Text(
                        text = participantLabel(event.hasCapacity, event.capacity, event.participantCount),
                        fontSize = KamattaTextSize.T12,
                        color = KamattaColors.TextSecondary,
                        maxLines = 1,
                        modifier = Modifier.weight(1f),
                    )
                    IconCountButton(
                        icon = Res.drawable.ic_heart_18,
                        text = event.likeCount.toString(),
                        onClick = onToggleLike,
                        contentDescription = if (event.likedByMe) "いいねを取り消す" else "いいね",
                        tint = if (event.likedByMe) KamattaColors.Error else KamattaColors.TextSecondary,
                    )
                    Spacer(Modifier.width(4.dp))
                    IconCountButton(
                        icon = Res.drawable.ic_share_18,
                        text = event.shareCount.toString(),
                        onClick = onToggleShare,
                        contentDescription = if (event.sharedByMe) "共有を取り消す" else "共有",
                        tint = if (event.sharedByMe) KamattaColors.OnPrimaryContainer else KamattaColors.TextSecondary,
                    )
                }
                if (event.isOrganizer || onReport != null) {
                    Spacer(Modifier.width(4.dp))
                    Box {
                        // sd07-76〜77・sd40: 自分のイベントの … から編集・削除 / sd06-1: 主催者以外は … から通報
                        IconCountButton(
                            icon = Res.drawable.ic_more,
                            text = "",
                            onClick = { menuOpen = true },
                            contentDescription = "メニュー",
                        )
                        KamattaDropdownMenu(expanded = menuOpen, onDismiss = { menuOpen = false }) {
                            if (event.isOrganizer) {
                                if (!canceled) {
                                    KamattaMenuItem(
                                        label = "編集",
                                        icon = Res.drawable.ic_edit_18,
                                        onClick = {
                                            menuOpen = false
                                            onEdit()
                                        },
                                    )
                                }
                                KamattaMenuItem(
                                    label = "削除",
                                    icon = Res.drawable.ic_shape_a0d22,
                                    danger = true,
                                    onClick = {
                                        menuOpen = false
                                        confirmDelete = true
                                    },
                                )
                            } else if (onReport != null) {
                                KamattaMenuItem(
                                    label = "このイベントを通報",
                                    icon = Res.drawable.ic_flag,
                                    onClick = {
                                        menuOpen = false
                                        onReport()
                                    },
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}

/**
 * sd40 の削除確認(fragment_event_host_delete.xml「イベントと質問のやりとりがすべて削除され、元に戻せません。」の「イベント」を題にする)。
 * sd40-9 で参加者に中止の通知が届くので、その一文を足す。
 */
@Composable
fun EventDeleteConfirmDialog(title: String, onConfirm: () -> Unit, onDismiss: () -> Unit) {
    KamattaDialog(
        title = "イベントを削除しますか？",
        message = "「$title」と質問のやりとりがすべて削除され、元に戻せません。参加している人には中止のお知らせが届きます。",
        icon = Res.drawable.ic_delete,
        confirmText = "削除する",
        onConfirm = onConfirm,
        onDismiss = onDismiss,
    )
}

/** 札(StatusBadge と同じ形。イベント画面の既存の呼び出し用)。 */
@Composable
fun EventBadge(label: String, background: Color, foreground: Color) {
    StatusBadge(label, background, foreground)
}

/** 選べる項目 1 つ(並び順・建物・階・施設など。bottom_sheet_filter.xml の選択肢チップ)。 */
@Composable
fun EventPill(label: String, selected: Boolean, onClick: () -> Unit, enabled: Boolean = true) {
    OptionChip(label = label, selected = selected, onClick = onClick, enabled = enabled)
}
