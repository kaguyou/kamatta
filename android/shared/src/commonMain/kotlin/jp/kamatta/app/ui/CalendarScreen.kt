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
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.OutlinedButton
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
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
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
    onAddSchedule: (initialDate: String) -> Unit,
    onEditSchedule: (scheduleId: Long) -> Unit,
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
        // 月表示は画面全体を縦に動かす。週表示は時刻の列だけを動かし、詳細を下から出す(レイアウト fragment_calendar_week*.xml)
        val contentScroll = rememberScrollState()
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .weight(1f)
                .then(if (isWeek) Modifier else Modifier.verticalScroll(contentScroll))
                .padding(horizontal = 12.dp, vertical = 10.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            // sd11-13: 個人カレンダー / 全体カレンダー切替プルダウン
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box {
                    OutlinedButton(
                        onClick = { modeMenuExpanded = true },
                        shape = RoundedCornerShape(10.dp),
                        border = BorderStroke(1.dp, KamattaColors.Border),
                    ) {
                        Text(
                            text = "${state.mode.label} ▼",
                            fontSize = 15.sp,
                            fontWeight = FontWeight.Bold,
                            color = KamattaColors.TextPrimary,
                        )
                    }
                    DropdownMenu(
                        expanded = modeMenuExpanded,
                        onDismissRequest = { modeMenuExpanded = false },
                    ) {
                        CalendarMode.entries.forEach { mode ->
                            DropdownMenuItem(
                                text = { Text(mode.label) },
                                onClick = {
                                    modeMenuExpanded = false
                                    scope.launch { presenter.selectMode(mode) }
                                },
                            )
                        }
                    }
                }
                Button(
                    onClick = { onAddSchedule(state.selectedDate.toIsoDate()) },
                    colors = ButtonDefaults.buttonColors(
                        containerColor = KamattaColors.Primary,
                        contentColor = KamattaColors.TextPrimary,
                    ),
                    shape = RoundedCornerShape(10.dp),
                ) {
                    Text("予定を追加", fontSize = 13.sp, fontWeight = FontWeight.Bold)
                }
            }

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
                color = KamattaColors.Surface,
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
                            onTapEvent = { ev -> presenter.onEventTapped(ev) },
                            modifier = Modifier.weight(1f),
                        )
                    }
                }
            }

            // 読み込み・エラー・イベントタップ案内
            if (state.isLoading) {
                Box(modifier = Modifier.fillMaxWidth().padding(12.dp), contentAlignment = Alignment.Center) {
                    CircularProgressIndicator(modifier = Modifier.size(24.dp))
                }
            }
            state.errorMessage?.let { msg ->
                Surface(
                    shape = RoundedCornerShape(10.dp),
                    color = KamattaColors.ErrorContainer,
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Row(
                        modifier = Modifier.padding(12.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(msg, color = KamattaColors.ErrorDark, fontSize = 13.sp, modifier = Modifier.weight(1f))
                        TextButton(onClick = { scope.launch { presenter.load() } }) {
                            Text("再読み込み", color = KamattaColors.ErrorDark, fontWeight = FontWeight.Bold)
                        }
                    }
                }
            }
            state.eventTapNotice?.let { notice ->
                Surface(
                    shape = RoundedCornerShape(10.dp),
                    color = KamattaColors.PrimaryContainer,
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Row(
                        modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = notice,
                            color = KamattaColors.OnPrimaryContainer,
                            fontSize = 13.sp,
                            modifier = Modifier.weight(1f),
                        )
                        TextButton(onClick = { presenter.clearEventTapNotice() }) {
                            Text("閉じる", color = KamattaColors.OnPrimaryContainer, fontSize = 12.sp)
                        }
                    }
                }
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
                    Surface(
                        shape = RoundedCornerShape(12.dp),
                        color = KamattaColors.Surface,
                        border = BorderStroke(1.dp, KamattaColors.Border),
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Text(
                            text = "この日の予定はありません",
                            color = KamattaColors.TextSecondary,
                            fontSize = 14.sp,
                            modifier = Modifier.padding(16.dp),
                        )
                    }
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
                                    onTap = { presenter.onEventTapped(entry.item) },
                                )
                            }
                        }
                    }
                }

                Spacer(modifier = Modifier.height(24.dp))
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

    // 削除確認ダイアログ(sd11-42〜49)
    deleteTarget?.let { target ->
        AlertDialog(
            onDismissRequest = { if (!state.isDeleting) deleteTarget = null },
            title = { Text("予定を削除") },
            text = { Text("「${target.title}」を削除しますか？") },
            confirmButton = {
                TextButton(
                    enabled = !state.isDeleting,
                    onClick = {
                        scope.launch {
                            val ok = presenter.deleteSchedule(target.scheduleId)
                            if (ok) deleteTarget = null
                        }
                    },
                ) {
                    Text("削除", color = KamattaColors.Error, fontWeight = FontWeight.Bold)
                }
            },
            dismissButton = {
                TextButton(
                    enabled = !state.isDeleting,
                    onClick = { deleteTarget = null },
                ) {
                    Text("キャンセル")
                }
            },
        )
    }
}

