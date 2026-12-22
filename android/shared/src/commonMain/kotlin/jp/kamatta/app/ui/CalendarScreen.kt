package jp.kamatta.app.ui

// sd11 カレンダー画面
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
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
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import jp.kamatta.app.data.CalendarEventItemDto
import jp.kamatta.app.data.ScheduleCategoryOption
import jp.kamatta.app.data.UserScheduleItemDto
import jp.kamatta.app.generated.resources.Res
import jp.kamatta.app.generated.resources.ic_back
import jp.kamatta.app.generated.resources.ic_back_20
import jp.kamatta.app.generated.resources.ic_chevron_down_18
import jp.kamatta.app.generated.resources.ic_chevron_right_20
import jp.kamatta.app.generated.resources.ic_close_20
import jp.kamatta.app.generated.resources.ic_delete
import jp.kamatta.app.generated.resources.ic_delete_16
import jp.kamatta.app.generated.resources.ic_edit
import jp.kamatta.app.platform.SystemBackHandler
import jp.kamatta.app.util.JstDate
import jp.kamatta.app.util.formatJstScheduleRange
import jp.kamatta.app.util.formatJstTime
import jp.kamatta.app.util.nowJstMinuteOfDay
import jp.kamatta.app.util.todayJstDate
import kotlinx.coroutines.launch
import org.jetbrains.compose.resources.DrawableResource

