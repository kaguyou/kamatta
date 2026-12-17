package jp.kamatta.app.ui

// sd11 カレンダー画面の週表示(sd11-20・38)の並べ方。
// レイアウト: docs/references/android-layout/app/src/main/res/layout/fragment_calendar_week.xml(8:00〜22:00 の時刻の列)
import jp.kamatta.app.util.JstDate
import jp.kamatta.app.util.isoToEpochSeconds
import jp.kamatta.app.util.startEpochSecondsUtc

/** 週表示の時刻の列の始まり(8:00)。 */
const val WEEK_TIMELINE_START_HOUR = 8

/** 週表示の時刻の列の終わり(22:00)。 */
const val WEEK_TIMELINE_END_HOUR = 22

/** 時刻の列の長さ(分)。 */
const val WEEK_TIMELINE_TOTAL_MINUTES = (WEEK_TIMELINE_END_HOUR - WEEK_TIMELINE_START_HOUR) * 60

/** 短い予定・列の外の予定も押せるように、ブロックに確保する最短の長さ(分)。 */
const val WEEK_TIMELINE_MIN_BLOCK_MINUTES = 30

/** 詳細を下から出したとき、選んだ予定の上に空けておく余白(分)。 */
const val WEEK_DETAIL_SCROLL_MARGIN_MINUTES = 30

/**
 * 週表示の時刻の列に置く 1 つのブロック。
 * - [startMinute]・[endMinute] は 8:00 からの分(0〜[WEEK_TIMELINE_TOTAL_MINUTES])
 * - 同じ時間帯に重なる予定は横に並べる([lane] 番目 / [laneCount] 列)
 * - [outsideBefore]・[outsideAfter]: 8:00 より前・22:00 より後にはみ出している(列の端に寄せて置いた)
 */
data class WeekTimelineBlock(
    val dayIndex: Int,
    val entry: CalendarDayEntry,
    val startMinute: Int,
    val endMinute: Int,
    val lane: Int,
    val laneCount: Int,
    val outsideBefore: Boolean,
    val outsideAfter: Boolean,
)

/** 週表示(日〜土)の中身: 終日の行と、時刻の列のブロック。 */
data class WeekTimelineLayout(
    val days: List<JstDate>,
    val allDayEntries: List<List<CalendarDayEntry>>,
    val blocks: List<WeekTimelineBlock>,
)

/** 選択中の日を含む週(日〜土)を、絞り込み(カテゴリ・個人/全体)を効かせて並べる。 */
fun CalendarUiState.weekTimelineLayout(): WeekTimelineLayout {
    val sunday = selectedDate.startOfWeekSunday()
    val days = (0 until 7).map { sunday.plusDays(it) }
    val allDay = mutableListOf<List<CalendarDayEntry>>()
    val blocks = mutableListOf<WeekTimelineBlock>()
    days.forEachIndexed { dayIndex, day ->
        val entries = entriesForDate(day)
        allDay += entries.filter { it.allDay }
        val dayBlocks = entries.filterNot { it.allDay }.mapNotNull { placeOnDay(dayIndex, day, it) }
        blocks += assignLanes(dayBlocks)
    }
    return WeekTimelineLayout(days, allDay, blocks)
}

/**
 * sd11-38: 週表示で自分の予定を選んだとき、下から出す詳細に隠れないよう、時刻の列をどこまで動かすか(8:00 からの分)。
 * 選んだ予定のブロックの少し上を列の一番上に合わせる。週表示でないとき・選んでいないとき・この週に無いときは null。
 */
fun CalendarUiState.weekDetailScrollMinute(): Int? {
    if (viewType != CalendarViewType.WEEK) return null
    val id = expandedScheduleId ?: return null
    val block = weekTimelineLayout().blocks.firstOrNull {
        val e = it.entry
        e is CalendarDayEntry.Schedule && e.item.scheduleId == id
    } ?: return null
    return (block.startMinute - WEEK_DETAIL_SCROLL_MARGIN_MINUTES).coerceAtLeast(0)
}

/** 選んだ自分の予定(詳細を出す対象)。週表示の詳細シートで使う。 */
fun CalendarUiState.expandedSchedule(): CalendarDayEntry.Schedule? {
    val id = expandedScheduleId ?: return null
    return schedules.firstOrNull { it.scheduleId == id }?.let { CalendarDayEntry.Schedule(it) }
}

private fun placeOnDay(dayIndex: Int, day: JstDate, entry: CalendarDayEntry): WeekTimelineBlock? {
    val dayStart = day.startEpochSecondsUtc()
    val start = isoToEpochSeconds(entry.startsAt) ?: return null
    val end = isoToEpochSeconds(entry.endsAt) ?: return null
    // その日の 0:00 からの分(前日から続く・翌日へ続く予定は、その日の分だけにする)
    val startOfDayMin = ((start - dayStart) / 60).coerceIn(0L, 24L * 60).toInt()
    val endOfDayMin = ((end - dayStart) / 60).coerceIn(0L, 24L * 60).toInt()
    val windowStart = WEEK_TIMELINE_START_HOUR * 60
    val windowEnd = WEEK_TIMELINE_END_HOUR * 60
    val outsideBefore = startOfDayMin < windowStart
    val outsideAfter = endOfDayMin > windowEnd
    var top = startOfDayMin.coerceIn(windowStart, windowEnd) - windowStart
    var bottom = endOfDayMin.coerceIn(windowStart, windowEnd) - windowStart
    if (bottom - top < WEEK_TIMELINE_MIN_BLOCK_MINUTES) {
        // 短い予定と、列の外(8:00 より前・22:00 より後)だけにある予定は、押せる長さを確保して端に寄せる
        bottom = (top + WEEK_TIMELINE_MIN_BLOCK_MINUTES).coerceAtMost(WEEK_TIMELINE_TOTAL_MINUTES)
        top = (bottom - WEEK_TIMELINE_MIN_BLOCK_MINUTES).coerceAtLeast(0)
    }
    return WeekTimelineBlock(
        dayIndex = dayIndex,
        entry = entry,
        startMinute = top,
        endMinute = bottom,
        lane = 0,
        laneCount = 1,
        outsideBefore = outsideBefore,
        outsideAfter = outsideAfter,
    )
}

/** 1 日の中で時間が重なるブロックを横に並べる(重なりのかたまりごとに列の数を決める)。 */
private fun assignLanes(dayBlocks: List<WeekTimelineBlock>): List<WeekTimelineBlock> {
    val sorted = dayBlocks.sortedWith(compareBy<WeekTimelineBlock> { it.startMinute }.thenByDescending { it.endMinute })
    val result = mutableListOf<WeekTimelineBlock>()
    var cluster = mutableListOf<WeekTimelineBlock>()
    val laneEnds = mutableListOf<Int>()
    var clusterEnd = -1

    fun flush() {
        val count = laneEnds.size.coerceAtLeast(1)
        result += cluster.map { it.copy(laneCount = count) }
        cluster = mutableListOf()
        laneEnds.clear()
    }

    for (block in sorted) {
        if (cluster.isNotEmpty() && block.startMinute >= clusterEnd) flush()
        val lane = laneEnds.indexOfFirst { it <= block.startMinute }.let { if (it < 0) laneEnds.size else it }
        if (lane == laneEnds.size) laneEnds += block.endMinute else laneEnds[lane] = block.endMinute
        cluster += block.copy(lane = lane)
        clusterEnd = if (cluster.size == 1) block.endMinute else maxOf(clusterEnd, block.endMinute)
    }
    if (cluster.isNotEmpty()) flush()
    return result
}
