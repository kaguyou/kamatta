package jp.kamatta.app.ui

// sd18 DMトーク画面(1対1チャット・写真/動画添付・メッセージ通報・5秒ポーリング: ADR-0092・過去ページング: ADR-0100)。
// レイアウト参照: docs/references/android-layout/.../fragment_dm_chat.xml
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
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
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.ui.draw.clip
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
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
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import jp.kamatta.app.data.DmMessageItem
import jp.kamatta.app.util.formatJstMonthDayTime
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.filter
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch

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
            Column(modifier = Modifier.background(KamattaColors.Surface)) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 12.dp, vertical = 10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        modifier = Modifier.weight(1f),
                    ) {
                        TextButton(onClick = onBack) {
                            Text("戻る", fontWeight = FontWeight.Bold, color = KamattaColors.OnPrimaryContainer)
                        }
                        Spacer(modifier = Modifier.width(6.dp))
                        val title = state.partner?.displayName?.ifEmpty { "DMトーク" } ?: "DMトーク"
                        if (state.partner != null) {
                            UserAvatar(
                                iconUrl = state.partner?.iconUrl,
                                displayName = title,
                                size = 32.dp,
                                fontSize = 13.sp,
                            )
                            Spacer(modifier = Modifier.width(8.dp))
                        }
                        Text(
                            text = title,
                            fontSize = 17.sp,
                            fontWeight = FontWeight.Bold,
                            color = KamattaColors.TextPrimary,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        state.partner?.inactiveStatusLabel()?.let { label ->
                            Spacer(modifier = Modifier.width(6.dp))
                            Text(
                                text = "($label)",
                                fontSize = 12.sp,
                                color = KamattaColors.TextSecondary,
                            )
                        }
                    }
                    TextButton(onClick = { scope.launch { presenter.pollNewMessages() } }) {
                        Text("更新", fontSize = 13.sp, color = KamattaColors.TextSecondary)
                    }
                }
                HorizontalDivider(color = KamattaColors.Border)
            }
        },
        bottomBar = {
            Column(modifier = Modifier.background(KamattaColors.Surface)) {
                HorizontalDivider(color = KamattaColors.Border)
                if (!state.canSendToPartner) {
                    Text(
                        text = "この相手には新しいメッセージを送信できません",
                        fontSize = 12.sp,
                        color = KamattaColors.TextSecondary,
                        modifier = Modifier.padding(14.dp),
                    )
                } else {
                    if (state.attachedMedia.isNotEmpty()) {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 12.dp, vertical = 6.dp),
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            state.attachedMedia.forEachIndexed { idx, item ->
                                Surface(
                                    shape = RoundedCornerShape(8.dp),
                                    color = KamattaColors.PrimaryContainer,
                                ) {
                                    Row(
                                        verticalAlignment = Alignment.CenterVertically,
                                        modifier = Modifier.padding(horizontal = 8.dp, vertical = 4.dp),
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
                                            fontSize = 11.sp,
                                            color = KamattaColors.OnPrimaryContainer,
                                        )
                                        Spacer(modifier = Modifier.width(4.dp))
                                        TextButton(
                                            onClick = { presenter.removeAttachment(idx) },
                                            contentPadding = PaddingValues(0.dp),
                                        ) {
                                            Text("×", fontSize = 12.sp, color = KamattaColors.ErrorDark)
                                        }
                                    }
                                }
                            }
                        }
                    }
                    state.validationError?.let { err ->
                        Text(
                            text = err,
                            fontSize = 12.sp,
                            color = KamattaColors.ErrorDark,
                            modifier = Modifier.padding(horizontal = 14.dp, vertical = 4.dp),
                        )
                    }
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 10.dp, vertical = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        OutlinedButton(
                            onClick = { scope.launch { presenter.pickPhotos() } },
                            enabled = !state.isSending && !state.hasVideo,
                            contentPadding = PaddingValues(horizontal = 8.dp, vertical = 6.dp),
                        ) {
                            Text("写真", fontSize = 12.sp)
                        }
                        OutlinedButton(
                            onClick = { scope.launch { presenter.pickVideo() } },
                            enabled = !state.isSending && !state.hasPhotos && !state.hasVideo,
                            contentPadding = PaddingValues(horizontal = 8.dp, vertical = 6.dp),
                        ) {
                            Text("動画", fontSize = 12.sp)
                        }
                        OutlinedTextField(
                            value = state.messageInput,
                            onValueChange = presenter::updateMessageInput,
                            placeholder = { Text("メッセージを入力", fontSize = 13.sp) },
                            singleLine = false,
                            maxLines = 3,
                            enabled = !state.isSending,
                            modifier = Modifier.weight(1f),
                        )
                        Button(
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
                            enabled = !state.isSending,
                            colors = ButtonDefaults.buttonColors(
                                containerColor = KamattaColors.Primary,
                                contentColor = KamattaColors.TextPrimary,
                            ),
                            contentPadding = PaddingValues(horizontal = 12.dp, vertical = 10.dp),
                        ) {
                            Text(
                                text = if (state.isSending) "送信中" else "送信",
                                fontSize = 13.sp,
                                fontWeight = FontWeight.Bold,
                            )
                        }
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
                Surface(
                    color = KamattaColors.ErrorContainer,
                    modifier = Modifier.fillMaxWidth().padding(12.dp),
                    shape = RoundedCornerShape(10.dp),
                ) {
                    Text(
                        text = msg,
                        color = KamattaColors.ErrorDark,
                        fontSize = 13.sp,
                        modifier = Modifier.padding(12.dp),
                    )
                }
            }

            if (state.isLoading) {
                Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                    CircularProgressIndicator()
                }
            } else if (state.messages.isEmpty()) {
                Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                    Text(
                        text = "最初のメッセージを送ってみましょう",
                        fontSize = 13.sp,
                        color = KamattaColors.TextSecondary,
                    )
                }
            } else {
                LazyColumn(
                    state = listState,
                    modifier = Modifier.fillMaxSize(),
                    contentPadding = PaddingValues(16.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    if (state.hasMoreOlder || state.isLoadingOlder) {
                        item(key = "load_older_header") {
                            Box(
                                modifier = Modifier.fillMaxWidth().padding(vertical = 6.dp),
                                contentAlignment = Alignment.Center,
                            ) {
                                if (state.isLoadingOlder) {
                                    CircularProgressIndicator(
                                        modifier = Modifier.size(20.dp),
                                        strokeWidth = 2.dp,
                                    )
                                } else {
                                    TextButton(onClick = { scope.launch { loadOlderKeepingPosition() } }) {
                                        Text(
                                            text = "古いメッセージを読み込む",
                                            fontSize = 12.sp,
                                            color = KamattaColors.TextSecondary,
                                        )
                                    }
                                }
                            }
                        }
                    }
                    items(state.messages, key = { it.messageId }) { msg ->
                        DmMessageBubble(
                            message = msg,
                            onReport = { presenter.reportMessage(msg, onReportMessage) },
                        )
                    }
                }
            }
        }
    }
}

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
                Column(modifier = Modifier.padding(horizontal = 14.dp, vertical = 10.dp)) {
                    val bodyText = message.body?.takeIf { it.isNotBlank() }
                    if (bodyText != null) {
                        Text(
                            text = bodyText,
                            fontSize = 14.sp,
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
                                fontSize = 13.sp,
                                color = KamattaColors.TextSecondary,
                            )
                        }
                    }
                }
            }
            if (!message.isMine) {
                // product-specs/通報.md: DM メッセージごとのメニューから通報画面(sd06)へ
                Box {
                    TextButton(
                        onClick = { menuOpen = true },
                        contentPadding = PaddingValues(horizontal = 6.dp, vertical = 2.dp),
                    ) {
                        Text("…", fontSize = 14.sp, fontWeight = FontWeight.Bold, color = KamattaColors.TextSecondary)
                    }
                    DropdownMenu(expanded = menuOpen, onDismissRequest = { menuOpen = false }) {
                        DropdownMenuItem(
                            text = { Text("このメッセージを通報") },
                            onClick = {
                                menuOpen = false
                                onReport()
                            },
                        )
                    }
                }
            }
        }
        Spacer(modifier = Modifier.height(3.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            if (message.isMine && message.isRead) {
                Text(
                    text = "既読",
                    fontSize = 11.sp,
                    color = KamattaColors.TextSecondary,
                )
            }
            Text(
                text = formatJstMonthDayTime(message.sentAt),
                fontSize = 11.sp,
                color = KamattaColors.TextSecondary,
            )
        }
    }
}
