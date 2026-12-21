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

/**
 * 通知の 1 行に出す文(fragment_notifications.xml)。
 * [actorName] があれば太字で頭に出し、[joiner](「さんが」か「さん: 」)でつなぐ。[quote] は見出しの下の箱の 2 行目に出す補足。
 */
data class NotificationText(
    val actorName: String?,
    val joiner: String,
    val message: String,
    val quote: String?,
)

/**
 * イベントの中止の通知(10)のうち、主催者が理由を書いて中止したときの本文は「「題」は中止しました: 理由」(backend/src/app/events.rs の中止)。
 * 種別 10 はほかに「イベントは削除(中止)されました: 題」(events.rs の削除)と「「題」が主催者の退会により中止になりました」
 * (infra/pg_account_lifecycle.rs)の形でも作られる。この目印が無い形は、ほかの通知と同じく本文を見出しに出す。
 */
private const val CANCEL_MARKER = "」は中止しました: "

/**
 * 通知の本文(backend が作る `detail`)から、レイアウトの見出しの形を作る。
 * - いいね・共有・フォロー(1・2・4): 「名前さんがあなたの投稿にいいねしました」(本文のまま)
 * - 返信(3): 「名前さんがあなたの投稿に返信しました」(返信の本文は reply_body で下に出すので見出しに入れない)
 * - 主催者が理由を書いた中止(10、[CANCEL_MARKER] のある本文): 「参加中のイベントが中止になりました」と、箱の 2 行目に「理由：…」
 * - そのほか(「接頭: 中身」の形。削除・退会による中止の 10 も): 見出しは接頭、中身は箱の 2 行目に出す。
 *   ただし中身がイベントの題の先頭部分(題は本文に全文入る)か、投稿の引用と前方で重なるときは出さない
 */
fun notificationText(item: NotificationItem): NotificationText {
    val actor = item.actor?.displayName?.ifBlank { null }
    val kind = item.notificationKind
    if (kind == 10 && item.detail.contains(CANCEL_MARKER)) {
        val reason = item.detail.substringAfter(CANCEL_MARKER, missingDelimiterValue = "").trim()
        return NotificationText(
            actorName = null,
            joiner = "",
            message = "参加中のイベントが中止になりました",
            quote = reason.ifEmpty { null }?.let { "理由：$it" },
        )
    }
    val joiner = if (kind in 1..4) "さんが" else "さん: "
    if (kind == 3) {
        return NotificationText(actor, joiner, "あなたの投稿に返信しました", null)
    }
    val separator = item.detail.indexOf(": ")
    if (separator < 0) return NotificationText(actor, joiner, item.detail, null)
    val head = item.detail.substring(0, separator)
    val rest = item.detail.substring(separator + 2).trim()
    // 題との比較は「中身が題の先頭部分か」の向きだけ(質問の本文が題で始まっても消さない)。
    // 引用は本文より短く切られることがあるので両向き
    val duplicated = rest.isEmpty() ||
        item.eventTitle?.startsWith(rest) == true ||
        item.targetPostPreview?.let { it.startsWith(rest) || rest.startsWith(it) } == true
    return NotificationText(actor, joiner, head, if (duplicated) null else rest)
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
            val text = notificationText(item)
            // 見出し: 太字の名前 + 「さんが…しました」 + 小さい相対時刻(notifications_t06 の <b> と <small>)
            Text(
                text = buildAnnotatedString {
                    if (text.actorName != null) {
                        withStyle(SpanStyle(fontWeight = FontWeight.Bold)) { append(text.actorName) }
                        append(text.joiner)
                    }
                    append(text.message)
                    withStyle(SpanStyle(color = KamattaColors.TextSecondary, fontSize = KamattaTextSize.T12)) {
                        append(" ")
                        append(formatRelativeTime(item.createdAt))
                    }
                },
                fontSize = KamattaTextSize.T14,
                lineHeight = 22.sp,
                color = KamattaColors.TextPrimary,
            )
            // sd16-9: 投稿の通知は自分の投稿を引用の箱で出す(返信のときは 1 行、ほかは 3 行まで)
            item.targetPostPreview?.let { preview ->
                NotificationQuoteBox(style = QuoteStyle.Post) {
                    Text(
                        text = preview,
                        fontSize = KamattaTextSize.T13,
                        lineHeight = 19.5.sp,
                        color = KamattaColors.TextSecondary,
                        maxLines = if (item.replyBody != null) 1 else 3,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
            item.replyBody?.let { reply ->
                Text(
                    text = reply,
                    fontSize = KamattaTextSize.T14,
                    lineHeight = 21.sp,
                    color = KamattaColors.TextPrimary,
                    modifier = Modifier.padding(top = 14.dp),
                )
            }
            // イベントの通知: 題(太字)と補足(中止は理由)の箱。中止・変更・削除は赤い箱
            if (item.eventTitle != null || (item.targetPostPreview == null && text.quote != null)) {
                NotificationQuoteBox(style = if (alert) QuoteStyle.Alert else QuoteStyle.Event) {
                    Column {
                        item.eventTitle?.let { title ->
                            Text(
                                text = title,
                                fontSize = KamattaTextSize.T13,
                                fontWeight = FontWeight.Bold,
                                color = KamattaColors.TextPrimary,
                            )
                        }
                        text.quote?.let { quote ->
                            Text(
                                text = quote,
                                fontSize = KamattaTextSize.T13,
                                lineHeight = 19.5.sp,
                                color = if (alert) KamattaColors.C7A1C12 else KamattaColors.TextSecondary,
                                maxLines = 2,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                    }
                }
            }
        }
    }
}

/** 引用の箱の地と線。 */
private enum class QuoteStyle {
    /** 投稿の引用(bg_r12_background_line_border)。 */
    Post,

    /** イベント(bg_r12_clear_line_border: 地なし・線だけ)。 */
    Event,

    /** 中止・変更・削除(bg_r12_error_container_line_c_f5c2bc)。 */
    Alert,
}

/** 引用の箱(角丸 12・内側 13/9。地と線は [style])。 */
@Composable
private fun NotificationQuoteBox(style: QuoteStyle, content: @Composable () -> Unit) {
    val shape = RoundedCornerShape(12.dp)
    Box(
        modifier = Modifier
            .padding(top = 6.dp)
            .fillMaxWidth()
            .clip(shape)
            .then(
                when (style) {
                    QuoteStyle.Post -> Modifier.background(KamattaColors.Background)
                    QuoteStyle.Event -> Modifier
                    QuoteStyle.Alert -> Modifier.background(KamattaColors.ErrorContainer)
                },
            )
            .border(1.dp, if (style == QuoteStyle.Alert) KamattaColors.CF5C2BC else KamattaColors.Border, shape)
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
