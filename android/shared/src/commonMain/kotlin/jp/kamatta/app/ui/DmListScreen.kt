package jp.kamatta.app.ui

// sd17 DM一覧画面。
// レイアウト参照: docs/references/android-layout/.../fragment_dm.xml
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Text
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
import jp.kamatta.app.data.DmRoomSummary
import jp.kamatta.app.util.formatRelativeTime
import kotlinx.coroutines.launch

@Composable
fun DmListScreen(
    presenter: DmListPresenter,
    refreshSignal: Int,
    onOpenRoom: (Long) -> Unit,
    onUnreadDmChanged: (Boolean) -> Unit,
    onSessionExpired: () -> Unit,
) {
    val state by presenter.state.collectAsState()
    val scope = rememberCoroutineScope()

    LaunchedEffect(presenter, refreshSignal) {
        presenter.load()
    }

    LaunchedEffect(state.hasUnreadDm) {
        onUnreadDmChanged(state.hasUnreadDm)
    }

    LaunchedEffect(state.sessionExpired) {
        if (state.sessionExpired) onSessionExpired()
    }

    // トップバー(丸いプロフィール・「DM」・通知ベル)は HomePlaceholderScreen が出す(fragment_dm.xml)
    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(KamattaColors.Background),
    ) {
        state.errorMessage?.let { msg ->
            ErrorBanner(
                message = msg,
                onRetry = { scope.launch { presenter.load() } },
                retryText = "再試行",
                modifier = Modifier.padding(start = 16.dp, top = 12.dp, end = 16.dp),
            )
        }

        if (state.isLoading) {
            LoadingBox()
        } else if (state.rooms.isEmpty()) {
            Column(modifier = Modifier.padding(16.dp)) {
                EmptyStateBox(text = "ダイレクトメッセージはまだありません\n検索タブのユーザー検索から相手を選んでトークを始められます。")
            }
        } else {
            LazyColumn(modifier = Modifier.fillMaxSize()) {
                items(state.rooms, key = { it.roomId }) { room ->
                    DmRoomRow(room = room, onClick = { onOpenRoom(room.roomId) })
                }
            }
        }
    }
}

/** DM 一覧の 1 行(fragment_dm.xml btn3: 白・下に border の線・高さ 68 以上・アバター 40dp)。 */
@Composable
private fun DmRoomRow(
    room: DmRoomSummary,
    onClick: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = 68.dp)
            .background(KamattaColors.Surface)
            .bottomBorder(KamattaColors.Border)
            .clickable(onClick = onClick)
            .padding(start = 16.dp, top = 8.dp, end = 16.dp, bottom = 9.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        UserAvatar(
            iconUrl = room.partner.iconUrl,
            displayName = room.partner.displayName,
            size = 40.dp,
        )
        Spacer(modifier = Modifier.width(10.dp))
        Column(modifier = Modifier.weight(1f)) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                Text(
                    text = room.partner.displayName.ifEmpty { "利用者" },
                    fontSize = KamattaTextSize.T14,
                    fontWeight = FontWeight.Bold,
                    color = KamattaColors.TextPrimary,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f, fill = false),
                )
                if (room.partner.isStaff) {
                    StatusBadge("教職員", KamattaColors.PrimaryContainer, KamattaColors.OnPrimaryContainer)
                }
                room.partner.inactiveStatusLabel()?.let { label ->
                    Text(text = "($label)", fontSize = KamattaTextSize.T11, color = KamattaColors.TextSecondary)
                }
            }
            Text(
                text = room.previewText(),
                fontSize = KamattaTextSize.T12,
                color = KamattaColors.TextSecondary,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.padding(top = 2.dp),
            )
        }
        Spacer(modifier = Modifier.width(10.dp))
        Column(horizontalAlignment = Alignment.End) {
            room.lastMessageAt?.let { ts ->
                // fragment_dm.xml: 「10分前」「1時間前」「昨日」
                Text(
                    text = formatRelativeTime(ts, yesterdayLabel = true),
                    fontSize = KamattaTextSize.T12,
                    color = KamattaColors.TextSecondary,
                )
            }
            if (room.unreadCount > 0) {
                // 未読数(bg_oval_primary: 高さ 20・左右 6・12sp 太字)
                Box(
                    modifier = Modifier
                        .padding(top = 4.dp)
                        .height(20.dp)
                        .widthIn(min = 20.dp)
                        .clip(CircleShape)
                        .background(KamattaColors.Primary)
                        .padding(horizontal = 6.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        text = room.unreadCount.toString(),
                        fontSize = KamattaTextSize.T12,
                        fontWeight = FontWeight.Bold,
                        color = KamattaColors.TextPrimary,
                    )
                }
            }
        }
    }
}
