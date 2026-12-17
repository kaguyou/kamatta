package jp.kamatta.app.ui

// sd16 通知画面(自分あての通知一覧・すべて/投稿/イベントのタブ・押したら投稿詳細/ユーザープロフィールへ)。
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
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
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
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import jp.kamatta.app.data.NotificationItem
import jp.kamatta.app.util.formatJstMonthDayTime
import kotlinx.coroutines.launch

/** 通知を押したときの行き先(sd16-11〜16)。 */
sealed interface NotificationDestination {
    data class PostDetail(val postId: Long) : NotificationDestination
    data class UserProfile(val userId: Long) : NotificationDestination
    data class EventDetail(val eventId: Long) : NotificationDestination
    data object None : NotificationDestination
}

/** sd16-11〜16: 通知の種類から押したときの行き先を決める(番号は product-specs/通知.md)。 */
fun notificationDestination(item: NotificationItem): NotificationDestination = when {
    item.eventId != null -> NotificationDestination.EventDetail(item.eventId)
    item.notificationKind == 4 && item.actor != null ->
        NotificationDestination.UserProfile(item.actor.userId)
    item.targetPostId != null -> NotificationDestination.PostDetail(item.targetPostId)
    else -> NotificationDestination.None
}

/** 通知の種類の見出し(product-specs/通知.md の 1〜12)。 */
fun notificationKindLabel(kind: Int): String = when (kind) {
    1 -> "いいね"
    2 -> "共有"
    3 -> "返信"
    4 -> "フォロー"
    5 -> "新しい投稿・イベント"
    6 -> "イベントへの参加・取り消し"
    7 -> "イベントチャット"
    8 -> "前日のお知らせ"
    10 -> "イベントの中止"
    11 -> "イベントの日時・場所の変更"
    12 -> "イベントの削除"
    else -> "お知らせ"
}

@Composable
fun NotificationsScreen(
    presenter: NotificationsPresenter,
    onBack: () -> Unit,
    onOpenPostDetail: (Long) -> Unit,
    onOpenUserProfile: (Long) -> Unit,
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
                ) {
                    TextButton(onClick = onBack) {
                        Text("戻る", color = KamattaColors.OnPrimaryContainer, fontWeight = FontWeight.Bold)
                    }
                    Text(
                        text = "通知",
                        fontSize = 18.sp,
                        fontWeight = FontWeight.Bold,
                        color = KamattaColors.TextPrimary,
                    )
                }
                // すべて / 投稿 / イベント(fragment_notifications.xml)
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 16.dp, vertical = 8.dp)
                        .clip(RoundedCornerShape(12.dp))
                        .background(KamattaColors.SurfaceVariant)
                        .padding(3.dp),
                ) {
                    NotificationTab.entries.forEach { tab ->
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
                HorizontalDivider(color = KamattaColors.Border)
            }
        },
    ) { innerPadding ->
        if (ui.isLoading && ui.notifications.isEmpty()) {
            Box(
                modifier = Modifier.fillMaxSize().padding(innerPadding),
                contentAlignment = Alignment.Center,
            ) {
                CircularProgressIndicator()
            }
            return@Scaffold
        }
        LazyColumn(
            modifier = Modifier.fillMaxSize().padding(innerPadding),
            contentPadding = PaddingValues(16.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            ui.errorMessage?.let { msg ->
                item { MessageBanner(msg, isError = true) }
            }
            ui.infoMessage?.let { msg ->
                item { MessageBanner(msg, isError = false) }
            }
            if (ui.notifications.isEmpty()) {
                item {
                    Text(
                        text = "通知はまだありません。",
                        fontSize = 13.sp,
                        color = KamattaColors.TextSecondary,
                        modifier = Modifier.padding(24.dp),
                    )
                }
            }
            items(ui.notifications, key = { it.notificationId }) { item ->
                NotificationRow(
                    item = item,
                    onClick = {
                        when (val dest = notificationDestination(item)) {
                            is NotificationDestination.PostDetail -> onOpenPostDetail(dest.postId)
                            is NotificationDestination.UserProfile -> onOpenUserProfile(dest.userId)
                            // sd16-15〜16: イベント詳細はイベントの画面ができてからつなぐ(#152)
                            is NotificationDestination.EventDetail -> presenter.showEventNotReadyNotice()
                            NotificationDestination.None -> Unit
                        }
                    },
                )
            }
        }
    }
}

@Composable
private fun NotificationRow(item: NotificationItem, onClick: () -> Unit) {
    Surface(
        modifier = Modifier.fillMaxWidth().clickable(onClick = onClick),
        shape = RoundedCornerShape(14.dp),
        // 取得前に未読だったものは色を付けて目立たせる
        color = if (item.wasRead) KamattaColors.Surface else KamattaColors.PrimaryContainer,
        border = BorderStroke(1.dp, KamattaColors.Border),
    ) {
        Row(modifier = Modifier.padding(12.dp)) {
            val actorName = item.actor?.displayName
            Box(
                modifier = Modifier
                    .size(36.dp)
                    .clip(CircleShape)
                    .background(KamattaColors.Avatar),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    text = actorName?.take(1)?.ifEmpty { null } ?: "!",
                    fontWeight = FontWeight.Bold,
                    color = KamattaColors.OnPrimaryContainer,
                )
            }
            Spacer(modifier = Modifier.width(10.dp))
            Column(modifier = Modifier.weight(1f)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(
                        text = notificationKindLabel(item.notificationKind),
                        fontSize = 11.sp,
                        fontWeight = FontWeight.Bold,
                        color = KamattaColors.OnPrimaryContainer,
                    )
                    Spacer(modifier = Modifier.weight(1f))
                    Text(
                        text = formatJstMonthDayTime(item.createdAt),
                        fontSize = 11.sp,
                        color = KamattaColors.TextSecondary,
                    )
                }
                Text(
                    text = if (actorName != null) "$actorName さん: ${item.detail}" else item.detail,
                    fontSize = 14.sp,
                    color = KamattaColors.TextPrimary,
                )
                // sd16-9: 返信の通知は自分の投稿を 1 行で出し、返信の内容を出す
                item.targetPostPreview?.let { preview ->
                    Text(
                        text = preview,
                        fontSize = 12.sp,
                        color = KamattaColors.TextSecondary,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                item.replyBody?.let { reply ->
                    Spacer(modifier = Modifier.height(2.dp))
                    Text(text = reply, fontSize = 13.sp, color = KamattaColors.TextPrimary)
                }
                item.eventTitle?.let { title ->
                    Text(text = title, fontSize = 12.sp, color = KamattaColors.TextSecondary)
                }
            }
        }
    }
}

@Composable
internal fun MessageBanner(message: String, isError: Boolean) {
    Surface(
        modifier = Modifier.fillMaxWidth(),
        shape = RoundedCornerShape(10.dp),
        color = if (isError) KamattaColors.ErrorContainer else KamattaColors.PrimaryContainer,
    ) {
        Text(
            text = message,
            fontSize = 12.sp,
            color = if (isError) KamattaColors.ErrorDark else KamattaColors.OnPrimaryContainer,
            modifier = Modifier.padding(10.dp),
        )
    }
}
