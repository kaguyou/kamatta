package jp.kamatta.app.ui

// sd07 イベント一覧の 1 件(fragment_events.xml のカード)と、イベント画面で共通に使う小さな部品。
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.ui.draw.clip
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import jp.kamatta.app.data.EventListItemDto
import jp.kamatta.app.util.formatJstMonthDayTime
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

    Surface(
        onClick = onClick,
        shape = RoundedCornerShape(12.dp),
        color = KamattaColors.Surface,
        border = BorderStroke(1.dp, KamattaColors.Border),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Column(modifier = Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            val coverUrl = resolveMediaUrl(LocalApiBaseUrl.current, event.coverImageUrl)
            if (coverUrl != null) {
                KamattaAsyncImage(
                    model = coverUrl,
                    contentDescription = "${event.title}のカバー画像",
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(156.dp)
                        .clip(RoundedCornerShape(10.dp)),
                )
            }
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    text = event.title,
                    fontSize = 16.sp,
                    fontWeight = FontWeight.Bold,
                    color = KamattaColors.TextPrimary,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f),
                )
                // sd07-9: 中止したイベントには中止の印を付ける
                if (event.isCanceled) {
                    EventBadge("中止", KamattaColors.ErrorContainer, KamattaColors.ErrorDark)
                }
                if (event.isOrganizer) {
                    Spacer(modifier = Modifier.width(6.dp))
                    EventBadge("自分のイベント", KamattaColors.PrimaryContainer, KamattaColors.OnPrimaryContainer)
                    // sd07-76〜77・sd40: 自分のイベントの … から編集・削除
                    Box {
                        TextButton(onClick = { menuOpen = true }) {
                            Text("…", color = KamattaColors.TextSecondary, fontWeight = FontWeight.Bold)
                        }
                        DropdownMenu(expanded = menuOpen, onDismissRequest = { menuOpen = false }) {
                            if (!event.isCanceled) {
                                DropdownMenuItem(
                                    text = { Text("編集") },
                                    onClick = {
                                        menuOpen = false
                                        onEdit()
                                    },
                                )
                            }
                            DropdownMenuItem(
                                text = { Text("削除", color = KamattaColors.Error) },
                                onClick = {
                                    menuOpen = false
                                    confirmDelete = true
                                },
                            )
                        }
                    }
                } else if (onReport != null) {
                    // sd06-1: 主催者以外のイベントの … から通報画面へ
                    Box {
                        TextButton(onClick = { menuOpen = true }) {
                            Text("…", color = KamattaColors.TextSecondary, fontWeight = FontWeight.Bold)
                        }
                        DropdownMenu(expanded = menuOpen, onDismissRequest = { menuOpen = false }) {
                            DropdownMenuItem(
                                text = { Text("このイベントを通報") },
                                onClick = {
                                    menuOpen = false
                                    onReport()
                                },
                            )
                        }
                    }
                }
            }
            Text(
                text = "${formatJstMonthDayTime(event.startsAt)} · ${event.venueSummary()}",
                fontSize = 13.sp,
                color = KamattaColors.TextSecondary,
            )
            if (event.isCanceled) {
                Text(
                    text = "中止しました" + (event.cancelReason?.let { "（$it）" } ?: ""),
                    fontSize = 13.sp,
                    color = KamattaColors.ErrorDark,
                )
            } else if (!event.description.isNullOrBlank()) {
                Text(
                    text = event.description,
                    fontSize = 13.sp,
                    color = KamattaColors.TextPrimary,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            HorizontalDivider(color = KamattaColors.Divider)
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    text = participantLabel(event.hasCapacity, event.capacity, event.participantCount),
                    fontSize = 12.sp,
                    color = KamattaColors.TextSecondary,
                    modifier = Modifier.weight(1f),
                )
                if (event.isEntryClosed && !event.isCanceled) {
                    EventBadge("受付終了", KamattaColors.SurfaceVariant, KamattaColors.TextSecondary)
                } else if (event.remainingCapacity != null && !event.isCanceled) {
                    // 「残り僅か」の基準は決めていないので、残りの人数をそのまま出す(#149)
                    val rest = event.remainingCapacity
                    EventBadge(
                        if (rest > 0) "残り${rest}名" else "定員に達しました",
                        KamattaColors.ErrorSurface,
                        KamattaColors.ErrorTextDark,
                    )
                }
                TextButton(onClick = onToggleLike) {
                    Text(
                        text = "${if (event.likedByMe) "♥" else "♡"} ${event.likeCount}",
                        fontSize = 13.sp,
                        color = if (event.likedByMe) KamattaColors.Error else KamattaColors.TextSecondary,
                    )
                }
                TextButton(onClick = onToggleShare) {
                    Text(
                        text = "共有 ${event.shareCount}",
                        fontSize = 13.sp,
                        fontWeight = if (event.sharedByMe) FontWeight.Bold else FontWeight.Normal,
                        color = if (event.sharedByMe) KamattaColors.OnPrimaryContainer else KamattaColors.TextSecondary,
                    )
                }
            }
        }
    }
}

/** sd40 の削除確認(fragment_event_host_delete.xml)。 */
@Composable
fun EventDeleteConfirmDialog(title: String, onConfirm: () -> Unit, onDismiss: () -> Unit) {
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("イベントを削除しますか？") },
        text = { Text("「$title」を削除します。参加している人には中止のお知らせが届きます。元に戻せません。") },
        confirmButton = {
            TextButton(onClick = onConfirm) { Text("削除する", color = KamattaColors.Error) }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text("キャンセル") }
        },
    )
}

@Composable
fun EventBadge(label: String, background: Color, foreground: Color) {
    Surface(shape = RoundedCornerShape(6.dp), color = background) {
        Text(
            text = label,
            fontSize = 11.sp,
            fontWeight = FontWeight.Bold,
            color = foreground,
            modifier = Modifier.padding(horizontal = 6.dp, vertical = 2.dp),
        )
    }
}

/** 選べる項目 1 つ(並び順・建物・階・施設など)。 */
@Composable
fun EventPill(label: String, selected: Boolean, onClick: () -> Unit, enabled: Boolean = true) {
    Surface(
        onClick = onClick,
        enabled = enabled,
        shape = RoundedCornerShape(12.dp),
        color = if (selected) KamattaColors.Primary else KamattaColors.Surface,
        border = if (selected) null else BorderStroke(1.dp, KamattaColors.BorderStrong),
    ) {
        Text(
            text = label,
            fontSize = 13.sp,
            fontWeight = FontWeight.Bold,
            color = if (enabled) KamattaColors.TextPrimary else KamattaColors.TextSecondary,
            modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp),
        )
    }
}
