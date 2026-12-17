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
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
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
import jp.kamatta.app.data.DmRoomSummary
import jp.kamatta.app.util.formatJstMonthDayTime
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

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(KamattaColors.Background),
    ) {
        state.errorMessage?.let { msg ->
            Surface(
                color = KamattaColors.ErrorContainer,
                modifier = Modifier.fillMaxWidth().padding(12.dp),
                shape = RoundedCornerShape(10.dp),
            ) {
                Row(
                    modifier = Modifier.padding(12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text(
                        text = msg,
                        color = KamattaColors.ErrorDark,
                        fontSize = 13.sp,
                        modifier = Modifier.weight(1f),
                    )
                    TextButton(onClick = { scope.launch { presenter.load() } }) {
                        Text("再試行", fontSize = 12.sp)
                    }
                }
            }
        }

        if (state.isLoading) {
            Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                CircularProgressIndicator()
            }
        } else if (state.rooms.isEmpty()) {
            Box(
                modifier = Modifier.fillMaxSize().padding(24.dp),
                contentAlignment = Alignment.Center,
            ) {
                Column(horizontalAlignment = Alignment.CenterHorizontally) {
                    Text(
                        text = "ダイレクトメッセージはまだありません",
                        fontSize = 15.sp,
                        fontWeight = FontWeight.Bold,
                        color = KamattaColors.TextPrimary,
                    )
                    Spacer(modifier = Modifier.height(6.dp))
                    Text(
                        text = "検索タブのユーザー検索から相手を選んでトークを始められます。",
                        fontSize = 13.sp,
                        color = KamattaColors.TextSecondary,
                    )
                }
            }
        } else {
            LazyColumn(modifier = Modifier.fillMaxSize()) {
                items(state.rooms, key = { it.roomId }) { room ->
                    DmRoomRow(room = room, onClick = { onOpenRoom(room.roomId) })
                    HorizontalDivider(color = KamattaColors.Border)
                }
            }
        }
    }
}

@Composable
private fun DmRoomRow(
    room: DmRoomSummary,
    onClick: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .background(KamattaColors.Surface)
            .clickable(onClick = onClick)
            .padding(horizontal = 16.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            modifier = Modifier
                .size(42.dp)
                .clip(CircleShape)
                .background(KamattaColors.Avatar),
            contentAlignment = Alignment.Center,
        ) {
            Text(
                text = room.partner.displayName.take(1).ifEmpty { "?" },
                fontSize = 16.sp,
                fontWeight = FontWeight.Bold,
                color = KamattaColors.OnPrimaryContainer,
            )
        }
        Spacer(modifier = Modifier.width(12.dp))
        Column(modifier = Modifier.weight(1f)) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                Text(
                    text = room.partner.displayName.ifEmpty { "利用者" },
                    fontSize = 14.sp,
                    fontWeight = FontWeight.Bold,
                    color = KamattaColors.TextPrimary,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                if (room.partner.isStaff) {
                    Surface(
                        shape = RoundedCornerShape(6.dp),
                        color = KamattaColors.PrimaryContainer,
                    ) {
                        Text(
                            text = "教職員",
                            fontSize = 10.sp,
                            fontWeight = FontWeight.Bold,
                            color = KamattaColors.OnPrimaryContainer,
                            modifier = Modifier.padding(horizontal = 5.dp, vertical = 1.dp),
                        )
                    }
                }
                room.partner.inactiveStatusLabel()?.let { label ->
                    Text(text = "($label)", fontSize = 11.sp, color = KamattaColors.TextSecondary)
                }
            }
            Spacer(modifier = Modifier.height(2.dp))
            Text(
                text = room.previewText(),
                fontSize = 12.sp,
                color = KamattaColors.TextSecondary,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
        Spacer(modifier = Modifier.width(10.dp))
        Column(horizontalAlignment = Alignment.End) {
            room.lastMessageAt?.let { ts ->
                Text(
                    text = formatJstMonthDayTime(ts),
                    fontSize = 11.sp,
                    color = KamattaColors.TextSecondary,
                )
            }
            if (room.unreadCount > 0) {
                Spacer(modifier = Modifier.height(4.dp))
                Box(
                    modifier = Modifier
                        .clip(CircleShape)
                        .background(KamattaColors.Primary)
                        .padding(horizontal = 7.dp, vertical = 2.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        text = room.unreadCount.toString(),
                        fontSize = 11.sp,
                        fontWeight = FontWeight.Bold,
                        color = KamattaColors.TextPrimary,
                    )
                }
            }
        }
    }
}
