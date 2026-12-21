package jp.kamatta.app.ui

// sd07 イベント一覧画面(ホームのイベントタブ。並び順・参加中・絞り込み・いいね・共有・詳細・自分のイベントの編集/削除・投稿)。
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.unit.dp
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
            // 絞り込みの帯(fragment_events.xml: 白・border の線・角丸 12・高さ 48)
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(start = 16.dp, top = 12.dp, end = 16.dp)
                    .heightIn(min = 48.dp)
                    .clip(RoundedCornerShape(12.dp))
                    .background(KamattaColors.White)
                    .border(1.dp, KamattaColors.Border, RoundedCornerShape(12.dp))
                    .padding(start = 9.dp, end = 5.dp, top = 1.dp, bottom = 1.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                // sd07-31〜39: 絞り込みの×を押す(fragment_events.xml btn4・btn5: 条件ごとのチップ + 「学科・クラス」)
                Row(
                    modifier = Modifier.weight(1f).horizontalScroll(rememberScrollState()),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    eventFilterChips(ui.filter).forEach { chip ->
                        RemovableChip(
                            label = chip.label,
                            onRemove = {
                                val rest = ui.filter.withoutPart(chip.part)
                                scope.launch {
                                    if (rest.isActive) presenter.applyFilter(rest) else presenter.clearFilter()
                                }
                            },
                        )
                    }
                    Text(
                        text = "学科・クラス",
                        fontSize = KamattaTextSize.T13,
                        color = KamattaColors.TextSecondary,
                        maxLines = 1,
                        modifier = Modifier.padding(start = 4.dp),
                    )
                }
                // sd07-29〜30: クラス(絞り込み)を押す
                FilterIconButton(
                    active = ui.filter.isActive,
                    onClick = { onOpenFilter(ui.filter) },
                    contentDescription = "カレッジ・学科・学年・クラスで絞り込む",
                )
            }

            // 並び順・参加中(fragment_events.xml btn7〜9)
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState())
                    .padding(start = 16.dp, top = 10.dp, end = 16.dp, bottom = 4.dp),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                // sd07-10〜18: 開催が近い順・人気順
                EventSortOption.entries.forEach { sort ->
                    PillChip(
                        label = sort.label,
                        selected = ui.sort == sort,
                        onClick = { scope.launch { presenter.selectSort(sort) } },
                    )
                }
                // sd07-19〜28: 参加中
                PillChip(
                    label = "参加中",
                    selected = ui.participatingOnly,
                    onClick = { scope.launch { presenter.toggleParticipating() } },
                )
            }

            ui.errorMessage?.let { msg ->
                ErrorBanner(
                    message = msg,
                    onRetry = { scope.launch { presenter.load() } },
                    modifier = Modifier.padding(start = 16.dp, top = 8.dp, end = 16.dp),
                )
            }
            ui.infoMessage?.let { msg ->
                Row(
                    modifier = Modifier.padding(start = 16.dp, top = 8.dp, end = 16.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    InfoBanner(msg, Modifier.weight(1f))
                    KamattaTextButton("閉じる", onClick = presenter::dismissInfo)
                }
            }

            when {
                ui.isLoading && ui.events.isEmpty() -> LoadingBox()
                ui.events.isEmpty() -> {
                    EmptyStateBox(
                        // sd07-28: 参加中のイベントがないことを表示する
                        text = if (ui.showNoParticipatingMessage) "参加中のイベントはありません" else "表示するイベントがありません",
                        modifier = Modifier.padding(16.dp),
                    )
                }
                else -> {
                    LazyColumn(
                        modifier = Modifier.fillMaxSize(),
                        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 8.dp, bottom = FabBottomPadding),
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

        // sd07-78〜79: イベントを投稿ボタンを押す(fragment_events.xml btn24)
        KamattaExtendedFab(
            text = "イベントを投稿",
            onClick = { onOpenEditor(null) },
            modifier = Modifier.align(Alignment.BottomEnd),
        )
    }
}