/**
 * sd11 カレンダー画面(個人 / 全体、月 / 週表示、カテゴリ絞り込み、予定詳細・編集・削除・追加)。
 * 月表示は `fragment_calendar.xml`・`fragment_calendar_detail.xml`・`fragment_calendar_filter.xml`、
 * 週表示は `fragment_calendar_week.xml`・`fragment_calendar_week_detail.xml`。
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
    val isWeek = state.viewType == CalendarViewType.WEEK
    val timelineScroll = rememberScrollState()
    val hourHeightPx = with(LocalDensity.current) { WEEK_HOUR_HEIGHT.toPx() }

    // sd11-38: 週表示で自分の予定を選んだら、下から重ねる詳細に隠れないよう時刻の列を動かす
    val weekScrollMinute = state.weekDetailScrollMinute()
    LaunchedEffect(weekScrollMinute, state.expandedScheduleId) {
        weekScrollMinute?.let { minute ->
            timelineScroll.animateScrollTo((hourHeightPx * minute / 60f).toInt())
        }
    }

    val onSelectCategory: (Int?) -> Unit = { presenter.selectCategory(it) }
    val onSelectDate: (JstDate) -> Unit = { d -> scope.launch { presenter.selectDate(d) } }
    val periodHeader: @Composable () -> Unit = {
        CalendarPeriodHeader(
            state = state,
            onToday = { scope.launch { presenter.moveToday() } },
            onPrevious = { scope.launch { presenter.movePrevious() } },
            onNext = { scope.launch { presenter.moveNext() } },
        )
    }

    Column(modifier = Modifier.fillMaxSize().background(KamattaColors.Background)) {
        // sd11 上部バー(fragment_calendar.xml: 戻る + 中央に個人/全体カレンダー切替 + 通知ベル)
        KamattaTopBarContainer {
            TopBarIconButton(Res.drawable.ic_back, "戻る", onBack)
            // sd11-13: 個人カレンダー / 全体カレンダー切替プルダウン(btn3: 18sp 太字 + ic_chevron_down_18)
            Box(modifier = Modifier.weight(1f), contentAlignment = Alignment.Center) {
                Box {
                    Row(
                        modifier = Modifier
                            .heightIn(min = 44.dp)
                            .clip(RoundedCornerShape(10.dp))
                            .clickable(role = Role.DropdownList) { modeMenuExpanded = true }
                            .padding(horizontal = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = state.mode.label,
                            fontSize = KamattaTextSize.T18,
                            fontWeight = FontWeight.Bold,
                            color = KamattaColors.TextPrimary,
                            maxLines = 1,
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

        Box(modifier = Modifier.fillMaxWidth().weight(1f)) {
            if (isWeek) {
                // 週表示: 白地の 1 枚。時刻の列だけを縦に動かす(fragment_calendar_week.xml)
                Column(modifier = Modifier.fillMaxSize().background(KamattaColors.White)) {
                    ViewTypeSegment(
                        selected = state.viewType,
                        onSelect = { vt -> scope.launch { presenter.selectViewType(vt) } },
                        modifier = Modifier.padding(start = 12.dp, top = 10.dp, end = 12.dp, bottom = 4.dp),
                    )
                    // sd11-33〜35: 週表示でも絞り込みを残す(レイアウトには無い。#151 に足した)
                    if (state.mode == CalendarMode.PERSONAL) {
                        CategoryFilterRow(
                            selectedCategory = state.selectedCategory,
                            onSelectCategory = onSelectCategory,
                            modifier = Modifier.padding(top = 6.dp, bottom = 4.dp),
                        )
                    }
                    StatusMessages(state = state, onRetry = { scope.launch { presenter.load() } }, modifier = Modifier.padding(horizontal = 12.dp))
                    Column(modifier = Modifier.fillMaxWidth().weight(1f).padding(start = 8.dp, top = 4.dp, end = 8.dp)) {
                        periodHeader()
                        // sd11-20: 縦長の週表示(8:00〜22:00 の時刻の列)
                        WeekTimelineView(
                            layout = state.weekTimelineLayout(),
                            today = today,
                            selectedDate = state.selectedDate,
                            expandedScheduleId = state.expandedScheduleId,
                            scrollState = timelineScroll,
                            onSelectDate = onSelectDate,
                            onTapSchedule = { id -> presenter.toggleScheduleDetail(id) },
                            onTapEvent = { ev -> presenter.onEventTapped(ev, onOpenEventDetail) },
                            modifier = Modifier.weight(1f),
                        )
                    }
                }
            } else {
                // 月表示: 画面全体を縦に動かす(fragment_calendar.xml: 左右 12・上 10・下 84)
                Column(
                    modifier = Modifier
                        .fillMaxSize()
                        .verticalScroll(rememberScrollState())
                        .padding(top = 10.dp, bottom = FabBottomPadding),
                ) {
                    // sd11-19〜21: 月 / 週 切り替えセグメント
                    ViewTypeSegment(
                        selected = state.viewType,
                        onSelect = { vt -> scope.launch { presenter.selectViewType(vt) } },
                        modifier = Modifier.padding(horizontal = 12.dp),
                    )
                    // sd11-33〜35: カテゴリ絞り込みチップ(個人カレンダーのみ。画面の端まで流し、内側に左右 12)
                    if (state.mode == CalendarMode.PERSONAL) {
                        CategoryFilterRow(
                            selectedCategory = state.selectedCategory,
                            onSelectCategory = onSelectCategory,
                            modifier = Modifier.padding(top = 10.dp),
                        )
                    }
                    Column(modifier = Modifier.padding(horizontal = 12.dp)) {
                        // カレンダー本体(bg_r16_white_line_border・内側 11/11/11/9・上 12)
                        Surface(
                            shape = RoundedCornerShape(16.dp),
                            color = KamattaColors.White,
                            border = BorderStroke(1.dp, KamattaColors.Border),
                            modifier = Modifier.fillMaxWidth().padding(top = 12.dp),
                        ) {
                            Column(modifier = Modifier.padding(start = 11.dp, top = 11.dp, end = 11.dp, bottom = 9.dp)) {
                                periodHeader()
                                MonthCalendarGrid(
                                    year = state.displayYear,
                                    month = state.displayMonth,
                                    today = today,
                                    selectedDate = state.selectedDate,
                                    categoryCodesForDate = { state.categoryCodesForDate(it) },
                                    onSelectDate = onSelectDate,
                                )
                            }
                        }

                        StatusMessages(state = state, onRetry = { scope.launch { presenter.load() } }, modifier = Modifier.padding(top = 10.dp))

                        // sd11-32: 選択日の見出し + 予定一覧(上 14・左右 4。一覧のカードは上 8)
                        val dayEntries = state.entriesForDate(state.selectedDate)
                        Row(
                            modifier = Modifier.fillMaxWidth().padding(start = 4.dp, top = 14.dp, end = 4.dp),
                            verticalAlignment = Alignment.Bottom,
                        ) {
                            Text(
                                text = daySectionTitle(state.selectedDate, today),
                                fontSize = KamattaTextSize.T15,
                                fontWeight = FontWeight.Bold,
                                color = KamattaColors.TextPrimary,
                            )
                            Spacer(Modifier.width(8.dp))
                            Text(
                                text = daySectionCount(
                                    dayEntries.size,
                                    if (state.mode == CalendarMode.PERSONAL) state.selectedCategory else null,
                                ),
                                fontSize = KamattaTextSize.T12,
                                color = KamattaColors.TextSecondary,
                            )
                        }
                        Spacer(Modifier.height(8.dp))
                        if (dayEntries.isEmpty()) {
                            if (!state.isLoading) EmptyStateBox("この日の予定はありません")
                        } else {
                            DayEntryListCard(
                                entries = dayEntries,
                                expandedScheduleId = state.expandedScheduleId,
                                isDeleting = state.isDeleting,
                                onTapSchedule = { id -> presenter.toggleScheduleDetail(id) },
                                onTapEvent = { ev -> presenter.onEventTapped(ev, onOpenEventDetail) },
                                onEdit = onEditSchedule,
                                onRequestDelete = { deleteTarget = it },
                            )
                        }
                    }
                }
            }

            // 予定を追加する丸いボタン(fragment_calendar.xml btn46)。週表示の詳細を出している間は隠す
            val sheetEntry = if (isWeek) state.expandedSchedule() else null
            if (sheetEntry == null) {
                KamattaFab(
                    onClick = { onAddSchedule(state.selectedDate.toIsoDate()) },
                    contentDescription = "予定を追加",
                    modifier = Modifier.align(Alignment.BottomEnd),
                )
            }

            // 週表示の詳細を出している間は、端末の戻るで詳細だけを閉じる
            SystemBackHandler(enabled = sheetEntry != null) {
                sheetEntry?.let { presenter.toggleScheduleDetail(it.item.scheduleId) }
            }

            // sd11-38: 週表示では、選んだ自分の予定の詳細を下から重ねる(fragment_calendar_week_detail.xml)
            WeekDetailSheetHost(
                entry = sheetEntry,
                isDeleting = state.isDeleting,
                onClose = { id -> presenter.toggleScheduleDetail(id) },
                onEdit = onEditSchedule,
                onRequestDelete = { deleteTarget = it },
                modifier = Modifier.align(Alignment.BottomCenter),
            )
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

/** 週表示の詳細のシートを下から出し入れする(スコープの無い AnimatedVisibility を使うため別の関数にした)。 */
@Composable
private fun WeekDetailSheetHost(
    entry: CalendarDayEntry.Schedule?,
    isDeleting: Boolean,
    onClose: (Long) -> Unit,
    onEdit: (Long) -> Unit,
    onRequestDelete: (UserScheduleItemDto) -> Unit,
    modifier: Modifier = Modifier,
) {
    AnimatedVisibility(
        visible = entry != null,
        enter = slideInVertically(initialOffsetY = { it }),
        exit = slideOutVertically(targetOffsetY = { it }),
        modifier = modifier,
    ) {
        entry?.let { e ->
            WeekScheduleDetailSheet(
                item = e.item,
                isDeleting = isDeleting,
                onClose = { onClose(e.item.scheduleId) },
                onEdit = { onEdit(e.item.scheduleId) },
                onRequestDelete = { onRequestDelete(e.item) },
            )
        }
    }
}

