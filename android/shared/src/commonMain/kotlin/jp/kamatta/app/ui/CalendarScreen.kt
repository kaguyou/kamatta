package jp.kamatta.app.ui

// sd11 カレンダー画面
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.offset
import androidx.compose.ui.platform.LocalDensity
import jp.kamatta.app.util.nowJstMinuteOfDay
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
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
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.foundation.layout.heightIn
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import jp.kamatta.app.generated.resources.Res
import jp.kamatta.app.generated.resources.ic_back
import jp.kamatta.app.generated.resources.ic_back_20
import jp.kamatta.app.generated.resources.ic_chevron_down_18
import jp.kamatta.app.generated.resources.ic_chevron_right_20
import jp.kamatta.app.generated.resources.ic_close_20
import jp.kamatta.app.generated.resources.ic_delete
import jp.kamatta.app.generated.resources.ic_delete_16
import jp.kamatta.app.generated.resources.ic_edit
import org.jetbrains.compose.resources.DrawableResource
import jp.kamatta.app.data.CalendarEventItemDto
import jp.kamatta.app.data.ScheduleCategoryOption
import jp.kamatta.app.data.UserScheduleItemDto
import jp.kamatta.app.util.JstDate
import jp.kamatta.app.util.formatJstScheduleRange
import jp.kamatta.app.util.formatJstTime
import jp.kamatta.app.util.todayJstDate
import kotlinx.coroutines.launch

/** カテゴリ番号(1〜6)ごとの固定色(`colors.xml`・`docs/product-specs/予定.md`)。 */
internal fun scheduleCategoryColor(categoryCode: Int): Color = when (categoryCode) {
    1 -> KamattaColors.CategoryClass
    2 -> KamattaColors.CategoryAssignment
    3 -> KamattaColors.CategoryEvent
    4 -> KamattaColors.CategoryPartTime
    5 -> KamattaColors.CategoryPrivate
    else -> KamattaColors.CategoryOther
}

/**
 * sd11 カレンダー画面(個人 / 全体、月 / 週表示、カテゴリ絞り込み、予定詳細・編集・削除・追加)。
 */
