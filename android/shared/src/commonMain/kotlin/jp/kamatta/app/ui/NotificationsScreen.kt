package jp.kamatta.app.ui

// sd16 通知画面(自分あての通知一覧・すべて/投稿/イベントのタブ・押したら投稿詳細/ユーザープロフィール/イベント詳細へ)。
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import jp.kamatta.app.data.NotificationItem
import jp.kamatta.app.generated.resources.Res
import jp.kamatta.app.generated.resources.ic_calendar_20
import jp.kamatta.app.generated.resources.ic_cancel_20
import jp.kamatta.app.util.formatRelativeTime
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
    onOpenEventDetail: (Long) -> Unit,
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
            Column {
                // fragment_notifications.xml: primary_container の四角に戻る+「通知」、ベルなし
                BackTopBar(title = "通知", onBack = onBack)
                // すべて / 投稿 / イベント(下線のタブ)
                val tabs = NotificationTab.entries
                UnderlineTabs(
                    labels = tabs.map { it.label },
                    selectedIndex = tabs.indexOf(ui.selectedTab),
                    onSelect = { index -> scope.launch { presenter.selectTab(tabs[index]) } },
                )
            }
        },
    ) { innerPadding ->
        if (ui.isLoading && ui.notifications.isEmpty()) {
            LoadingBox(Modifier.padding(innerPadding))
            return@Scaffold
        }
        LazyColumn(
            modifier = Modifier.fillMaxSize().padding(innerPadding),
            contentPadding = PaddingValues(bottom = 16.dp),
        ) {
            ui.errorMessage?.let { msg ->
                item { Box(Modifier.padding(16.dp)) { MessageBanner(msg, isError = true) } }
            }
            ui.infoMessage?.let { msg ->
                item { Box(Modifier.padding(16.dp)) { MessageBanner(msg, isError = false) } }
            }
            if (ui.notifications.isEmpty()) {
                item {
                    EmptyStateBox(text = "通知はまだありません。")
                }
            }
            items(ui.notifications, key = { it.notificationId }) { item ->
                NotificationRow(
                    item = item,
                    onClick = {
                        presenter.openNotification(
                            item = item,
                            onOpenPostDetail = onOpenPostDetail,
                            onOpenUserProfile = onOpenUserProfile,
                            onOpenEventDetail = onOpenEventDetail,
                        )
                    },
                )
            }
        }
    }
}

/** イベントの中止・日時や場所の変更・削除(10〜12)は赤い枠で出す。 */
private fun isEventAlert(kind: Int): Boolean = kind in 10..12

/** 通知の 1 行(fragment_notifications.xml: 白・下線・アバター 40・本文 14sp・引用の箱・相対時刻)。 */
@Composable
private fun NotificationRow(item: NotificationItem, onClick: () -> Unit) {
    val actorName = item.actor?.displayName
    val alert = isEventAlert(item.notificationKind)
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClick = onClick)
            // 取得前に未読だったものは色を付けて目立たせる
            .background(if (item.wasRead) KamattaColors.White else KamattaColors.PrimaryContainerA80)
            .bottomBorder(KamattaColors.Border)
            .padding(start = 16.dp, top = 12.dp, end = 16.dp, bottom = 13.dp),
    ) {
        when {
            item.actor != null -> UserAvatar(
                iconUrl = item.actor.iconUrl,
                displayName = actorName.orEmpty(),
                size = 40.dp,
            )
            // イベントの通知: 40dp の角丸 12 の四角にカレンダー(中止・変更・削除は赤い地に ✕)
            else -> Box(
                modifier = Modifier
                    .size(40.dp)
                    .clip(RoundedCornerShape(12.dp))
                    .background(if (alert) KamattaColors.ErrorContainer else KamattaColors.PrimaryContainer),
                contentAlignment = Alignment.Center,
            ) {
                KamattaIcon(
                    if (alert) Res.drawable.ic_cancel_20 else Res.drawable.ic_calendar_20,
                    null,
                    20.dp,
                    if (alert) KamattaColors.ErrorDark else KamattaColors.OnPrimaryContainer,
                )
            }
        }
        Column(modifier = Modifier.weight(1f).padding(start = 10.dp)) {
            Text(
                text = buildAnnotatedString {
                    if (actorName != null) {
                        withStyle(SpanStyle(fontWeight = FontWeight.Bold)) { append(actorName) }
                        append(" さん: ")
                    }
                    append(item.detail)
                    withStyle(SpanStyle(color = KamattaColors.TextSecondary, fontSize = KamattaTextSize.T12)) {
                        append("  ")
                        append(formatRelativeTime(item.createdAt))
                    }
                },
                fontSize = KamattaTextSize.T14,
                lineHeight = 22.sp,
                color = KamattaColors.TextPrimary,
            )
            // sd16-9: 返信の通知は自分の投稿を引用の箱で出し、返信の内容を出す
            item.targetPostPreview?.let { preview ->
                NotificationQuoteBox(alert = false) {
                    Text(
                        text = preview,
                        fontSize = KamattaTextSize.T13,
                        color = KamattaColors.TextSecondary,
                        maxLines = 3,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
            item.replyBody?.let { reply ->
                Text(
                    text = reply,
                    fontSize = KamattaTextSize.T14,
                    color = KamattaColors.TextPrimary,
                    modifier = Modifier.padding(top = 6.dp),
                )
            }
            item.eventTitle?.let { title ->
                NotificationQuoteBox(alert = alert) {
                    Text(
                        text = title,
                        fontSize = KamattaTextSize.T13,
                        fontWeight = FontWeight.Bold,
                        color = KamattaColors.TextPrimary,
                    )
                }
            }
        }
    }
}

/** 引用の箱(角丸 12・線 border。中止などは error_container の地と淡い赤の線)。 */
@Composable
private fun NotificationQuoteBox(alert: Boolean, content: @Composable () -> Unit) {
    val shape = RoundedCornerShape(12.dp)
    Box(
        modifier = Modifier
            .padding(top = 6.dp)
            .fillMaxWidth()
            .clip(shape)
            .background(if (alert) KamattaColors.ErrorContainer else KamattaColors.Background)
            .border(1.dp, if (alert) KamattaColors.CF5C2BC else KamattaColors.Border, shape)
            .padding(horizontal = 13.dp, vertical = 9.dp),
    ) {
        content()
    }
}

/** 画面の上に出すお知らせ(誤りは ErrorBanner、それ以外は InfoBanner)。通報・ユーザープロフィールでも使う。 */
@Composable
internal fun MessageBanner(message: String, isError: Boolean) {
    if (isError) ErrorBanner(message = message) else InfoBanner(message = message)
}