/** 読み込み中・エラー(再読み込み)。 */
@Composable
private fun StatusMessages(state: CalendarUiState, onRetry: () -> Unit, modifier: Modifier = Modifier) {
    if (state.isLoading) {
        LoadingBox(modifier = modifier.fillMaxWidth().height(48.dp))
    }
    state.errorMessage?.let { msg ->
        ErrorBanner(msg, onRetry = onRetry, modifier = modifier)
    }
}

/** 月 / 週 の切り替え(fragment_calendar.xml btn4・btn5)。 */
@Composable
private fun ViewTypeSegment(
    selected: CalendarViewType,
    onSelect: (CalendarViewType) -> Unit,
    modifier: Modifier = Modifier,
) {
    val types = CalendarViewType.entries
    InsetSegmentedTabs(
        labels = types.map { it.label },
        selectedIndex = types.indexOf(selected),
        onSelect = { index -> onSelect(types[index]) },
        modifier = modifier,
    )
}

/** カテゴリの絞り込み(fragment_calendar.xml btn6〜12。横に流れる行・左右 12・間 8)。 */
@Composable
private fun CategoryFilterRow(
    selectedCategory: Int?,
    onSelectCategory: (Int?) -> Unit,
    modifier: Modifier = Modifier,
) {
    Row(
        modifier = modifier
            .fillMaxWidth()
            .horizontalScroll(rememberScrollState())
            .padding(horizontal = 12.dp, vertical = 2.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        ScheduleCategoryChip(
            label = "すべて",
            selected = selectedCategory == null,
            selectedColor = KamattaColors.TextPrimary,
            dotColor = null,
            onClick = { onSelectCategory(null) },
        )
        ScheduleCategoryOption.entries.forEach { opt ->
            val color = scheduleCategoryColor(opt.code)
            ScheduleCategoryChip(
                label = opt.label,
                selected = selectedCategory == opt.code,
                selectedColor = color,
                dotColor = color,
                onClick = { onSelectCategory(opt.code) },
            )
        }
    }
}

/** 期間の題名と「今日」・前後の矢印(月: 17sp、週: 16sp。年は小さく text_secondary)。 */
@Composable
private fun CalendarPeriodHeader(
    state: CalendarUiState,
    onToday: () -> Unit,
    onPrevious: () -> Unit,
    onNext: () -> Unit,
) {
    val isMonth = state.viewType == CalendarViewType.MONTH
    val title = if (isMonth) {
        monthPeriodTitle(state.displayYear, state.displayMonth)
    } else {
        weekPeriodTitle(state.selectedDate.startOfWeekSunday())
    }
    val fontSize: TextUnit = if (isMonth) KamattaTextSize.T17 else KamattaTextSize.T16
    Row(
        modifier = Modifier.fillMaxWidth().padding(start = 2.dp, end = 2.dp, bottom = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text = buildAnnotatedString {
                // <small> は 0.8 倍
                withStyle(SpanStyle(color = KamattaColors.TextSecondary, fontSize = fontSize * 0.8f)) { append(title.year) }
                append(" ")
                append(title.rest)
            },
            fontSize = fontSize,
            fontWeight = FontWeight.Bold,
            color = KamattaColors.TextPrimary,
            maxLines = 1,
            modifier = Modifier.weight(1f).padding(start = 6.dp),
        )
        // 「今日」(bg_r16_white_line_border・高さ 32・左右 13・12sp 太字)
        Box(
            modifier = Modifier
                .padding(start = 4.dp, end = 2.dp)
                .heightIn(min = 32.dp)
                .clip(RoundedCornerShape(16.dp))
                .background(KamattaColors.White)
                .border(1.dp, KamattaColors.Border, RoundedCornerShape(16.dp))
                .clickable(role = Role.Button, onClick = onToday)
                .padding(horizontal = 13.dp),
            contentAlignment = Alignment.Center,
        ) {
            Text("今日", fontSize = KamattaTextSize.T12, fontWeight = FontWeight.Bold, color = KamattaColors.C000000)
        }
        val unit = if (isMonth) "月" else "週"
        PeriodArrowButton(Res.drawable.ic_back_20, "前の$unit", onPrevious)
        PeriodArrowButton(Res.drawable.ic_chevron_right_20, "次の$unit", onNext)
    }
}

/** 前・次の期間へ動かす 40×40 の矢印(ic_back_20 / ic_chevron_right_20・左 4)。 */
@Composable
private fun PeriodArrowButton(icon: DrawableResource, contentDescription: String, onClick: () -> Unit) {
    Box(
        modifier = Modifier
            .padding(start = 4.dp)
            .size(40.dp)
            .clip(RoundedCornerShape(10.dp))
            .clickable(role = Role.Button, onClick = onClick)
            .semantics { this.contentDescription = contentDescription },
        contentAlignment = Alignment.Center,
    ) {
        KamattaIcon(icon, null, 20.dp, KamattaColors.TextPrimary)
    }
}

/** 曜日の色(日 error・土 saturday_blue・ほか [weekday])。 */
private fun dayOfWeekColor(dow: Int, weekday: Color): Color = when (dow) {
    0 -> KamattaColors.Error
    6 -> KamattaColors.SaturdayBlue
    else -> weekday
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
    // 曜日の見出し(11sp・上下 4)
    Row(modifier = Modifier.fillMaxWidth()) {
        listOf("日", "月", "火", "水", "木", "金", "土").forEachIndexed { idx, label ->
            Text(
                text = label,
                fontSize = KamattaTextSize.T11,
                color = dayOfWeekColor(idx, KamattaColors.TextSecondary),
                textAlign = TextAlign.Center,
                modifier = Modifier.weight(1f).padding(vertical = 4.dp),
            )
        }
    }

    val firstDay = JstDate(year, month, 1)
    val leadingBlanks = firstDay.dayOfWeek()
    val daysCount = JstDate.daysInMonth(year, month)
    val weeks = (leadingBlanks + daysCount + 6) / 7

    for (week in 0 until weeks) {
        Row(modifier = Modifier.fillMaxWidth().padding(top = if (week == 0) 0.dp else 2.dp)) {
            for (dow in 0 until 7) {
                val dayNum = week * 7 + dow - leadingBlanks + 1
                if (dayNum in 1..daysCount) {
                    val date = JstDate(year, month, dayNum)
                    CalendarDayCell(
                        date = date,
                        isToday = date == today,
                        isSelected = date == selectedDate,
                        categoryDots = categoryCodesForDate(date),
                        onClick = { onSelectDate(date) },
                        modifier = Modifier.weight(1f),
                    )
                } else {
                    Spacer(modifier = Modifier.weight(1f).height(39.dp))
                }
            }
        }
    }
}

/** 月表示の 1 日(30dp の丸に 14sp の日付 + 3dp 下に 6dp のカテゴリの丸を 3dp 間隔で最大 4 つ)。 */
@Composable
private fun CalendarDayCell(
    date: JstDate,
    isToday: Boolean,
    isSelected: Boolean,
    categoryDots: List<Int>,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val circleBg = when {
        isSelected -> KamattaColors.TextPrimary
        isToday -> KamattaColors.PrimaryContainer
        else -> Color.Transparent
    }
    val textColor = when {
        isSelected -> KamattaColors.White
        isToday -> KamattaColors.OnPrimaryContainer
        else -> dayOfWeekColor(date.dayOfWeek(), KamattaColors.TextPrimary)
    }
    Column(
        modifier = modifier
            .clip(RoundedCornerShape(8.dp))
            .clickable(role = Role.Button, onClick = onClick)
            .semantics { contentDescription = "${date.day}日" },
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Box(
            modifier = Modifier.size(30.dp).clip(CircleShape).background(circleBg),
            contentAlignment = Alignment.Center,
        ) {
            Text(
                text = date.day.toString(),
                fontSize = KamattaTextSize.T14,
                fontWeight = if (isSelected || isToday) FontWeight.Bold else FontWeight.Normal,
                color = textColor,
            )
        }
        Row(
            modifier = Modifier.padding(top = 3.dp).height(6.dp),
            horizontalArrangement = Arrangement.spacedBy(3.dp),
        ) {
            categoryDots.take(4).forEach { catCode ->
                Box(modifier = Modifier.size(6.dp).clip(CircleShape).background(scheduleCategoryColor(catCode)))
            }
        }
    }
}

/**
 * 選んだ日の予定一覧(fragment_calendar.xml: 1 枚のカード bg_r16_white_line_border の中に行を並べ、行の下に divider の線。最後の行は線なし)。
 * 自分の予定を押すと、その行を primary_container の地にして下に詳細を出す(fragment_calendar_detail.xml。sd11-37)。
 */
@Composable
private fun DayEntryListCard(
    entries: List<CalendarDayEntry>,
    expandedScheduleId: Long?,
    isDeleting: Boolean,
    onTapSchedule: (Long) -> Unit,
    onTapEvent: (CalendarEventItemDto) -> Unit,
    onEdit: (Long) -> Unit,
    onRequestDelete: (UserScheduleItemDto) -> Unit,
) {
    // 詳細を開いている間は、どの行にも右端に開閉の印(ic_chevron_down_18)を出す(fragment_calendar_detail.xml)
    val anyExpanded = expandedScheduleId != null && entries.any {
        it is CalendarDayEntry.Schedule && it.item.scheduleId == expandedScheduleId
    }
    KamattaCard {
        entries.forEachIndexed { index, entry ->
            val isLast = index == entries.lastIndex
            val expanded = entry is CalendarDayEntry.Schedule && entry.item.scheduleId == expandedScheduleId
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .then(if (expanded) Modifier.background(KamattaColors.PrimaryContainer) else Modifier)
                    .then(if (!isLast || expanded) Modifier.bottomBorder(KamattaColors.Divider) else Modifier),
            ) {
                DayEntryRow(
                    entry = entry,
                    expanded = expanded,
                    showChevron = anyExpanded,
                    onTap = {
                        when (entry) {
                            is CalendarDayEntry.Schedule -> onTapSchedule(entry.item.scheduleId)
                            is CalendarDayEntry.Event -> onTapEvent(entry.item)
                        }
                    },
                )
                if (expanded && entry is CalendarDayEntry.Schedule) {
                    InlineScheduleDetail(
                        item = entry.item,
                        isDeleting = isDeleting,
                        onEdit = { onEdit(entry.item.scheduleId) },
                        onRequestDelete = { onRequestDelete(entry.item) },
                    )
                }
            }
        }
    }
}