@Composable
fun CalendarScreen(
    presenter: CalendarPresenter,
    onBack: () -> Unit,
    onAddSchedule: (initialDate: String) -> Unit,
    onEditSchedule: (scheduleId: Long) -> Unit,
    onOpenEventDetail: (eventId: Long) -> Unit,
    onSessionExpired: () -> Unit,
) {
    val state by presenter.state.collectAsState()
    val scope = rememberCoroutineScope()
    var modeMenuExpanded by remember { mutableStateOf(false) }
    var deleteTarget by remember { mutableStateOf<UserScheduleItemDto?>(null) }

    LaunchedEffect(presenter) {
        if (!state.hasLoadedOnce) {
            presenter.load()
        }
    }

    LaunchedEffect(state.sessionExpired) {
        if (state.sessionExpired) {
            onSessionExpired()
        }
    }

    val today = remember { todayJstDate() }
    val dayEntries = state.entriesForDate(state.selectedDate)
    val isWeek = state.viewType == CalendarViewType.WEEK
    val timelineScroll = rememberScrollState()
    val hourHeightPx = with(LocalDensity.current) { WEEK_HOUR_HEIGHT.toPx() }

    // sd11-38: 週表示で自分の予定を選んだら、下から出す詳細に隠れないよう時刻の列を動かす
    val weekScrollMinute = state.weekDetailScrollMinute()
    LaunchedEffect(weekScrollMinute, state.expandedScheduleId) {
        weekScrollMinute?.let { minute ->
            timelineScroll.animateScrollTo((hourHeightPx * minute / 60f).toInt())
        }
    }

    Column(modifier = Modifier.fillMaxSize().background(KamattaColors.Background)) {
        // sd11 上部バー(fragment_calendar.xml: 戻る + 中央に個人/全体カレンダー切替 + 通知ベル)
        KamattaTopBarContainer {
            TopBarIconButton(Res.drawable.ic_back, "戻る", onBack)
            // sd11-13: 個人カレンダー / 全体カレンダー切替プルダウン
            Box(modifier = Modifier.weight(1f), contentAlignment = Alignment.Center) {
                Box {
                    Row(
                        modifier = Modifier
                            .heightIn(min = 44.dp)
                            .clip(RoundedCornerShape(10.dp))
                            .clickable { modeMenuExpanded = true }
                            .padding(horizontal = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = state.mode.label,
                            fontSize = KamattaTextSize.T18,
                            fontWeight = FontWeight.Bold,
                            color = KamattaColors.TextPrimary,
                        )
                        Spacer(modifier = Modifier.width(4.dp))
                        KamattaIcon(Res.drawable.ic_chevron_down_18, null, 18.dp, KamattaColors.TextPrimary)
                    }
                    KamattaDropdownMenu(
                        expanded = modeMenuExpanded,
                        onDismiss = { modeMenuExpanded = false },
                    ) {
                        CalendarMode.entries.forEach { mode ->
                            KamattaMenuItem(
                                label = mode.label,
                                onClick = {
                                    modeMenuExpanded = false
                                    scope.launch { presenter.selectMode(mode) }
                                },
                            )
                        }
                    }
                }
            }
            Box(modifier = Modifier.size(44.dp)) { NotificationBellButton() }
        }

        // 月表示は画面全体を縦に動かす。週表示は時刻の列だけを動かし、詳細を下から出す(レイアウト fragment_calendar_week*.xml)
        Box(modifier = Modifier.fillMaxWidth().weight(1f)) {
            Column(modifier = Modifier.fillMaxSize()) {
                val contentScroll = rememberScrollState()
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .weight(1f)
                        .then(if (isWeek) Modifier else Modifier.verticalScroll(contentScroll))
                        .padding(horizontal = 12.dp, vertical = 10.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    // sd11-19〜21: 月 / 週 切り替えセグメント
                    ViewTypeSegment(
                        selected = state.viewType,
                        onSelect = { vt -> scope.launch { presenter.selectViewType(vt) } },
                    )

                    // sd11-33〜35: カテゴリ絞り込みチップ(個人カレンダーのみ)
                    if (state.mode == CalendarMode.PERSONAL) {
                        CategoryFilterRow(
                            selectedCategory = state.selectedCategory,
                            onSelectCategory = { presenter.selectCategory(it) },
                        )
                    }

                    // カレンダー本体カード(月または週)
                    Surface(
                        shape = RoundedCornerShape(16.dp),
                        color = KamattaColors.White,
                        border = BorderStroke(1.dp, KamattaColors.Border),
                        modifier = if (isWeek) Modifier.fillMaxWidth().weight(1f) else Modifier.fillMaxWidth(),
                    ) {
                        Column(modifier = if (isWeek) Modifier.fillMaxSize().padding(12.dp) else Modifier.padding(12.dp)) {
                            CalendarPeriodHeader(
                                state = state,
                                onToday = { scope.launch { presenter.moveToday() } },
                                onPrevious = { scope.launch { presenter.movePrevious() } },
                                onNext = { scope.launch { presenter.moveNext() } },
                            )
                            Spacer(modifier = Modifier.height(6.dp))
                            if (state.viewType == CalendarViewType.MONTH) {
                                MonthCalendarGrid(
                                    year = state.displayYear,
                                    month = state.displayMonth,
                                    today = today,
                                    selectedDate = state.selectedDate,
                                    categoryCodesForDate = { state.categoryCodesForDate(it) },
                                    onSelectDate = { d -> scope.launch { presenter.selectDate(d) } },
                                )
                            } else {
                                // sd11-20: 縦長の週表示(8:00〜22:00 の時刻の列)
                                WeekTimelineView(
                                    layout = state.weekTimelineLayout(),
                                    today = today,
                                    selectedDate = state.selectedDate,
                                    expandedScheduleId = state.expandedScheduleId,
                                    scrollState = timelineScroll,
                                    onSelectDate = { d -> scope.launch { presenter.selectDate(d) } },
                                    onTapSchedule = { id -> presenter.toggleScheduleDetail(id) },
                                    onTapEvent = { ev -> presenter.onEventTapped(ev, onOpenEventDetail) },
                                    modifier = Modifier.weight(1f),
                                )
                            }
                        }
                    }

                    // 読み込み・エラー・イベントタップ案内
                    if (state.isLoading) {
                        LoadingBox(modifier = Modifier.height(48.dp))
                    }
                    state.errorMessage?.let { msg ->
                        ErrorBanner(msg, onRetry = { scope.launch { presenter.load() } })
                    }

                    // sd11-32: 選択日の見出し + 予定一覧(月表示。週表示は時刻の列に日ごとに並ぶ)
                    if (!isWeek) {
                        DayScheduleSectionHeader(
                            date = state.selectedDate,
                            today = today,
                            count = dayEntries.size,
                            selectedCategory = if (state.mode == CalendarMode.PERSONAL) state.selectedCategory else null,
                        )

                        if (dayEntries.isEmpty() && !state.isLoading) {
                            EmptyStateBox("この日の予定はありません")
                        } else {
                            dayEntries.forEach { entry ->
                                when (entry) {
                                    is CalendarDayEntry.Schedule -> {
                                        ScheduleItemCard(
                                            item = entry.item,
                                            isExpanded = state.expandedScheduleId == entry.item.scheduleId,
                                            isDeleting = state.isDeleting,
                                            onTap = { presenter.toggleScheduleDetail(entry.item.scheduleId) },
                                            onEdit = { onEditSchedule(entry.item.scheduleId) },
                                            onRequestDelete = { deleteTarget = entry.item },
                                        )
                                    }
                                    is CalendarDayEntry.Event -> {
                                        EventItemCard(
                                            item = entry.item,
                                            onTap = { presenter.onEventTapped(entry.item, onOpenEventDetail) },
                                        )
                                    }
                                }
                            }
                        }

                        Spacer(modifier = Modifier.height(FabBottomPadding))
                    }
                }

                // sd11-38: 週表示では、選んだ自分の予定の詳細を下から出す(fragment_calendar_week_detail.xml)
                val sheetEntry = if (isWeek) state.expandedSchedule() else null
                AnimatedVisibility(
                    visible = sheetEntry != null,
                    enter = slideInVertically(initialOffsetY = { it }),
                    exit = slideOutVertically(targetOffsetY = { it }),
                ) {
                    sheetEntry?.let { entry ->
                        WeekScheduleDetailSheet(
                            item = entry.item,
                            isDeleting = state.isDeleting,
                            onClose = { presenter.toggleScheduleDetail(entry.item.scheduleId) },
                            onEdit = { onEditSchedule(entry.item.scheduleId) },
                            onRequestDelete = { deleteTarget = entry.item },
                        )
                    }
                }
            }
            // 予定を追加する丸いボタン(fragment_calendar.xml btn46)。週表示の詳細を出している間は隠す
            if (!(isWeek && state.expandedSchedule() != null)) {
                KamattaFab(
                    onClick = { onAddSchedule(state.selectedDate.toIsoDate()) },
                    contentDescription = "予定を追加",
                    modifier = Modifier.align(Alignment.BottomEnd),
                )
            }
        }
    }

    // 削除確認ダイアログ(sd11-42〜49)
    deleteTarget?.let { target ->
        KamattaDialog(
            title = "予定を削除しますか？",
            message = "「${target.title}」を削除します。元に戻せません。",
            icon = Res.drawable.ic_delete,
            confirmText = "削除する",
            confirmEnabled = !state.isDeleting,
            onConfirm = {
                scope.launch {
                    val ok = presenter.deleteSchedule(target.scheduleId)
                    if (ok) deleteTarget = null
                }
            },
            onDismiss = { if (!state.isDeleting) deleteTarget = null },
        )
    }
}

