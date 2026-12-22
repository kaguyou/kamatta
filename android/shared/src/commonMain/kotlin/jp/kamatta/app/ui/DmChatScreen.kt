package jp.kamatta.app.ui

// sd18 DMトーク画面(1対1チャット・写真/動画添付・メッセージ通報・5秒ポーリング: ADR-0092・過去ページング: ADR-0100)。
// レイアウト参照: docs/references/android-layout/.../fragment_dm_chat.xml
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
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Surface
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
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import jp.kamatta.app.data.DmMessageItem
import jp.kamatta.app.generated.resources.Res
import jp.kamatta.app.generated.resources.ic_add_22
import jp.kamatta.app.generated.resources.ic_camera
import jp.kamatta.app.generated.resources.ic_close_12
import jp.kamatta.app.generated.resources.ic_flag
import jp.kamatta.app.generated.resources.ic_more
import jp.kamatta.app.generated.resources.ic_shape_18539
import jp.kamatta.app.util.formatJstTime
import jp.kamatta.app.util.parseIsoToJstDateTime
import jp.kamatta.app.util.todayJstDate
import kotlin.time.Clock
import kotlin.time.ExperimentalTime
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.filter
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import org.jetbrains.compose.resources.DrawableResource

/**
 * ADR-0100: 過去取得の前に覚える、位置を戻す目印。
 * [scrollOffset] は `LazyListState.scrollToItem` にそのまま渡す値(負なら、その分だけ前の行も見える位置)。
 */
internal data class DmScrollAnchor(val messageId: Long, val scrollOffset: Int)

/**
 * ADR-0100: 見えている行(`LazyListItemInfo` の key と offset の組)から、最初のメッセージ行を目印にする。
 * 先頭の「古いメッセージを読み込む」行が見えているときはメッセージ行の offset が正になり、目印の
 * scrollOffset は負になる。0 に丸めると、戻したときにメッセージが一番上へずれるので丸めない。
 * メッセージ行が 1 つも見えていなければ null。
 */
internal fun captureDmScrollAnchor(visibleItems: List<Pair<Any, Int>>): DmScrollAnchor? {
    val (key, offset) = visibleItems.firstOrNull { it.first is Long } ?: return null
    return DmScrollAnchor(messageId = key as Long, scrollOffset = -offset)
}

/** ADR-0100: 過去メッセージを先頭へ足した後の、目印のメッセージ行の位置(先頭行を含む)。見つからなければ null。 */
internal fun dmAnchorRestoreIndex(anchor: DmScrollAnchor, messages: List<DmMessageItem>, headerCount: Int): Int? {
    val idx = messages.indexOfFirst { it.messageId == anchor.messageId }
    return if (idx >= 0) headerCount + idx else null
}

/**
 * DM トークの日付の区切りの文字(fragment_dm_chat.xml の「今日」)。日本時間の暦日で、今日なら「今日」、前日なら「昨日」、
 * それより前は今年なら `M/d (曜)`、違う年なら `yyyy/M/d (曜)`。読めない時刻は null(区切りを出さない)。
 */
internal fun dmDayLabel(iso: String, nowEpochSeconds: Long): String? {
    val date = parseIsoToJstDateTime(iso)?.date ?: return null
    val today = todayJstDate(nowEpochSeconds)
    return when (today.toEpochDay() - date.toEpochDay()) {
        0L -> "今日"
        1L -> "昨日"
        else -> if (date.year == today.year) {
            "${date.month}/${date.day} (${date.dayOfWeekLabel()})"
        } else {
            "${date.year}/${date.month}/${date.day} (${date.dayOfWeekLabel()})"
        }
    }
}

/**
 * [index] のメッセージの下に出す日付の区切り(次のメッセージと日本時間の日が違えば、次の日の文字)。
 * 区切りを「前の日の最後の行の下」に付けるのは、過去を先頭へ足したときに目印のメッセージの行の高さを変えないため(ADR-0100 の位置保持)。
 */
