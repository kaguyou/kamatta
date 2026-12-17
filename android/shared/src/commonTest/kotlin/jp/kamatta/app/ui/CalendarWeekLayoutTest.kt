package jp.kamatta.app.ui

import jp.kamatta.app.data.AllCalendarResponse
import jp.kamatta.app.data.CalendarApi
import jp.kamatta.app.data.CalendarEventItemDto
import jp.kamatta.app.data.DeleteScheduleOutcomeDto
import jp.kamatta.app.data.PersonalCalendarResponse
import jp.kamatta.app.data.ScheduleCategoryOption
import jp.kamatta.app.data.UpsertScheduleRequest
import jp.kamatta.app.data.UserScheduleItemDto
import jp.kamatta.app.platform.TokenStorage
import jp.kamatta.app.util.JstDate
import kotlinx.coroutines.test.runTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

// sd11-20・38: 週表示(8:00〜22:00 の時刻の列)の並べ方と、詳細を下から出すときの列の動かし方
class CalendarWeekLayoutTest {
    // 2026-12-17(木)。週は 12/13(日)〜12/19(土)
    private val today = JstDate(2026, 12, 17)

    private fun schedule(
        id: Long,
        startsAt: String,
        endsAt: String,
        category: Int = 1,
        allDay: Boolean = false,
    ) = UserScheduleItemDto(
        scheduleId = id,
        userId = 10,
        title = "予定$id",
        category = category,
        categoryLabel = ScheduleCategoryOption.fromCode(category).label,
        startsAt = startsAt,
        endsAt = endsAt,
        allDay = allDay,
        place = null,
        memo = null,
    )

    private fun event(id: Long, startsAt: String, endsAt: String, eventStatus: Int = 1) = CalendarEventItemDto(
        eventId = id,
        eventTitle = "イベント$id",
        organizerId = 99,
        organizerDisplayName = "主催者",
        startsAt = startsAt,
        endsAt = endsAt,
        venueType = 3,
        facilityId = null,
        place = "オンライン",
        eventStatus = eventStatus,
        cancelReason = if (eventStatus == 2) "雨天" else null,
        isParticipating = true,
        isMine = false,
    )

    private fun weekState(
        schedules: List<UserScheduleItemDto> = emptyList(),
        events: List<CalendarEventItemDto> = emptyList(),
        selectedCategory: Int? = null,
        expandedScheduleId: Long? = null,
        viewType: CalendarViewType = CalendarViewType.WEEK,
    ) = CalendarUiState(
        viewType = viewType,
        displayYear = 2026,
        displayMonth = 12,
        selectedDate = today,
        selectedCategory = selectedCategory,
        schedules = schedules,
        events = events,
        expandedScheduleId = expandedScheduleId,
    )

    private fun WeekTimelineLayout.blocksOf(id: Long) = blocks.filter {
        val e = it.entry
        e is CalendarDayEntry.Schedule && e.item.scheduleId == id
    }

    @Test
    fun 週表示は日曜から土曜の7日で予定を開始時刻と長さで時刻の列に置く() {
        // 12/16(水) 10:40〜12:10 JST
        val s = schedule(1, "2026-12-16T01:40:00Z", "2026-12-16T03:10:00Z")
        val layout = weekState(schedules = listOf(s)).weekTimelineLayout()

        assertEquals(JstDate(2026, 12, 13), layout.days.first())
        assertEquals(JstDate(2026, 12, 19), layout.days.last())
        val b = layout.blocksOf(1).single()
        assertEquals(3, b.dayIndex)
        assertEquals(160, b.startMinute) // 10:40 は 8:00 から 160 分
        assertEquals(250, b.endMinute)
        assertEquals(0, b.lane)
        assertEquals(1, b.laneCount)
        assertTrue(layout.allDayEntries.all { it.isEmpty() })
    }

    @Test
    fun 終日の予定は終日の行に入り時刻の列には置かない() {
        // 12/18(金) の終日(00:00 JST で持つ)
        val s = schedule(2, "2026-12-17T15:00:00Z", "2026-12-17T15:00:00Z", allDay = true)
        val layout = weekState(schedules = listOf(s)).weekTimelineLayout()
        assertTrue(layout.blocks.isEmpty())
        assertEquals(1, layout.allDayEntries[5].size)
        assertTrue(layout.allDayEntries.filterIndexed { i, _ -> i != 5 }.all { it.isEmpty() })
    }

    @Test
    fun 時間が重なる予定は横に並べ重ならない予定は1列のままにする() {
        // 12/17(木): 10:00〜12:00 と 11:00〜13:00 が重なる。14:00〜15:00 は重ならない
        val a = schedule(1, "2026-12-17T01:00:00Z", "2026-12-17T03:00:00Z")
        val b = schedule(2, "2026-12-17T02:00:00Z", "2026-12-17T04:00:00Z")
        val c = schedule(3, "2026-12-17T05:00:00Z", "2026-12-17T06:00:00Z")
        val layout = weekState(schedules = listOf(a, b, c)).weekTimelineLayout()

        val ba = layout.blocksOf(1).single()
        val bb = layout.blocksOf(2).single()
        val bc = layout.blocksOf(3).single()
        assertEquals(listOf(0, 1), listOf(ba.lane, bb.lane))
        assertEquals(2, ba.laneCount)
        assertEquals(2, bb.laneCount)
        assertEquals(0, bc.lane)
        assertEquals(1, bc.laneCount)
    }