/** 予定の 1 行(左右 14・上 12・下 13: 時刻の列 44 → カテゴリの線 4×38 → 題名と場所 → カテゴリの札)。中止のイベントは薄く・取り消し線・「中止」。 */
@Composable
private fun DayEntryRow(
    entry: CalendarDayEntry,
    expanded: Boolean,
    showChevron: Boolean,
    onTap: () -> Unit,
) {
    val canceled = entry.isCanceledEvent()
    val colors = scheduleCategoryColors(entry.categoryCode)
    val (time, subTime) = dayEntryTimeLabels(entry)
    val title = when (entry) {
        is CalendarDayEntry.Schedule -> entry.item.title
        is CalendarDayEntry.Event -> entry.item.eventTitle
    }
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(role = Role.Button, onClick = onTap)
            .padding(start = 14.dp, top = 12.dp, end = 14.dp, bottom = 13.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(modifier = Modifier.width(44.dp)) {
            Text(
                text = time,
                fontSize = KamattaTextSize.T14,
                fontWeight = FontWeight.Bold,
                color = if (canceled) KamattaColors.TextHint else KamattaColors.TextPrimary,
                maxLines = 1,
            )
            subTime?.let {
                Text(
                    text = it,
                    fontSize = KamattaTextSize.T11,
                    color = KamattaColors.TextSecondary,
                    textAlign = TextAlign.Center,
                    maxLines = 1,
                    modifier = Modifier.fillMaxWidth(),
                )
            }
        }
        Box(
            modifier = Modifier
                .padding(start = 12.dp)
                .width(4.dp)
                .height(38.dp)
                .alpha(if (canceled) 0.35f else 1f)
                .clip(RoundedCornerShape(2.dp))
                .background(colors.main),
        )
        Column(modifier = Modifier.weight(1f).padding(start = 12.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    text = title,
                    fontSize = KamattaTextSize.T14,
                    fontWeight = FontWeight.Bold,
                    color = if (canceled) KamattaColors.TextSecondary else KamattaColors.TextPrimary,
                    textDecoration = if (canceled) TextDecoration.LineThrough else TextDecoration.None,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f, fill = false),
                )
                if (canceled) {
                    // 「中止」(bg_r8_error・10sp 太字・白・左右 7)
                    Text(
                        text = "中止",
                        fontSize = KamattaTextSize.T10,
                        fontWeight = FontWeight.Bold,
                        color = KamattaColors.White,
                        modifier = Modifier
                            .padding(start = 6.dp)
                            .clip(RoundedCornerShape(8.dp))
                            .background(KamattaColors.Error)
                            .padding(horizontal = 7.dp, vertical = 1.dp),
                    )
                }
            }
            Text(
                text = dayEntrySubtitle(entry),
                fontSize = KamattaTextSize.T12,
                color = KamattaColors.TextSecondary,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
        StatusBadge(
            label = dayEntryCategoryLabel(entry),
            background = colors.container,
            foreground = colors.onContainer,
            modifier = Modifier.padding(start = 12.dp),
        )
        if (showChevron) {
            KamattaIcon(
                icon = Res.drawable.ic_chevron_down_18,
                contentDescription = null,
                size = 18.dp,
                tint = if (expanded) KamattaColors.OnPrimaryContainer else KamattaColors.TextHint,
                modifier = Modifier.padding(start = 12.dp),
            )
        }
    }
}