internal fun dmDayBreakBelow(messages: List<DmMessageItem>, index: Int, nowEpochSeconds: Long): String? {
    val current = messages.getOrNull(index) ?: return null
    val next = messages.getOrNull(index + 1) ?: return null
    val currentDate = parseIsoToJstDateTime(current.sentAt)?.date ?: return null
    val nextDate = parseIsoToJstDateTime(next.sentAt)?.date ?: return null
    return if (currentDate != nextDate) dmDayLabel(next.sentAt, nowEpochSeconds) else null
}

/** いちばん上のメッセージの日付(過去がまだあるときは「古いメッセージを読み込む」の行の中、無ければ最初の行の上に出す)。 */
internal fun dmTopDayLabel(messages: List<DmMessageItem>, nowEpochSeconds: Long): String? =
    messages.firstOrNull()?.let { dmDayLabel(it.sentAt, nowEpochSeconds) }

@OptIn(ExperimentalTime::class)
private fun currentEpochSeconds(): Long = Clock.System.now().epochSeconds

/** 日付の区切り(fragment_dm_chat.xml: 12sp・text_secondary・真ん中)。 */
@Composable
private fun DmDayLabel(text: String, modifier: Modifier = Modifier) {
    Box(modifier = modifier.fillMaxWidth(), contentAlignment = Alignment.Center) {
        Text(text = text, fontSize = KamattaTextSize.T12, color = KamattaColors.TextSecondary)
    }
}