    @Test
    fun 列の外の予定と日をまたぐ予定は列の端に寄せて押せる長さを残す() {
        // 12/15(火) 23:00〜23:30: 22:00 より後だけ → 列の一番下に 30 分ぶん
        val late = schedule(1, "2026-12-15T14:00:00Z", "2026-12-15T14:30:00Z")
        // 12/16(水) 20:00 〜 12/17(木) 10:00: 水は 20:00〜22:00、木は 8:00〜10:00
        val overnight = schedule(2, "2026-12-16T11:00:00Z", "2026-12-17T01:00:00Z")
        val layout = weekState(schedules = listOf(late, overnight)).weekTimelineLayout()

        val bl = layout.blocksOf(1).single()
        assertEquals(2, bl.dayIndex)
        assertEquals(WEEK_TIMELINE_TOTAL_MINUTES - WEEK_TIMELINE_MIN_BLOCK_MINUTES, bl.startMinute)
        assertEquals(WEEK_TIMELINE_TOTAL_MINUTES, bl.endMinute)
        assertTrue(bl.outsideAfter)

        val parts = layout.blocksOf(2).sortedBy { it.dayIndex }
        assertEquals(listOf(3, 4), parts.map { it.dayIndex })
        assertEquals(720 to WEEK_TIMELINE_TOTAL_MINUTES, parts[0].startMinute to parts[0].endMinute)
        assertTrue(parts[0].outsideAfter)
        assertEquals(0 to 120, parts[1].startMinute to parts[1].endMinute)
        assertTrue(parts[1].outsideBefore)
    }

    @Test
    fun 週表示もカテゴリの絞り込みを効かせ参加イベントはイベントに含める() {
        val cls = schedule(1, "2026-12-17T01:00:00Z", "2026-12-17T02:00:00Z", category = 1)
        val ev = event(200, "2026-12-17T05:00:00Z", "2026-12-17T06:00:00Z", eventStatus = 2)

        val onlyClass = weekState(schedules = listOf(cls), events = listOf(ev), selectedCategory = 1)
            .weekTimelineLayout()
        assertEquals(listOf(1L), onlyClass.blocks.map { (it.entry as CalendarDayEntry.Schedule).item.scheduleId })

        val onlyEvent = weekState(schedules = listOf(cls), events = listOf(ev), selectedCategory = 3)
            .weekTimelineLayout()
        val evBlock = onlyEvent.blocks.single()
        assertTrue(evBlock.entry is CalendarDayEntry.Event)
        assertEquals(2, (evBlock.entry as CalendarDayEntry.Event).item.eventStatus)
    }

    @Test
    fun sd11_38_週表示で自分の予定を選ぶと少し上まで列を動かす位置を返し月表示や週の外ではnull() {
        // 12/16(水) 14:00〜15:00 JST → 8:00 から 360 分。余白 30 分ぶん上を一番上に合わせる
        val s = schedule(1, "2026-12-16T05:00:00Z", "2026-12-16T06:00:00Z")
        // 12/17(木) 8:10〜9:00 JST → 上に余白を取れないので 0
        val early = schedule(2, "2026-12-16T23:10:00Z", "2026-12-17T00:00:00Z")
        // 翌週 12/21(月)
        val nextWeek = schedule(3, "2026-12-21T05:00:00Z", "2026-12-21T06:00:00Z")
        val all = listOf(s, early, nextWeek)

        assertEquals(330, weekState(schedules = all, expandedScheduleId = 1).weekDetailScrollMinute())
        assertEquals(0, weekState(schedules = all, expandedScheduleId = 2).weekDetailScrollMinute())
        assertNull(weekState(schedules = all, expandedScheduleId = 3).weekDetailScrollMinute())
        assertNull(weekState(schedules = all).weekDetailScrollMinute())
        assertNull(
            weekState(schedules = all, expandedScheduleId = 1, viewType = CalendarViewType.MONTH)
                .weekDetailScrollMinute(),
        )
        assertEquals(1L, weekState(schedules = all, expandedScheduleId = 1).expandedSchedule()?.item?.scheduleId)
    }

    @Test
    fun sd11_38_Presenterで週表示にして予定を押すと詳細が開き月表示に戻すと閉じる() = runTest {
        val s = schedule(1, "2026-12-16T05:00:00Z", "2026-12-16T06:00:00Z")
        val api = object : CalendarApi {
            override suspend fun getPersonalCalendar(token: String, from: String, to: String) =
                PersonalCalendarResponse(listOf(s), emptyList())
            override suspend fun getAllCalendar(token: String, from: String, to: String) =
                AllCalendarResponse(emptyList())
            override suspend fun getSchedule(token: String, scheduleId: Long) = s
            override suspend fun createSchedule(token: String, request: UpsertScheduleRequest) = s
            override suspend fun updateSchedule(token: String, scheduleId: Long, request: UpsertScheduleRequest) = s
            override suspend fun deleteSchedule(token: String, scheduleId: Long) =
                DeleteScheduleOutcomeDto(scheduleId, true)
        }
        val storage = object : TokenStorage {
            override fun save(token: String) = Unit
            override fun load(): String? = "tok"
            override fun clear() = Unit
        }
        val presenter = CalendarPresenter(api, storage) { today }
        presenter.load()
        presenter.selectViewType(CalendarViewType.WEEK)
        presenter.toggleScheduleDetail(1L)
        assertEquals(1L, presenter.state.value.expandedSchedule()?.item?.scheduleId)
        assertEquals(330, presenter.state.value.weekDetailScrollMinute())

        // もう一度押す(閉じる)と詳細は消える
        presenter.toggleScheduleDetail(1L)
        assertNull(presenter.state.value.expandedSchedule())

        // 開いたまま月表示に戻すと閉じる
        presenter.toggleScheduleDetail(1L)
        presenter.selectViewType(CalendarViewType.MONTH)
        assertNull(presenter.state.value.expandedScheduleId)
        assertNull(presenter.state.value.weekDetailScrollMinute())
    }
}
