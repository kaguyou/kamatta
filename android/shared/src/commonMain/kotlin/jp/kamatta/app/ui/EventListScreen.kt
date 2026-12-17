package jp.kamatta.app.ui

// sd07 イベント一覧画面(ホームのイベントタブ。並び順・参加中・絞り込み・いいね・共有・詳細・自分のイベントの編集/削除・投稿)。
import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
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
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.FloatingActionButton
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
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import jp.kamatta.app.data.EventSortOption
import jp.kamatta.app.data.PostFilter
import kotlinx.coroutines.launch

@Composable
fun EventListScreen(
    presenter: EventListPresenter,
    refreshSignal: Int,
    onOpenFilter: (PostFilter) -> Unit,
    onOpenDetail: (Long) -> Unit,
    onOpenEditor: (Long?) -> Unit,
    onOpenCalendar: () -> Unit,
    onReportEvent: (Long) -> Unit,
    onSessionExpired: () -> Unit,
) {
    val ui by presenter.state.collectAsState()
    val scope = rememberCoroutineScope()

    // sd07-1〜9: イベント一覧を開く
    LaunchedEffect(presenter, refreshSignal) {
        presenter.load()
    }
    LaunchedEffect(ui.sessionExpired) {
        if (ui.sessionExpired) onSessionExpired()
    }

    Box(modifier = Modifier.fillMaxSize().background(KamattaColors.Background)) {
        Column(modifier = Modifier.fillMaxSize()) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp, vertical = 10.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Row(
                    modifier = Modifier
                        .weight(1f)
                        .horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    // sd07-29〜30: クラス(絞り込み)を押す
                    EventPill(
                        label = if (ui.filter.isActive) "絞り込み中" else "学科・クラス",
                        selected = ui.filter.isActive,
                        onClick = { onOpenFilter(ui.filter) },
                    )
                    // sd07-10〜18: 開催が近い順・人気順
                    EventSortOption.entries.forEach { sort ->
                        EventPill(
                            label = sort.label,
                            selected = ui.sort == sort,
                            onClick = { scope.launch { presenter.selectSort(sort) } },
                        )
                    }
                    // sd07-19〜28: 参加中
                    EventPill(
                        label = "参加中",
                        selected = ui.participatingOnly,
                        onClick = { scope.launch { presenter.toggleParticipating() } },
                    )
                }
                // sd07・sd11: カレンダーへの入口(fragment_events.xml btn2)
                Surface(
                    onClick = onOpenCalendar,
                    shape = RoundedCornerShape(12.dp),
                    color = KamattaColors.PrimaryContainer,
                ) {
                    Text(
                        text = "カレンダー",
                        fontSize = 13.sp,
                        fontWeight = FontWeight.Bold,
                        color = KamattaColors.OnPrimaryContainer,
                        modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp),
                    )
                }
            }

            if (ui.filter.isActive) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 16.dp)
                        .background(KamattaColors.PrimaryContainer, RoundedCornerShape(10.dp))
                        .padding(horizontal = 12.dp, vertical = 2.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = "絞り込み: ${ui.filter.summaryLabel()}",
                        fontSize = 12.sp,
                        fontWeight = FontWeight.Bold,
                        color = KamattaColors.OnPrimaryContainer,
                        modifier = Modifier.weight(1f),
                    )
                    // sd07-31〜39: 絞り込みの×を押す
                    TextButton(onClick = { scope.launch { presenter.clearFilter() } }) {
                        Text("×", fontSize = 14.sp, color = KamattaColors.OnPrimaryContainer)
                    }
                }
                Spacer(modifier = Modifier.height(6.dp))
            }

            ui.errorMessage?.let { msg ->
                MessageBar(msg, KamattaColors.ErrorContainer, KamattaColors.ErrorDark) {
                    TextButton(onClick = { scope.launch { presenter.load() } }) {
                        Text("再読込", fontSize = 12.sp, color = KamattaColors.ErrorDark)
                    }
                }
            }
            ui.infoMessage?.let { msg ->
                MessageBar(msg, KamattaColors.PrimaryContainer, KamattaColors.OnPrimaryContainer) {
                    TextButton(onClick = presenter::dismissInfo) {
                        Text("閉じる", fontSize = 12.sp, color = KamattaColors.OnPrimaryContainer)
                    }
                }
            }

            when {
                ui.isLoading && ui.events.isEmpty() -> {
                    Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                        CircularProgressIndicator()
                    }
                }
                ui.events.isEmpty() -> {
                    Box(modifier = Modifier.fillMaxSize().padding(24.dp), contentAlignment = Alignment.Center) {
                        Text(
                            // sd07-28: 参加中のイベントがないことを表示する
                            text = if (ui.showNoParticipatingMessage) "参加中のイベントはありません" else "表示するイベントがありません",
                            fontSize = 15.sp,
                            fontWeight = FontWeight.Bold,
                            color = KamattaColors.TextSecondary,
                        )
                    }
                }
                else -> {
                    LazyColumn(
                        modifier = Modifier.fillMaxSize(),
                        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 4.dp, bottom = 84.dp),
                        verticalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        items(ui.events, key = { it.eventId }) { ev ->
                            EventCard(
                                event = ev,
                                // sd07-74〜75: イベントを押す
                                onClick = { onOpenDetail(ev.eventId) },
                                onToggleLike = { scope.launch { presenter.toggleLike(ev.eventId) } },
                                onToggleShare = { scope.launch { presenter.toggleShare(ev.eventId) } },
                                onEdit = { onOpenEditor(ev.eventId) },
                                onDeleteConfirmed = { scope.launch { presenter.deleteEvent(ev.eventId) } },
                                onReport = { onReportEvent(ev.eventId) },
                            )
                        }
                    }
                }
            }
        }

        // sd07-78〜79: イベントを投稿ボタンを押す
        FloatingActionButton(
            onClick = { onOpenEditor(null) },
            containerColor = KamattaColors.Primary,
            contentColor = KamattaColors.TextPrimary,
            modifier = Modifier.align(Alignment.BottomEnd).padding(16.dp),
        ) {
            Text(
                text = "＋ イベントを投稿",
                fontWeight = FontWeight.Bold,
                fontSize = 13.sp,
                modifier = Modifier.padding(horizontal = 14.dp),
            )
        }
    }
}

@Composable
private fun MessageBar(
    message: String,
    background: androidx.compose.ui.graphics.Color,
    foreground: androidx.compose.ui.graphics.Color,
    action: @Composable () -> Unit,
) {
    Surface(
        modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 4.dp),
        shape = RoundedCornerShape(10.dp),
        color = background,
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 12.dp, vertical = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(text = message, fontSize = 12.sp, color = foreground, modifier = Modifier.weight(1f))
            action()
        }
    }
}