@Composable
fun DmChatScreen(
    presenter: DmChatPresenter,
    onBack: () -> Unit,
    onReportMessage: (Long) -> Unit,
    onSessionExpired: () -> Unit,
) {
    val state by presenter.state.collectAsState()
    val scope = rememberCoroutineScope()
    val listState = rememberLazyListState()
    var initialScrolled by remember(presenter) { mutableStateOf(false) }
    var pendingAnchor by remember(presenter) { mutableStateOf<DmScrollAnchor?>(null) }

    // 目印を覚えてから過去取得する。位置を戻すのは、先頭へ足したメッセージが描かれた後(下の LaunchedEffect)
    suspend fun loadOlderKeepingPosition() {
        if (!state.hasMoreOlder || state.isLoadingOlder || state.isLoading || pendingAnchor != null) return
        pendingAnchor = captureDmScrollAnchor(
            listState.layoutInfo.visibleItemsInfo.map { it.key to it.offset },
        )
        val prepended = presenter.loadOlderMessages()
        if (prepended <= 0) {
            pendingAnchor = null
        }
    }

    LaunchedEffect(presenter) {
        presenter.loadInitial()
    }

    // 初期読み込み完了後に最新メッセージ(最下部)へスクロールする
    LaunchedEffect(presenter, state.isLoading, state.messages.isNotEmpty()) {
        if (!state.isLoading && !initialScrolled) {
            if (state.messages.isNotEmpty()) {
                val headerCount = if (state.hasMoreOlder || state.isLoadingOlder) 1 else 0
                listState.scrollToItem(headerCount + state.messages.lastIndex)
            }
            initialScrolled = true
        }
    }

    // 過去メッセージを先頭へ追加した後、取得前に表示していたメッセージへ位置を戻す(ADR-0100)。
    // キーは先頭メッセージの ID だけにする(読み込み中の切り替わりでは動かず、足したメッセージが描かれた後に 1 回だけ目印を使う)
    LaunchedEffect(state.messages.firstOrNull()?.messageId) {
        val anchor = pendingAnchor ?: return@LaunchedEffect
        if (state.isLoadingOlder) return@LaunchedEffect
        val headerCount = if (state.hasMoreOlder) 1 else 0
        dmAnchorRestoreIndex(anchor, state.messages, headerCount)?.let { index ->
            listState.scrollToItem(index, anchor.scrollOffset)
        }
        pendingAnchor = null
    }

    // 先頭までスクロールしたら過去のメッセージを追加取得する(ADR-0100)。
    // 読み込み中の印をこのエフェクトのキーにすると、読み込みを始めた時点でエフェクトが作り直されて取得が取り消されるので、
    // 条件は snapshotFlow の中で見て、取得は画面のスコープで起動する。失敗の後は自動では繰り返さない(先頭行のボタンで再試行)
    LaunchedEffect(presenter, listState) {
        snapshotFlow {
            initialScrolled &&
                pendingAnchor == null &&
                listState.firstVisibleItemIndex == 0 &&
                state.hasMoreOlder &&
                !state.isLoading &&
                !state.isLoadingOlder &&
                state.errorMessage == null
        }
            .distinctUntilChanged()
            .filter { it }
            .collect {
                scope.launch { loadOlderKeepingPosition() }
            }
    }

    // ADR-0092: トーク画面を開いている間は 5 秒間隔で新着メッセージをポーリングする
    LaunchedEffect(presenter, state.roomId) {
        if (state.roomId == null) return@LaunchedEffect
        while (isActive) {
            delay(DM_POLL_INTERVAL_MS)
            presenter.pollNewMessages()
        }
    }

    LaunchedEffect(state.sessionExpired) {
        if (state.sessionExpired) onSessionExpired()
    }

    Scaffold(
        containerColor = KamattaColors.Background,
        topBar = {
            // fragment_dm_chat.xml: 戻る(角丸の黄色い地)・相手の名前・通知ベル
            val title = state.partner?.displayName?.ifEmpty { "DMトーク" } ?: "DMトーク"
            val label = state.partner?.inactiveStatusLabel()
            BackTopBar(
                title = if (label != null) "$title($label)" else title,
                onBack = onBack,
                showBell = true,
                actions = {
                    // 新着の手動取得(5 秒ごとにも取る。レイアウトに場所が無いので小さい文字ボタンで残す)
                    KamattaTextButton(
                        text = "更新",
                        onClick = { scope.launch { presenter.pollNewMessages() } },
                        color = KamattaColors.TextSecondary,
                    )
                },
            )
        },
        bottomBar = {
            // 入力の帯(fragment_dm_chat.xml: 白・上に divider の線・左右 16 上 9 下 8)
            Column(
                modifier = Modifier
                    .background(KamattaColors.Surface)
                    .topBorder(KamattaColors.Divider),
            ) {
                if (!state.canSendToPartner) {
                    Text(
                        text = "この相手には新しいメッセージを送信できません",
                        fontSize = KamattaTextSize.T12,
                        color = KamattaColors.TextSecondary,
                        modifier = Modifier.padding(14.dp),
                    )
                } else {
                    if (state.attachedMedia.isNotEmpty()) {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(start = 16.dp, top = 8.dp, end = 16.dp),
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            state.attachedMedia.forEachIndexed { idx, item ->
                                Row(
                                    verticalAlignment = Alignment.CenterVertically,
                                    modifier = Modifier
                                        .clip(RoundedCornerShape(8.dp))
                                        .background(KamattaColors.PrimaryContainer)
                                        .padding(start = 8.dp, top = 4.dp, bottom = 4.dp, end = 2.dp),
                                ) {
                                    if (!item.isVideo) {
                                        KamattaAsyncImage(
                                            localBytes = item.bytes,
                                            contentDescription = "選択した写真 ${idx + 1}",
                                            modifier = Modifier
                                                .size(32.dp)
                                                .clip(RoundedCornerShape(6.dp)),
                                            fallbackText = null,
                                        )
                                        Spacer(modifier = Modifier.width(6.dp))
                                    }
                                    Text(
                                        text = if (item.isVideo) "動画" else "写真${idx + 1}",
                                        fontSize = KamattaTextSize.T11,
                                        color = KamattaColors.OnPrimaryContainer,
                                    )
                                    IconCountButton(
                                        icon = Res.drawable.ic_close_12,
                                        text = "",
                                        onClick = { presenter.removeAttachment(idx) },
                                        contentDescription = "添付を外す",
                                        tint = KamattaColors.ErrorDark,
                                        iconSize = 12.dp,
                                        minHeight = 28.dp,
                                    )
                                }
                            }
                        }
                    }
                    state.validationError?.let { err ->
                        FieldError(err, modifier = Modifier.padding(horizontal = 16.dp))
                    }
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(start = 16.dp, top = 9.dp, end = 16.dp, bottom = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        // btn3: 画像を添付
                        DmBarButton(
                            icon = Res.drawable.ic_add_22,
                            contentDescription = "画像を添付",
                            enabled = !state.isSending && !state.hasVideo,
                            onClick = { scope.launch { presenter.pickPhotos() } },
                        )
                        Spacer(Modifier.width(8.dp))
                        // 動画の添付(レイアウトに場所が無いので画像の隣に置く。#151)
                        DmBarButton(
                            icon = Res.drawable.ic_camera,
                            contentDescription = "動画を添付",
                            enabled = !state.isSending && !state.hasPhotos && !state.hasVideo,
                            onClick = { scope.launch { presenter.pickVideo() } },
                        )
                        Spacer(Modifier.width(8.dp))
                        KamattaTextField(
                            value = state.messageInput,
                            onValueChange = presenter::updateMessageInput,
                            placeholder = "メッセージを入力",
                            singleLine = false,
                            maxLines = 3,
                            minHeight = 44.dp,
                            enabled = !state.isSending,
                            contentDescription = "メッセージ",
                            modifier = Modifier.weight(1f),
                        )
                        Spacer(Modifier.width(8.dp))
                        // btn4: 送信
                        DmBarButton(
                            icon = Res.drawable.ic_shape_18539,
                            contentDescription = if (state.isSending) "送信中" else "送信",
                            enabled = !state.isSending,
                            onClick = {
                                scope.launch {
                                    if (presenter.sendMessage()) {
                                        val latest = presenter.state.value
                                        if (latest.messages.isNotEmpty()) {
                                            val headerCount = if (latest.hasMoreOlder || latest.isLoadingOlder) 1 else 0
                                            listState.animateScrollToItem(headerCount + latest.messages.lastIndex)
                                        }
                                    }
                                }
                            },
                        )
                    }
                }
            }
        },
    ) { innerPadding ->
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(innerPadding),
        ) {
            state.errorMessage?.let { msg ->
                ErrorBanner(message = msg, modifier = Modifier.padding(start = 16.dp, top = 12.dp, end = 16.dp))
            }

            if (state.isLoading) {
                LoadingBox()
            } else if (state.messages.isEmpty()) {
                EmptyStateBox(text = "最初のメッセージを送ってみましょう", modifier = Modifier.padding(16.dp))
            } else {
                val nowEpochSeconds = currentEpochSeconds()
                val hasHeader = state.hasMoreOlder || state.isLoadingOlder
                LazyColumn(
                    state = listState,
                    modifier = Modifier.fillMaxSize(),
                    contentPadding = PaddingValues(16.dp),
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    if (hasHeader) {
                        item(key = "load_older_header") {
                            Column(
                                modifier = Modifier.fillMaxWidth().padding(top = 6.dp),
                                horizontalAlignment = Alignment.CenterHorizontally,
                            ) {
                                if (state.isLoadingOlder) {
                                    CircularProgressIndicator(
                                        modifier = Modifier.size(20.dp),
                                        strokeWidth = 2.dp,
                                        color = KamattaColors.Primary,
                                    )
                                } else {
                                    KamattaTextButton(
                                        text = "古いメッセージを読み込む",
                                        onClick = { scope.launch { loadOlderKeepingPosition() } },
                                        color = KamattaColors.TextSecondary,
                                        fontSize = KamattaTextSize.T12,
                                    )
                                }
                                // いちばん上のメッセージの日付(過去を足すと、この行の中だけが変わる)
                                dmTopDayLabel(state.messages, nowEpochSeconds)?.let { label ->
                                    DmDayLabel(label, Modifier.padding(top = 6.dp))
                                }
                            }
                        }
                    }
                    itemsIndexed(state.messages, key = { _, msg -> msg.messageId }) { index, msg ->
                        Column {
                            if (index == 0 && !hasHeader) {
                                dmTopDayLabel(state.messages, nowEpochSeconds)?.let { label ->
                                    DmDayLabel(label, Modifier.padding(bottom = 12.dp))
                                }
                            }
                            DmMessageBubble(
                                message = msg,
                                onReport = { presenter.reportMessage(msg, onReportMessage) },
                            )
                            dmDayBreakBelow(state.messages, index, nowEpochSeconds)?.let { label ->
                                DmDayLabel(label, Modifier.padding(top = 12.dp))
                            }
                        }
                    }
                }
            }
        }
    }
}