/** 押した予定の下の詳細(fragment_calendar_detail.xml: 白・c_f5d77a の線・角丸 12・左右下 10・内側 15/13。日時・場所・メモ 13sp、編集・削除は高さ 44・角丸 10・13sp)。 */
@Composable
private fun InlineScheduleDetail(
    item: UserScheduleItemDto,
    isDeleting: Boolean,
    onEdit: () -> Unit,
    onRequestDelete: () -> Unit,
) {
    val shape = RoundedCornerShape(12.dp)
    Column(
        modifier = Modifier
            .padding(start = 10.dp, end = 10.dp, bottom = 10.dp)
            .fillMaxWidth()
            .clip(shape)
            .background(KamattaColors.White)
            .border(1.dp, KamattaColors.CF5D77A, shape)
            .padding(horizontal = 15.dp, vertical = 13.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        ScheduleDetailRows(item = item, valueSize = KamattaTextSize.T13, labelGap = 10.dp, memoLineHeight = 19.5.sp)
        ScheduleActionButtons(
            isDeleting = isDeleting,
            onEdit = onEdit,
            onRequestDelete = onRequestDelete,
            height = 44.dp,
            corner = 10.dp,
            fontSize = KamattaTextSize.T13,
            modifier = Modifier.padding(top = 2.dp),
        )
    }
}

/** 詳細の行(日時・場所・メモ。見出し 40dp 幅・12sp text_secondary)。 */
@Composable
private fun ScheduleDetailRows(item: UserScheduleItemDto, valueSize: TextUnit, labelGap: Dp, memoLineHeight: TextUnit) {
    DetailRow("日時", formatJstScheduleRange(item.startsAt, item.endsAt, item.allDay), valueSize, labelGap)
    item.place?.takeIf { it.isNotBlank() }?.let { DetailRow("場所", it, valueSize, labelGap) }
    item.memo?.takeIf { it.isNotBlank() }?.let { DetailRow("メモ", it, valueSize, labelGap, memoLineHeight) }
}

@Composable
private fun DetailRow(
    label: String,
    value: String,
    valueSize: TextUnit,
    labelGap: Dp,
    lineHeight: TextUnit = TextUnit.Unspecified,
) {
    Row(modifier = Modifier.fillMaxWidth()) {
        Text(
            text = label,
            fontSize = KamattaTextSize.T12,
            color = KamattaColors.TextSecondary,
            modifier = Modifier.width(40.dp).padding(top = 1.dp),
        )
        Text(
            text = value,
            fontSize = valueSize,
            color = KamattaColors.TextPrimary,
            lineHeight = lineHeight,
            modifier = Modifier.weight(1f).padding(start = labelGap),
        )
    }
}

/** 予定の「編集」(primary・ic_edit 16)と「削除」(白地・border の線・ic_delete_16・error_dark)を横に並べる。 */
@Composable
private fun ScheduleActionButtons(
    isDeleting: Boolean,
    onEdit: () -> Unit,
    onRequestDelete: () -> Unit,
    height: Dp,
    corner: Dp,
    fontSize: TextUnit,
    modifier: Modifier = Modifier,
) {
    val shape = RoundedCornerShape(corner)
    Row(modifier = modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        Row(
            modifier = Modifier
                .weight(1f)
                .heightIn(min = height)
                .clip(shape)
                .background(if (isDeleting) KamattaColors.Border else KamattaColors.Primary)
                .clickable(enabled = !isDeleting, role = Role.Button, onClick = onEdit),
            horizontalArrangement = Arrangement.Center,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            val color = if (isDeleting) KamattaColors.TextSecondary else KamattaColors.TextPrimary
            KamattaIcon(Res.drawable.ic_edit, null, 16.dp, color)
            Spacer(modifier = Modifier.width(6.dp))
            Text("編集", fontSize = fontSize, fontWeight = FontWeight.Bold, color = color)
        }
        Row(
            modifier = Modifier
                .weight(1f)
                .heightIn(min = height)
                .clip(shape)
                .background(KamattaColors.White)
                .border(1.dp, KamattaColors.Border, shape)
                .clickable(enabled = !isDeleting, role = Role.Button, onClick = onRequestDelete)
                .padding(horizontal = 7.dp, vertical = 2.dp),
            horizontalArrangement = Arrangement.Center,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            val color = if (isDeleting) KamattaColors.TextHint else KamattaColors.ErrorDark
            KamattaIcon(Res.drawable.ic_delete_16, null, 16.dp, color)
            Spacer(modifier = Modifier.width(6.dp))
            Text("削除", fontSize = fontSize, fontWeight = FontWeight.Bold, color = color)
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
        // 曜日と日付の見出し(押すとその日を選ぶ: sd11-31。高さ 52・下 7・下に border の線)
        Row(modifier = Modifier.fillMaxWidth().bottomBorder(KamattaColors.Border).padding(bottom = 7.dp)) {
            Spacer(modifier = Modifier.width(WEEK_TIME_COLUMN_WIDTH))
            layout.days.forEach { date ->
                val dow = date.dayOfWeek()
                val isSelected = date == selectedDate
                val isToday = date == today
                Column(
                    modifier = Modifier
                        .weight(1f)
                        .heightIn(min = 52.dp)
                        .clip(RoundedCornerShape(8.dp))
                        .clickable(role = Role.Button) { onSelectDate(date) }
                        .semantics { contentDescription = "${date.month}月${date.day}日" }
                        .padding(vertical = 2.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    Text(
                        text = date.dayOfWeekLabel(),
                        fontSize = KamattaTextSize.T11,
                        fontWeight = if (isSelected) FontWeight.Bold else FontWeight.Normal,
                        color = if (isSelected) KamattaColors.TextPrimary else dayOfWeekColor(dow, KamattaColors.TextSecondary),
                    )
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
                            fontSize = KamattaTextSize.T14,
                            fontWeight = if (isSelected || isToday) FontWeight.Bold else FontWeight.Normal,
                            color = when {
                                isSelected -> KamattaColors.White
                                isToday -> KamattaColors.OnPrimaryContainer
                                else -> dayOfWeekColor(dow, KamattaColors.C000000)
                            },
                        )
                    }
                }
            }
        }

        // 終日の行(高さ 36 以上・上下 4・札は高さ 28・角丸 6・10sp 太字)
        Row(
            modifier = Modifier.fillMaxWidth().heightIn(min = 36.dp).bottomBorder(KamattaColors.Border),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = "終日",
                fontSize = KamattaTextSize.T10,
                color = KamattaColors.TextSecondary,
                textAlign = TextAlign.Center,
                modifier = Modifier.width(WEEK_TIME_COLUMN_WIDTH),
            )
            layout.allDayEntries.forEach { entries ->
                Column(
                    modifier = Modifier.weight(1f).padding(end = 2.dp).padding(vertical = 4.dp),
                    verticalArrangement = Arrangement.spacedBy(2.dp),
                ) {
                    entries.forEach { entry ->
                        AllDayEntryChip(
                            entry = entry,
                            isSelected = entry is CalendarDayEntry.Schedule && entry.item.scheduleId == expandedScheduleId,
                            onTap = { tapEntry(entry, onTapSchedule, onTapEvent) },
                        )
                    }
                    if (entries.isEmpty()) Spacer(modifier = Modifier.height(28.dp))
                }
            }
        }

        // 時刻の列(8:00〜22:00)。ここだけを縦に動かす。下 80 は FAB と詳細のシートの分
        val totalHeight = WEEK_HOUR_HEIGHT * (WEEK_TIMELINE_END_HOUR - WEEK_TIMELINE_START_HOUR)
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .weight(1f)
                .verticalScroll(scrollState),
        ) {
            Row(modifier = Modifier.fillMaxWidth().padding(top = 8.dp, bottom = 80.dp).height(totalHeight)) {
                Box(modifier = Modifier.width(WEEK_TIME_COLUMN_WIDTH).fillMaxHeight()) {
                    for (hour in WEEK_TIMELINE_START_HOUR..WEEK_TIMELINE_END_HOUR) {
                        Text(
                            text = "$hour:00",
                            fontSize = KamattaTextSize.T10,
                            color = KamattaColors.TextSecondary,
                            textAlign = TextAlign.End,
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(end = 6.dp)
                                .offset(y = WEEK_HOUR_HEIGHT * (hour - WEEK_TIMELINE_START_HOUR) - 6.dp),
                        )
                    }
                }
                layout.days.forEachIndexed { dayIndex, date ->
                    // 日の列(白地・左に divider の線。今日は primary_container の 50%: bg_primary_container_a80_edge_l)
                    BoxWithConstraints(
                        modifier = Modifier
                            .weight(1f)
                            .fillMaxHeight()
                            .background(if (date == today) KamattaColors.PrimaryContainerA80 else KamattaColors.White),
                    ) {
                        val columnWidth = maxWidth
                        // 1 時間ごとの薄い罫線(XML には無いが、時刻を読みやすくするため divider の色で残す)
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
                            val laneWidth = (columnWidth - 1.dp) / block.laneCount
                            WeekEntryBlock(
                                entry = block.entry,
                                isSelected = block.entry is CalendarDayEntry.Schedule &&
                                    block.entry.item.scheduleId == expandedScheduleId,
                                onTap = { tapEntry(block.entry, onTapSchedule, onTapEvent) },
                                modifier = Modifier
                                    .offset(
                                        x = 1.dp + laneWidth * block.lane,
                                        y = WEEK_HOUR_HEIGHT * block.startMinute / 60,
                                    )
                                    .width(laneWidth)
                                    .height(WEEK_HOUR_HEIGHT * (block.endMinute - block.startMinute) / 60),
                            )
                        }
                        // 今の時刻の線(今日の列だけ。2dp・c_d93a26)
                        if (date == today) {
                            val nowMinute = nowJstMinuteOfDay() - WEEK_TIMELINE_START_HOUR * 60
                            if (nowMinute in 0..(WEEK_TIMELINE_TOTAL_MINUTES)) {
                                Box(
                                    modifier = Modifier
                                        .offset(y = WEEK_HOUR_HEIGHT * nowMinute / 60)
                                        .fillMaxWidth()
                                        .height(2.dp)
                                        .background(KamattaColors.CD93A26),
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

private fun weekEntryTitle(entry: CalendarDayEntry): String = when (entry) {
    is CalendarDayEntry.Schedule -> entry.item.title
    is CalendarDayEntry.Event -> if (entry.isCanceledEvent()) "中止 ${entry.item.eventTitle}" else entry.item.eventTitle
}

/** 終日の札(bg_r6_*: 高さ 28 以上・角丸 6・左右 2・10sp 太字・行の高さ 12sp・中央)。 */
@Composable
private fun AllDayEntryChip(entry: CalendarDayEntry, isSelected: Boolean, onTap: () -> Unit) {
    val colors = weekBlockColors(entry)
    val shape = RoundedCornerShape(6.dp)
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = 28.dp)
            .clip(shape)
            .background(colors.container)
            .then(if (isSelected) Modifier.border(1.5.dp, colors.onContainer, shape) else Modifier)
            .clickable(role = Role.Button, onClick = onTap)
            .padding(horizontal = 2.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = weekEntryTitle(entry),
            fontSize = KamattaTextSize.T10,
            fontWeight = FontWeight.Bold,
            color = colors.onContainer,
            lineHeight = 12.sp,
            textAlign = TextAlign.Center,
            textDecoration = if (entry.isCanceledEvent()) TextDecoration.LineThrough else TextDecoration.None,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

/** 週表示の時刻の札(bg_*_edge_l: 角丸 6・左 3dp の線・内側 6/4/1/4・題名 10sp 太字 行の高さ 13sp・時刻 9sp の 85%)。 */
@Composable
private fun WeekEntryBlock(
    entry: CalendarDayEntry,
    isSelected: Boolean,
    onTap: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = weekBlockColors(entry)
    val shape = RoundedCornerShape(6.dp)
    Row(
        modifier = modifier
            .clip(shape)
            .background(colors.main)
            .then(if (isSelected) Modifier.border(1.5.dp, colors.onContainer, shape) else Modifier)
            .clickable(role = Role.Button, onClick = onTap),
    ) {
        Column(
            modifier = Modifier
                .padding(start = 3.dp)
                .fillMaxSize()
                .clip(RoundedCornerShape(topEnd = 6.dp, bottomEnd = 6.dp))
                .background(colors.container)
                .padding(start = 3.dp, top = 4.dp, end = 1.dp, bottom = 4.dp),
        ) {
            Text(
                text = weekEntryTitle(entry),
                fontSize = KamattaTextSize.T10,
                fontWeight = FontWeight.Bold,
                color = colors.onContainer,
                textDecoration = if (entry.isCanceledEvent()) TextDecoration.LineThrough else TextDecoration.None,
                maxLines = 3,
                overflow = TextOverflow.Ellipsis,
                lineHeight = 13.sp,
            )
            Text(
                text = formatJstTime(entry.startsAt),
                fontSize = KamattaTextSize.T9,
                color = colors.onContainer,
                maxLines = 1,
                modifier = Modifier.padding(top = 2.dp).alpha(0.85f),
            )
        }
    }
}

/**
 * sd11-38: 週表示で選んだ自分の予定の詳細(下から重ねる。fragment_calendar_week_detail.xml:
 * 白・上の角丸 20・影 8・内側 16/8/16/16・つまみ c_d5d9e3 の 40×5・題名 18sp・カテゴリの札・閉じる 44dp の丸、
 * 日時・場所・メモは background の角丸 12・14sp、編集・削除は高さ 48・角丸 12・14sp)。
 */
@Composable
private fun WeekScheduleDetailSheet(
    item: UserScheduleItemDto,
    isDeleting: Boolean,
    onClose: () -> Unit,
    onEdit: () -> Unit,
    onRequestDelete: () -> Unit,
) {
    val colors = scheduleCategoryColors(item.category)
    Surface(
        shape = RoundedCornerShape(topStart = 20.dp, topEnd = 20.dp),
        color = KamattaColors.White,
        shadowElevation = 8.dp,
        modifier = Modifier.fillMaxWidth(),
    ) {
        Column(modifier = Modifier.padding(start = 16.dp, top = 8.dp, end = 16.dp, bottom = 16.dp)) {
            Box(
                modifier = Modifier
                    .align(Alignment.CenterHorizontally)
                    .padding(bottom = 2.dp)
                    .size(width = 40.dp, height = 5.dp)
                    .clip(RoundedCornerShape(2.5.dp))
                    .background(KamattaColors.CD5D9E3),
            )
            Row(modifier = Modifier.fillMaxWidth().padding(top = 12.dp), verticalAlignment = Alignment.Top) {
                Box(
                    modifier = Modifier
                        .width(4.dp)
                        .height(49.dp)
                        .clip(RoundedCornerShape(2.dp))
                        .background(weekBlockColors(CalendarDayEntry.Schedule(item)).main),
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
                    StatusBadge(item.categoryLabel, colors.container, colors.onContainer)
                }
                Box(
                    modifier = Modifier
                        .padding(start = 10.dp)
                        .offset(x = 4.dp, y = (-2).dp)
                        .size(44.dp)
                        .clip(CircleShape)
                        .background(KamattaColors.Divider)
                        .clickable(role = Role.Button, onClick = onClose)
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
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                ScheduleDetailRows(item = item, valueSize = KamattaTextSize.T14, labelGap = 12.dp, memoLineHeight = 21.sp)
            }
            ScheduleActionButtons(
                isDeleting = isDeleting,
                onEdit = onEdit,
                onRequestDelete = onRequestDelete,
                height = 48.dp,
                corner = 12.dp,
                fontSize = KamattaTextSize.T14,
                modifier = Modifier.padding(top = 12.dp),
            )
        }
    }
}