/** 月 / 週 の切り替え(fragment_calendar.xml btn4・btn5)。 */
@Composable
private fun ViewTypeSegment(
    selected: CalendarViewType,
    onSelect: (CalendarViewType) -> Unit,
) {
    val types = CalendarViewType.entries
    InsetSegmentedTabs(
        labels = types.map { it.label },
        selectedIndex = types.indexOf(selected),
        onSelect = { index -> onSelect(types[index]) },
    )
}

/** カテゴリの絞り込み(fragment_calendar.xml btn6〜12: 高さ 36・角丸 18・13sp。「すべて」の選択中は text_primary の地)。 */
@Composable
private fun CategoryFilterRow(
    selectedCategory: Int?,
    onSelectCategory: (Int?) -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        CategoryChip(
            label = "すべて",
            selected = selectedCategory == null,
            selectedColor = KamattaColors.TextPrimary,
            dotColor = null,
            onClick = { onSelectCategory(null) },
        )
        ScheduleCategoryOption.entries.forEach { opt ->
            val color = scheduleCategoryColor(opt.code)
            CategoryChip(
                label = opt.label,
                selected = selectedCategory == opt.code,
                selectedColor = color,
                dotColor = color,
                onClick = { onSelectCategory(opt.code) },
            )
        }
    }
}

@Composable
private fun CategoryChip(
    label: String,
    selected: Boolean,
    selectedColor: Color,
    dotColor: Color?,
    onClick: () -> Unit,
) {
    val shape = RoundedCornerShape(18.dp)
    Row(
        modifier = Modifier
            .heightIn(min = 36.dp)
            .clip(shape)
            .background(if (selected) selectedColor else KamattaColors.White)
            .border(1.dp, if (selected) selectedColor else KamattaColors.CD5D9E3, shape)
            .clickable(onClick = onClick)
            .padding(horizontal = 15.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (dotColor != null) {
            Box(
                modifier = Modifier
                    .size(8.dp)
                    .clip(CircleShape)
                    .background(if (selected) KamattaColors.White else dotColor),
            )
            Spacer(modifier = Modifier.width(6.dp))
        }
        Text(
            text = label,
            fontSize = KamattaTextSize.T13,
            fontWeight = if (selected) FontWeight.Bold else FontWeight.Normal,
            color = if (selected) KamattaColors.White else KamattaColors.TextPrimary,
        )
    }
}

@Composable
private fun CalendarPeriodHeader(
    state: CalendarUiState,
    onToday: () -> Unit,
    onPrevious: () -> Unit,
    onNext: () -> Unit,
) {
    val title = if (state.viewType == CalendarViewType.MONTH) {
        "${state.displayYear}年 ${state.displayMonth}月"
    } else {
        val sun = state.selectedDate.startOfWeekSunday()
        val sat = sun.plusDays(6)
        "${sun.year}年 ${sun.month}月${sun.day}日〜${sat.month}月${sat.day}日"
    }
    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.SpaceBetween,
    ) {
        Text(
            text = title,
            fontSize = if (state.viewType == CalendarViewType.MONTH) KamattaTextSize.T17 else KamattaTextSize.T16,
            fontWeight = FontWeight.Bold,
            color = KamattaColors.TextPrimary,
        )
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            Box(
                modifier = Modifier
                    .heightIn(min = 32.dp)
                    .clip(RoundedCornerShape(16.dp))
                    .background(KamattaColors.White)
                    .border(1.dp, KamattaColors.Border, RoundedCornerShape(16.dp))
                    .clickable(onClick = onToday)
                    .padding(horizontal = 13.dp),
                contentAlignment = Alignment.Center,
            ) {
                Text("今日", fontSize = KamattaTextSize.T12, fontWeight = FontWeight.Bold, color = KamattaColors.TextPrimary)
            }
            val unit = if (state.viewType == CalendarViewType.MONTH) "月" else "週"
            PeriodArrowButton(Res.drawable.ic_back_20, "前の$unit", onPrevious)
            PeriodArrowButton(Res.drawable.ic_chevron_right_20, "次の$unit", onNext)
        }
    }
}