/** 入力の帯の 44×44 のボタン(fragment_dm_chat.xml btn3・btn4: bg_r12_primary_container + 22dp アイコン)。 */
@Composable
private fun DmBarButton(
    icon: DrawableResource,
    contentDescription: String,
    enabled: Boolean,
    onClick: () -> Unit,
) {
    Box(
        modifier = Modifier
            // 見た目は 44dp のまま、押せる範囲は 48dp 以上にする
            .minimumInteractiveComponentSize()
            .size(44.dp)
            .clip(RoundedCornerShape(12.dp))
            .background(if (enabled) KamattaColors.PrimaryContainer else KamattaColors.Border)
            .clickable(enabled = enabled, onClick = onClick)
            .semantics { this.contentDescription = contentDescription },
        contentAlignment = Alignment.Center,
    ) {
        KamattaIcon(
            icon = icon,
            contentDescription = null,
            size = 22.dp,
            tint = if (enabled) KamattaColors.OnPrimaryContainer else KamattaColors.TextSecondary,
        )
    }
}

/** 吹き出し(受信は白・border の線・角丸 16・内側 15/11、送信は avatar の地・角丸 16・内側 14/10。下に 12sp の時刻)。 */
@Composable
private fun DmMessageBubble(
    message: DmMessageItem,
    onReport: () -> Unit,
) {
    var menuOpen by remember { mutableStateOf(false) }

    Column(
        modifier = Modifier.fillMaxWidth(),
        horizontalAlignment = if (message.isMine) Alignment.End else Alignment.Start,
    ) {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            Surface(
                shape = RoundedCornerShape(16.dp),
                color = if (message.isMine) KamattaColors.Avatar else KamattaColors.Surface,
                border = if (message.isMine) null else BorderStroke(1.dp, KamattaColors.Border),
                modifier = Modifier.widthIn(max = 280.dp),
            ) {
                Column(
                    modifier = if (message.isMine) {
                        Modifier.padding(horizontal = 14.dp, vertical = 10.dp)
                    } else {
                        Modifier.padding(horizontal = 15.dp, vertical = 11.dp)
                    },
                ) {
                    val bodyText = message.body?.takeIf { it.isNotBlank() }
                    if (bodyText != null) {
                        Text(
                            text = bodyText,
                            fontSize = KamattaTextSize.T14,
                            lineHeight = 22.5.sp,
                            color = KamattaColors.TextPrimary,
                        )
                    }
                    if (message.media.isNotEmpty()) {
                        if (bodyText != null) {
                            Spacer(modifier = Modifier.height(6.dp))
                        }
                        val sortedMedia = message.media.sortedBy { it.sortOrder }
                        if (sortedMedia.any { it.fileKind == "video" }) {
                            VideoPlaceholderBox(height = 120.dp)
                        } else {
                            PhotoGrid(
                                photoUrls = sortedMedia.map { it.url },
                                singleHeight = 180.dp,
                                twoUpHeight = 120.dp,
                                gridHeight = 104.dp,
                            )
                        }
                    } else {
                        dmEmptyBubbleFallbackText(message)?.let { fallback ->
                            Text(
                                text = fallback,
                                fontSize = KamattaTextSize.T13,
                                color = KamattaColors.TextSecondary,
                            )
                        }
                    }
                }
            }
            if (!message.isMine) {
                // product-specs/通報.md: DM メッセージごとのメニューから通報画面(sd06)へ
                Box {
                    IconCountButton(
                        icon = Res.drawable.ic_more,
                        text = "",
                        onClick = { menuOpen = true },
                        contentDescription = "メッセージのメニュー",
                    )
                    KamattaDropdownMenu(expanded = menuOpen, onDismiss = { menuOpen = false }) {
                        KamattaMenuItem(
                            label = "このメッセージを通報",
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
        Row(modifier = Modifier.padding(top = 4.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            if (message.isMine && message.isRead) {
                Text(
                    text = "既読",
                    fontSize = KamattaTextSize.T12,
                    color = KamattaColors.TextSecondary,
                )
            }
            // 日付は区切りに出すので、時刻だけ(fragment_dm_chat.xml「12:40」)
            Text(
                text = formatJstTime(message.sentAt),
                fontSize = KamattaTextSize.T12,
                color = KamattaColors.TextSecondary,
            )
        }
    }
}