@Composable
private fun ViewTypeSegment(
    selected: CalendarViewType,
    onSelect: (CalendarViewType) -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(12.dp))
            .background(KamattaColors.SegmentBackground)
            .padding(3.dp),
    ) {
        CalendarViewType.entries.forEach { vt ->
            val isSelected = selected == vt
            Box(
                modifier = Modifier
                    .weight(1f)
                    .clip(RoundedCornerShape(10.dp))
                    .background(if (isSelected) KamattaColors.Surface else Color.Transparent)
                    .clickable { onSelect(vt) }
                    .padding(vertical = 8.dp),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    text = vt.label,
                    fontSize = 14.sp,
                    fontWeight = if (isSelected) FontWeight.Bold else FontWeight.Normal,
                    color = if (isSelected) KamattaColors.TextPrimary else KamattaColors.TextSecondary,
                )
            }
        }
    }
}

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
        val allSelected = selectedCategory == null
        Surface(
            shape = RoundedCornerShape(18.dp),
            color = if (allSelected) KamattaColors.TextPrimary else KamattaColors.Surface,
            border = BorderStroke(
                1.dp,
                if (allSelected) KamattaColors.TextPrimary else KamattaColors.BorderStrong,
            ),
            modifier = Modifier.clickable { onSelectCategory(null) },
        ) {
            Text(
                text = "すべて",
                fontSize = 13.sp,
                fontWeight = if (allSelected) FontWeight.Bold else FontWeight.Normal,
                color = if (allSelected) Color.White else KamattaColors.TextPrimary,
                modifier = Modifier.padding(horizontal = 14.dp, vertical = 7.dp),
            )
        }
        ScheduleCategoryOption.entries.forEach { opt ->
            val isSelected = selectedCategory == opt.code
            val dotColor = scheduleCategoryColor(opt.code)
            Surface(
                shape = RoundedCornerShape(18.dp),
                color = if (isSelected) dotColor else KamattaColors.Surface,
                border = BorderStroke(1.dp, if (isSelected) dotColor else KamattaColors.BorderStrong),
                modifier = Modifier.clickable { onSelectCategory(opt.code) },
            ) {
                Row(
                    modifier = Modifier.padding(horizontal = 12.dp, vertical = 7.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    Box(
                        modifier = Modifier
                            .size(8.dp)
                            .clip(CircleShape)
                            .background(if (isSelected) Color.White else dotColor),
                    )
                    Text(
                        text = opt.label,
                        fontSize = 13.sp,
                        fontWeight = if (isSelected) FontWeight.Bold else FontWeight.Normal,
                        color = if (isSelected) Color.White else KamattaColors.TextPrimary,
                    )
                }
            }
        }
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
            fontSize = 16.sp,
            fontWeight = FontWeight.Bold,
            color = KamattaColors.TextPrimary,
        )
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            OutlinedButton(
                onClick = onToday,
                shape = RoundedCornerShape(14.dp),
                border = BorderStroke(1.dp, KamattaColors.Border),
            ) {
                Text("今日", fontSize = 12.sp, fontWeight = FontWeight.Bold, color = KamattaColors.TextPrimary)
            }
            TextButton(onClick = onPrevious) {
                Text("<", fontSize = 16.sp, fontWeight = FontWeight.Bold, color = KamattaColors.TextPrimary)
            }
            TextButton(onClick = onNext) {
                Text(">", fontSize = 16.sp, fontWeight = FontWeight.Bold, color = KamattaColors.TextPrimary)
            }
        }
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
                                isSelected -> Color.White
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
        color = KamattaColors.Surface,
        border = BorderStroke(1.dp, KamattaColors.Border),
        shadowElevation = 8.dp,
        modifier = Modifier.fillMaxWidth(),
    ) {
        Column(modifier = Modifier.padding(horizontal = 16.dp, vertical = 12.dp)) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Box(
                    modifier = Modifier
                        .width(4.dp)
                        .height(36.dp)
                        .clip(RoundedCornerShape(2.dp))
                        .background(catColor),
                )
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = item.title,
                        fontSize = 16.sp,
                        fontWeight = FontWeight.Bold,
                        color = KamattaColors.TextPrimary,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Text(
                        text = item.categoryLabel,
                        fontSize = 12.sp,
                        fontWeight = FontWeight.Bold,
                        color = catColor,
                    )
                }
                TextButton(onClick = onClose) {
                    Text("閉じる", fontSize = 13.sp, color = KamattaColors.TextSecondary)
                }
            }
            Spacer(modifier = Modifier.height(6.dp))
            DetailRow("日時", formatJstScheduleRange(item.startsAt, item.endsAt, item.allDay))
            item.place?.takeIf { it.isNotBlank() }?.let { DetailRow("場所", it) }
            item.memo?.takeIf { it.isNotBlank() }?.let { DetailRow("メモ", it) }
            Spacer(modifier = Modifier.height(8.dp))
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                OutlinedButton(
                    onClick = onEdit,
                    enabled = !isDeleting,
                    shape = RoundedCornerShape(8.dp),
                    modifier = Modifier.weight(1f),
                ) {
                    Text("編集", fontSize = 13.sp, color = KamattaColors.TextPrimary)
                }
                OutlinedButton(
                    onClick = onRequestDelete,
                    enabled = !isDeleting,
                    shape = RoundedCornerShape(8.dp),
                    border = BorderStroke(1.dp, KamattaColors.Error),
                    modifier = Modifier.weight(1f),
                ) {
                    Text("削除", fontSize = 13.sp, color = KamattaColors.Error)
                }
            }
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
        isSelected -> Color.White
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
                        Surface(
                            shape = RoundedCornerShape(6.dp),
                            color = catColor.copy(alpha = 0.14f),
                        ) {
                            Text(
                                text = item.categoryLabel,
                                fontSize = 11.sp,
                                fontWeight = FontWeight.Bold,
                                color = catColor,
                                modifier = Modifier.padding(horizontal = 6.dp, vertical = 2.dp),
                            )
                        }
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
                Spacer(modifier = Modifier.height(8.dp))
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.End,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    OutlinedButton(
                        onClick = onEdit,
                        enabled = !isDeleting,
                        shape = RoundedCornerShape(8.dp),
                    ) {
                        Text("編集", fontSize = 13.sp, color = KamattaColors.TextPrimary)
                    }
                    Spacer(modifier = Modifier.width(8.dp))
                    OutlinedButton(
                        onClick = onRequestDelete,
                        enabled = !isDeleting,
                        shape = RoundedCornerShape(8.dp),
                        border = BorderStroke(1.dp, KamattaColors.Error),
                    ) {
                        Text("削除", fontSize = 13.sp, color = KamattaColors.Error)
                    }
                }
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
                    Surface(
                        shape = RoundedCornerShape(6.dp),
                        color = KamattaColors.CategoryEvent.copy(alpha = 0.16f),
                    ) {
                        Text(
                            text = "イベント",
                            fontSize = 11.sp,
                            fontWeight = FontWeight.Bold,
                            color = KamattaColors.OnPrimaryContainer,
                            modifier = Modifier.padding(horizontal = 6.dp, vertical = 2.dp),
                        )
                    }
                    if (isCanceled) {
                        Surface(
                            shape = RoundedCornerShape(6.dp),
                            color = KamattaColors.ErrorContainer,
                        ) {
                            Text(
                                text = "中止",
                                fontSize = 11.sp,
                                fontWeight = FontWeight.Bold,
                                color = KamattaColors.ErrorDark,
                                modifier = Modifier.padding(horizontal = 6.dp, vertical = 2.dp),
                            )
                        }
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

@Composable
private fun DetailRow(label: String, value: String) {
    Row(
        modifier = Modifier.fillMaxWidth().padding(vertical = 2.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Text(
            text = label,
            fontSize = 12.sp,
            fontWeight = FontWeight.Bold,
            color = KamattaColors.TextSecondary,
            modifier = Modifier.width(40.dp),
        )
        Text(
            text = value,
            fontSize = 13.sp,
            color = KamattaColors.TextPrimary,
            modifier = Modifier.weight(1f),
        )
    }
}