/** 前・次の期間へ動かす 40×40 の矢印(ic_back_20 / ic_chevron_right_20)。 */
@Composable
private fun PeriodArrowButton(icon: DrawableResource, contentDescription: String, onClick: () -> Unit) {
    Box(
        modifier = Modifier
            .size(40.dp)
            .clip(RoundedCornerShape(10.dp))
            .clickable(onClick = onClick)
            .semantics { this.contentDescription = contentDescription },
        contentAlignment = Alignment.Center,
    ) {
        KamattaIcon(icon, null, 20.dp, KamattaColors.TextPrimary)
    }
}

@Composable
private fun MonthCalendarGrid(
    year: Int,
    month: Int,
    today: JstDate,
    selectedDate: JstDate,
    categoryCodesForDate: (JstDate) -> List<Int>,
    onSelectDate: (JstDate) -> Unit,
) {
    val weekLabels = listOf("日", "月", "火", "水", "木", "金", "土")
    Row(modifier = Modifier.fillMaxWidth()) {
        weekLabels.forEachIndexed { idx, label ->
            val color = when (idx) {
                0 -> KamattaColors.Error
                6 -> KamattaColors.SaturdayBlue
                else -> KamattaColors.TextSecondary
            }
            Box(modifier = Modifier.weight(1f).padding(vertical = 4.dp), contentAlignment = Alignment.Center) {
                Text(label, fontSize = 11.sp, color = color, fontWeight = FontWeight.Medium)
            }
        }
    }

    val firstDay = JstDate(year, month, 1)
    val leadingBlanks = firstDay.dayOfWeek()
    val daysCount = JstDate.daysInMonth(year, month)
    val totalCells = ((leadingBlanks + daysCount + 6) / 7) * 7
    val weeks = totalCells / 7

    for (week in 0 until weeks) {
        Row(modifier = Modifier.fillMaxWidth().padding(vertical = 2.dp)) {
            for (dow in 0 until 7) {
                val cellIndex = week * 7 + dow
                val dayNum = cellIndex - leadingBlanks + 1
                if (dayNum in 1..daysCount) {
                    val date = JstDate(year, month, dayNum)
                    val isToday = date == today
                    val isSelected = date == selectedDate
                    val dots = categoryCodesForDate(date)
                    CalendarDayCell(
                        date = date,
                        isToday = isToday,
                        isSelected = isSelected,
                        categoryDots = dots,
                        onClick = { onSelectDate(date) },
                        modifier = Modifier.weight(1f),
                    )
                } else {
                    Spacer(modifier = Modifier.weight(1f).height(42.dp))
                }
            }
        }
    }
}

/** 週表示の 1 時間の高さ(レイアウトの 896dp / 14 時間)。 */
private val WEEK_HOUR_HEIGHT = 64.dp

/** 週表示の時刻の見出しの列の幅。 */
private val WEEK_TIME_COLUMN_WIDTH = 36.dp

