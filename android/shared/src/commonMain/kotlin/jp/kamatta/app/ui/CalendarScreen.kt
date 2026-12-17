package jp.kamatta.app.ui

// sd11 カレンダー画面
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

    Box(modifier = Modifier.fillMaxSize().background(KamattaColors.Background)) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState())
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
                modifier = Modifier.fillMaxWidth(),
            ) {
                Column(modifier = Modifier.padding(12.dp)) {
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
                        WeekCalendarStrip(
                            anchorDate = state.selectedDate,
                            today = today,
                            selectedDate = state.selectedDate,
                            categoryCodesForDate = { state.categoryCodesForDate(it) },
                            onSelectDate = { d -> scope.launch { presenter.selectDate(d) } },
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

            // sd11-32: 選択日の見出し + 予定一覧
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

@Composable
private fun WeekCalendarStrip(
    anchorDate: JstDate,
    today: JstDate,
    selectedDate: JstDate,
    categoryCodesForDate: (JstDate) -> List<Int>,
    onSelectDate: (JstDate) -> Unit,
) {
    val sunday = anchorDate.startOfWeekSunday()
    Row(modifier = Modifier.fillMaxWidth()) {
        for (i in 0 until 7) {
            val date = sunday.plusDays(i)
            val labelColor = when (i) {
                0 -> KamattaColors.Error
                6 -> KamattaColors.SaturdayBlue
                else -> KamattaColors.TextSecondary
            }
            Column(
                modifier = Modifier
                    .weight(1f)
                    .clickable { onSelectDate(date) }
                    .padding(vertical = 4.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                Text(date.dayOfWeekLabel(), fontSize = 11.sp, color = labelColor)
                Spacer(modifier = Modifier.height(2.dp))
                CalendarDayCell(
                    date = date,
                    isToday = date == today,
                    isSelected = date == selectedDate,
                    categoryDots = categoryCodesForDate(date),
                    onClick = { onSelectDate(date) },
                )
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