@Composable
private fun WeekTimelineView(
    layout: WeekTimelineLayout,
    today: JstDate,
    selectedDate: JstDate,
    expandedScheduleId: Long?,
    scrollState: ScrollState,
    onSelectDate: (JstDate) -> Unit,
    onTapSchedule: (Long) -> Unit,
    onTapEvent: (CalendarEventItemDto) -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(modifier = modifier.fillMaxWidth()) {
        // 曜日と日付の見出し(押すとその日を選ぶ: sd11-31)
        Row(modifier = Modifier.fillMaxWidth()) {
            Spacer(modifier = Modifier.width(WEEK_TIME_COLUMN_WIDTH))
            layout.days.forEach { date ->
                val dow = date.dayOfWeek()
                val labelColor = when (dow) {
                    0 -> KamattaColors.Error
                    6 -> KamattaColors.SaturdayBlue
                    else -> KamattaColors.TextSecondary
                }
                val isSelected = date == selectedDate
                val isToday = date == today
                Column(
                    modifier = Modifier
                        .weight(1f)
                        .clip(RoundedCornerShape(8.dp))
                        .clickable { onSelectDate(date) }
                        .padding(vertical = 2.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    Text(date.dayOfWeekLabel(), fontSize = 11.sp, color = labelColor)
                    Box(
                        modifier = Modifier
                            .padding(top = 2.dp)
                            .size(30.dp)
                            .clip(CircleShape)
                            .background(
                                when {
                                    isSelected -> KamattaColors.TextPrimary
                                    isToday -> KamattaColors.PrimaryContainer
                                    else -> Color.Transparent
                                },
                            ),
                        contentAlignment = Alignment.Center,
                    ) {
                        Text(
                            text = date.day.toString(),
                            fontSize = 14.sp,
                            fontWeight = if (isSelected || isToday) FontWeight.Bold else FontWeight.Normal,
                            color = when {
                                isSelected -> KamattaColors.White
                                isToday -> KamattaColors.OnPrimaryContainer
                                dow == 0 -> KamattaColors.Error
                                dow == 6 -> KamattaColors.SaturdayBlue
                                else -> KamattaColors.TextPrimary
                            },
                        )
                    }
                }
            }
        }
        HorizontalDivider(color = KamattaColors.Divider)

        // 終日の行
        Row(modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp)) {
            Text(
                text = "終日",
                fontSize = 10.sp,
                color = KamattaColors.TextSecondary,
                modifier = Modifier.width(WEEK_TIME_COLUMN_WIDTH).padding(top = 6.dp),
            )
            layout.allDayEntries.forEach { entries ->
                Column(
                    modifier = Modifier.weight(1f).padding(horizontal = 1.dp),
                    verticalArrangement = Arrangement.spacedBy(2.dp),
                ) {
                    entries.forEach { entry ->
                        WeekEntryChip(
                            entry = entry,
                            isSelected = entry is CalendarDayEntry.Schedule &&
                                entry.item.scheduleId == expandedScheduleId,
                            showTime = false,
                            onTap = { tapEntry(entry, onTapSchedule, onTapEvent) },
                            modifier = Modifier.fillMaxWidth().height(28.dp),
                        )
                    }
                    if (entries.isEmpty()) Spacer(modifier = Modifier.height(28.dp))
                }
            }
        }
        HorizontalDivider(color = KamattaColors.Divider)

        // 時刻の列(8:00〜22:00)。ここだけを縦に動かす
        val totalHeight = WEEK_HOUR_HEIGHT * (WEEK_TIMELINE_END_HOUR - WEEK_TIMELINE_START_HOUR)
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .weight(1f)
                .verticalScroll(scrollState),
        ) {
            Row(modifier = Modifier.fillMaxWidth().height(totalHeight + 8.dp).padding(top = 8.dp)) {
                Box(modifier = Modifier.width(WEEK_TIME_COLUMN_WIDTH).fillMaxHeight()) {
                    for (hour in WEEK_TIMELINE_START_HOUR..WEEK_TIMELINE_END_HOUR) {
                        Text(
                            text = "$hour:00",
                            fontSize = 10.sp,
                            color = KamattaColors.TextSecondary,
                            modifier = Modifier.offset(y = WEEK_HOUR_HEIGHT * (hour - WEEK_TIMELINE_START_HOUR) - 6.dp),
                        )
                    }
                }
                layout.days.forEachIndexed { dayIndex, date ->
                    BoxWithConstraints(
                        modifier = Modifier
                            .weight(1f)
                            .fillMaxHeight()
                            .background(
                                if (date == today) KamattaColors.PrimaryContainer.copy(alpha = 0.35f) else Color.Transparent,
                            ),
                    ) {
                        val columnWidth = maxWidth
                        // 1 時間ごとの罫線
                        for (hour in 0..(WEEK_TIMELINE_END_HOUR - WEEK_TIMELINE_START_HOUR)) {
                            Box(
                                modifier = Modifier
                                    .offset(y = WEEK_HOUR_HEIGHT * hour)
                                    .fillMaxWidth()
                                    .height(1.dp)
                                    .background(KamattaColors.Divider),
                            )
                        }
                        Box(modifier = Modifier.fillMaxHeight().width(1.dp).background(KamattaColors.Divider))
                        layout.blocks.filter { it.dayIndex == dayIndex }.forEach { block ->
                            val laneWidth = columnWidth / block.laneCount
                            WeekEntryChip(
                                entry = block.entry,
                                isSelected = block.entry is CalendarDayEntry.Schedule &&
                                    block.entry.item.scheduleId == expandedScheduleId,
                                showTime = true,
                                onTap = { tapEntry(block.entry, onTapSchedule, onTapEvent) },
                                modifier = Modifier
                                    .offset(
                                        x = laneWidth * block.lane,
                                        y = WEEK_HOUR_HEIGHT * block.startMinute / 60,
                                    )
                                    .width(laneWidth)
                                    .height(WEEK_HOUR_HEIGHT * (block.endMinute - block.startMinute) / 60)
                                    .padding(horizontal = 1.dp, vertical = 1.dp),
                            )
                        }
                        // 今の時刻の線(今日の列だけ)
                        if (date == today) {
                            val nowMinute = nowJstMinuteOfDay() - WEEK_TIMELINE_START_HOUR * 60
                            if (nowMinute in 0..(WEEK_TIMELINE_TOTAL_MINUTES)) {
                                Box(
                                    modifier = Modifier
                                        .offset(y = WEEK_HOUR_HEIGHT * nowMinute / 60)
                                        .fillMaxWidth()
                                        .height(2.dp)
                                        .background(KamattaColors.Error),
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}

private fun tapEntry(
    entry: CalendarDayEntry,
    onTapSchedule: (Long) -> Unit,
    onTapEvent: (CalendarEventItemDto) -> Unit,
) {
    when (entry) {
        is CalendarDayEntry.Schedule -> onTapSchedule(entry.item.scheduleId)
        is CalendarDayEntry.Event -> onTapEvent(entry.item)
    }
}

/** 週表示の予定・イベントの小さな札(カテゴリの色。中止イベントは取り消し線)。 */
@Composable
private fun WeekEntryChip(
    entry: CalendarDayEntry,
    isSelected: Boolean,
    showTime: Boolean,
    onTap: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val isCanceled = entry is CalendarDayEntry.Event && entry.item.eventStatus == 2
    val color = if (isCanceled) KamattaColors.Error else scheduleCategoryColor(entry.categoryCode)
    val title = when (entry) {
        is CalendarDayEntry.Schedule -> entry.item.title
        is CalendarDayEntry.Event -> if (isCanceled) "中止 ${entry.item.eventTitle}" else entry.item.eventTitle
    }
    Row(
        modifier = modifier
            .clip(RoundedCornerShape(4.dp))
            .background(color.copy(alpha = if (isSelected) 0.32f else 0.16f))
            .then(if (isSelected) Modifier.border(1.dp, color, RoundedCornerShape(4.dp)) else Modifier)
            .clickable(onClick = onTap),
    ) {
        Box(modifier = Modifier.width(3.dp).fillMaxHeight().background(color))
        Column(modifier = Modifier.padding(horizontal = 3.dp, vertical = 2.dp)) {
            Text(
                text = title,
                fontSize = 10.sp,
                fontWeight = FontWeight.Bold,
                color = KamattaColors.TextPrimary,
                textDecoration = if (isCanceled) TextDecoration.LineThrough else TextDecoration.None,
                maxLines = 3,
                overflow = TextOverflow.Ellipsis,
                lineHeight = 13.sp,
            )
            if (showTime) {
                Text(
                    text = formatJstTime(entry.startsAt),
                    fontSize = 9.sp,
                    color = KamattaColors.TextSecondary,
                    maxLines = 1,
                )
            }
        }
    }
}

/** sd11-38: 週表示で選んだ自分の予定の詳細(下から出す。fragment_calendar_week_detail.xml)。 */
@Composable
private fun WeekScheduleDetailSheet(
    item: UserScheduleItemDto,
    isDeleting: Boolean,
    onClose: () -> Unit,
    onEdit: () -> Unit,
    onRequestDelete: () -> Unit,
) {
    val catColor = scheduleCategoryColor(item.category)
    Surface(
        shape = RoundedCornerShape(topStart = 20.dp, topEnd = 20.dp),
        color = KamattaColors.White,
        shadowElevation = 8.dp,
        modifier = Modifier.fillMaxWidth(),
    ) {
        Column(modifier = Modifier.padding(start = 16.dp, top = 8.dp, end = 16.dp, bottom = 16.dp)) {
            SheetHandle(modifier = Modifier.align(Alignment.CenterHorizontally))
            Row(
                modifier = Modifier.fillMaxWidth().padding(top = 12.dp),
                verticalAlignment = Alignment.Top,
            ) {
                Box(
                    modifier = Modifier
                        .width(4.dp)
                        .height(49.dp)
                        .clip(RoundedCornerShape(2.dp))
                        .background(catColor),
                )
                Column(modifier = Modifier.weight(1f).padding(start = 10.dp)) {
                    Text(
                        text = item.title,
                        fontSize = KamattaTextSize.T18,
                        fontWeight = FontWeight.Bold,
                        color = KamattaColors.TextPrimary,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.padding(bottom = 4.dp),
                    )
                    StatusBadge(item.categoryLabel, catColor.copy(alpha = 0.14f), catColor)
                }
                Box(
                    modifier = Modifier
                        .padding(start = 10.dp)
                        .size(44.dp)
                        .clip(CircleShape)
                        .background(KamattaColors.Divider)
                        .clickable(onClick = onClose)
                        .semantics { contentDescription = "閉じる" },
                    contentAlignment = Alignment.Center,
                ) {
                    KamattaIcon(Res.drawable.ic_close_20, null, 20.dp, KamattaColors.TextPrimary)
                }
            }
            Column(
                modifier = Modifier
                    .padding(top = 12.dp)
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(12.dp))
                    .background(KamattaColors.Background)
                    .padding(horizontal = 14.dp, vertical = 12.dp),
            ) {
                DetailRow("日時", formatJstScheduleRange(item.startsAt, item.endsAt, item.allDay))
                item.place?.takeIf { it.isNotBlank() }?.let { DetailRow("場所", it) }
                item.memo?.takeIf { it.isNotBlank() }?.let { DetailRow("メモ", it) }
            }
            ScheduleActionButtons(
                isDeleting = isDeleting,
                onEdit = onEdit,
                onRequestDelete = onRequestDelete,
                modifier = Modifier.padding(top = 12.dp),
            )
        }
    }
}

/** 予定の「編集」(primary・ic_edit)と「削除」(白地・border の線・ic_delete_16・error_dark)を横に並べる。 */
@Composable
private fun ScheduleActionButtons(
    isDeleting: Boolean,
    onEdit: () -> Unit,
    onRequestDelete: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Row(modifier = modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        KamattaButton(
            text = "編集",
            onClick = onEdit,
            enabled = !isDeleting,
            icon = Res.drawable.ic_edit,
            size = KamattaButtonSize.Medium,
            modifier = Modifier.weight(1f),
        )
        val shape = RoundedCornerShape(10.dp)
        Row(
            modifier = Modifier
                .weight(1f)
                .heightIn(min = 40.dp)
                .clip(shape)
                .background(KamattaColors.White)
                .border(1.dp, KamattaColors.Border, shape)
                .clickable(enabled = !isDeleting, onClick = onRequestDelete),
            horizontalArrangement = Arrangement.Center,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            val color = if (isDeleting) KamattaColors.TextHint else KamattaColors.ErrorDark
            KamattaIcon(Res.drawable.ic_delete_16, null, 16.dp, color)
            Spacer(modifier = Modifier.width(6.dp))
            Text("削除", fontSize = KamattaTextSize.T14, fontWeight = FontWeight.Bold, color = color)
        }
    }
}

@Composable
private fun CalendarDayCell(
    date: JstDate,
    isToday: Boolean,
    isSelected: Boolean,
    categoryDots: List<Int>,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val dow = date.dayOfWeek()
    val defaultTextColor = when (dow) {
        0 -> KamattaColors.Error
        6 -> KamattaColors.SaturdayBlue
        else -> KamattaColors.TextPrimary
    }
    val circleBg = when {
        isSelected -> KamattaColors.TextPrimary
        isToday -> KamattaColors.PrimaryContainer
        else -> Color.Transparent
    }
    val textColor = when {
        isSelected -> KamattaColors.White
        isToday -> KamattaColors.OnPrimaryContainer
        else -> defaultTextColor
    }
    Column(
        modifier = modifier
            .clip(RoundedCornerShape(8.dp))
            .clickable(onClick = onClick)
            .padding(vertical = 2.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Box(
            modifier = Modifier
                .size(30.dp)
                .clip(CircleShape)
                .background(circleBg),
            contentAlignment = Alignment.Center,
        ) {
            Text(
                text = date.day.toString(),
                fontSize = 14.sp,
                fontWeight = if (isSelected || isToday) FontWeight.Bold else FontWeight.Normal,
                color = textColor,
            )
        }
        Spacer(modifier = Modifier.height(3.dp))
        Row(
            modifier = Modifier.height(6.dp),
            horizontalArrangement = Arrangement.spacedBy(2.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            categoryDots.take(4).forEach { catCode ->
                Box(
                    modifier = Modifier
                        .size(6.dp)
                        .clip(CircleShape)
                        .background(scheduleCategoryColor(catCode)),
                )
            }
        }
    }
}

@Composable
private fun DayScheduleSectionHeader(
    date: JstDate,
    today: JstDate,
    count: Int,
    selectedCategory: Int?,
) {
    val todayPrefix = if (date == today) "今日 " else ""
    val catSuffix = selectedCategory?.let {
        " · ${ScheduleCategoryOption.fromCode(it).label}のみ"
    }.orEmpty()
    Row(
        modifier = Modifier.fillMaxWidth().padding(horizontal = 4.dp, vertical = 2.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text = "$todayPrefix${date.month}月${date.day}日（${date.dayOfWeekLabel()}）",
            fontSize = 15.sp,
            fontWeight = FontWeight.Bold,
            color = KamattaColors.TextPrimary,
        )
        Text(
            text = "予定 ${count}件$catSuffix",
            fontSize = 12.sp,
            color = KamattaColors.TextSecondary,
        )
    }
}

@Composable
private fun ScheduleItemCard(
    item: UserScheduleItemDto,
    isExpanded: Boolean,
    isDeleting: Boolean,
    onTap: () -> Unit,
    onEdit: () -> Unit,
    onRequestDelete: () -> Unit,
) {
    val catColor = scheduleCategoryColor(item.category)
    Surface(
        shape = RoundedCornerShape(12.dp),
        color = KamattaColors.Surface,
        border = BorderStroke(1.dp, if (isExpanded) catColor else KamattaColors.Border),
        modifier = Modifier.fillMaxWidth().clickable(onClick = onTap),
    ) {
        Column(modifier = Modifier.padding(12.dp)) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Box(
                    modifier = Modifier
                        .width(4.dp)
                        .height(40.dp)
                        .clip(RoundedCornerShape(2.dp))
                        .background(catColor),
                )
                Column(modifier = Modifier.width(56.dp)) {
                    if (item.allDay) {
                        Text("終日", fontSize = 12.sp, fontWeight = FontWeight.Bold, color = catColor)
                    } else {
                        Text(
                            text = formatJstTime(item.startsAt),
                            fontSize = 13.sp,
                            fontWeight = FontWeight.Bold,
                            color = KamattaColors.TextPrimary,
                        )
                        Text(
                            text = "〜${formatJstTime(item.endsAt)}",
                            fontSize = 11.sp,
                            color = KamattaColors.TextSecondary,
                        )
                    }
                }
                Column(modifier = Modifier.weight(1f)) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        StatusBadge(item.categoryLabel, catColor.copy(alpha = 0.14f), catColor)
                    }
                    Spacer(modifier = Modifier.height(2.dp))
                    Text(
                        text = item.title,
                        fontSize = 15.sp,
                        fontWeight = FontWeight.Bold,
                        color = KamattaColors.TextPrimary,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                    )
                    val subtitle = buildString {
                        item.place?.takeIf { it.isNotBlank() }?.let {
                            append(it)
                            append(" · ")
                        }
                        append("自分で追加")
                    }
                    Text(subtitle, fontSize = 12.sp, color = KamattaColors.TextSecondary)
                }
            }

            // sd11-37: タップで選んだ予定の下に詳細 + 編集・削除を表示
            if (isExpanded) {
                Spacer(modifier = Modifier.height(10.dp))
                HorizontalDivider(color = KamattaColors.Divider)
                Spacer(modifier = Modifier.height(8.dp))
                DetailRow("日時", formatJstScheduleRange(item.startsAt, item.endsAt, item.allDay))
                item.place?.takeIf { it.isNotBlank() }?.let {
                    DetailRow("場所", it)
                }
                item.memo?.takeIf { it.isNotBlank() }?.let {
                    DetailRow("メモ", it)
                }
                ScheduleActionButtons(
                    isDeleting = isDeleting,
                    onEdit = onEdit,
                    onRequestDelete = onRequestDelete,
                    modifier = Modifier.padding(top = 10.dp),
                )
            }
        }
    }
}

@Composable
private fun EventItemCard(
    item: CalendarEventItemDto,
    onTap: () -> Unit,
) {
    val isCanceled = item.eventStatus == 2
    val accentColor = if (isCanceled) KamattaColors.Error else KamattaColors.CategoryEvent
    Surface(
        shape = RoundedCornerShape(12.dp),
        color = if (isCanceled) KamattaColors.ErrorSurface else KamattaColors.Surface,
        border = BorderStroke(1.dp, if (isCanceled) KamattaColors.Error else KamattaColors.Border),
        modifier = Modifier.fillMaxWidth().clickable(onClick = onTap),
    ) {
        Row(
            modifier = Modifier.padding(12.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Box(
                modifier = Modifier
                    .width(4.dp)
                    .height(40.dp)
                    .clip(RoundedCornerShape(2.dp))
                    .background(accentColor),
            )
            Column(modifier = Modifier.width(56.dp)) {
                Text(
                    text = formatJstTime(item.startsAt),
                    fontSize = 13.sp,
                    fontWeight = FontWeight.Bold,
                    color = if (isCanceled) KamattaColors.ErrorDark else KamattaColors.TextPrimary,
                )
                Text(
                    text = "〜${formatJstTime(item.endsAt)}",
                    fontSize = 11.sp,
                    color = KamattaColors.TextSecondary,
                )
            }
            Column(modifier = Modifier.weight(1f)) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    StatusBadge("イベント", KamattaColors.PrimaryContainer, KamattaColors.OnPrimaryContainer)
                    if (isCanceled) {
                        StatusBadge("中止", KamattaColors.Error, KamattaColors.White, cornerRadius = 8.dp)
                    }
                }
                Spacer(modifier = Modifier.height(2.dp))
                Text(
                    text = item.eventTitle,
                    fontSize = 15.sp,
                    fontWeight = FontWeight.Bold,
                    color = if (isCanceled) KamattaColors.TextSecondary else KamattaColors.TextPrimary,
                    textDecoration = if (isCanceled) TextDecoration.LineThrough else TextDecoration.None,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
                val statusLabel = when {
                    isCanceled -> "主催者が中止しました"
                    item.isParticipating -> "参加中"
                    else -> item.organizerDisplayName
                }
                val subtitle = if (item.place.isNotBlank()) "${item.place} · $statusLabel" else statusLabel
                Text(subtitle, fontSize = 12.sp, color = KamattaColors.TextSecondary)
            }
        }
    }
}

/** 詳細の 1 行(見出し 40dp 幅・12sp text_secondary、値 14sp)。 */
@Composable
private fun DetailRow(label: String, value: String) {
    Row(
        modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Text(
            text = label,
            fontSize = KamattaTextSize.T12,
            color = KamattaColors.TextSecondary,
            modifier = Modifier.width(40.dp).padding(top = 2.dp),
        )
        Text(
            text = value,
            fontSize = KamattaTextSize.T14,
            color = KamattaColors.TextPrimary,
            lineHeight = 21.sp,
            modifier = Modifier.weight(1f),
        )
    }
}
