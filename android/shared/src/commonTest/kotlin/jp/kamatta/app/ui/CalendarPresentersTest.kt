package jp.kamatta.app.ui

import jp.kamatta.app.data.AllCalendarResponse
import jp.kamatta.app.data.ApiException
import jp.kamatta.app.data.CalendarApi
import jp.kamatta.app.data.CalendarEventItemDto
import jp.kamatta.app.data.DeleteScheduleOutcomeDto
import jp.kamatta.app.data.PersonalCalendarResponse
import jp.kamatta.app.data.ScheduleCategoryOption
import jp.kamatta.app.data.UpsertScheduleRequest
import jp.kamatta.app.data.UserScheduleItemDto
import jp.kamatta.app.platform.TokenStorage
import jp.kamatta.app.util.JstDate
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

private class FakeCalendarTokenStorage(private var token: String? = "tok-student") : TokenStorage {
    override fun save(token: String) {
        this.token = token
    }

    override fun load(): String? = token

    override fun clear() {
        token = null
    }
}

private class FakeCalendarApi : CalendarApi {
    var personalSchedules: MutableList<UserScheduleItemDto> = mutableListOf()
    var personalEvents: MutableList<CalendarEventItemDto> = mutableListOf()
    var allEvents: MutableList<CalendarEventItemDto> = mutableListOf()
    val recordedCalls = mutableListOf<String>()
    var failWith: Throwable? = null
    var nextId = 100L
    var lastUpsertRequest: UpsertScheduleRequest? = null

    /** 応答を返す前に止めるための口(古い期間の応答が後から届く場合のテスト用)。 */
    var beforePersonalReturn: (suspend () -> Unit)? = null

    override suspend fun getPersonalCalendar(
        token: String,
        from: String,
        to: String,
    ): PersonalCalendarResponse {
        recordedCalls.add("personal:$from..$to")
        failWith?.let { throw it }
        val snapshot = PersonalCalendarResponse(personalSchedules.toList(), personalEvents.toList())
        beforePersonalReturn?.let { hook ->
            beforePersonalReturn = null
            hook()
        }
        return snapshot
    }

    override suspend fun getAllCalendar(
        token: String,
        from: String,
        to: String,
    ): AllCalendarResponse {
        recordedCalls.add("all:$from..$to")
        failWith?.let { throw it }
        return AllCalendarResponse(allEvents.toList())
    }

    override suspend fun getSchedule(token: String, scheduleId: Long): UserScheduleItemDto {
        recordedCalls.add("get:$scheduleId")
        failWith?.let { throw it }
        return personalSchedules.firstOrNull { it.scheduleId == scheduleId }
            ?: throw ApiException(404, "見つからない")
    }

    override suspend fun createSchedule(
        token: String,
        request: UpsertScheduleRequest,
    ): UserScheduleItemDto {
        recordedCalls.add("create:${request.title}")
        lastUpsertRequest = request
        failWith?.let { throw it }
        nextId += 1
        val item = UserScheduleItemDto(
            scheduleId = nextId,
            userId = 1,
            title = request.title,
            category = request.category,
            categoryLabel = ScheduleCategoryOption.fromCode(request.category).label,
            startsAt = request.startsAt,
            endsAt = request.endsAt,
            allDay = request.allDay,
            place = request.place,
            memo = request.memo,
        )
        personalSchedules.add(item)
        return item
    }

    override suspend fun updateSchedule(
        token: String,
        scheduleId: Long,
        request: UpsertScheduleRequest,
    ): UserScheduleItemDto {
        recordedCalls.add("update:$scheduleId")
        lastUpsertRequest = request
        failWith?.let { throw it }
        val idx = personalSchedules.indexOfFirst { it.scheduleId == scheduleId }
        if (idx < 0) throw ApiException(404, "見つからない")
        val updated = UserScheduleItemDto(
            scheduleId = scheduleId,
            userId = 1,
            title = request.title,
            category = request.category,
            categoryLabel = ScheduleCategoryOption.fromCode(request.category).label,
            startsAt = request.startsAt,
            endsAt = request.endsAt,
            allDay = request.allDay,
            place = request.place,
            memo = request.memo,
        )
        personalSchedules[idx] = updated
        return updated
    }

    override suspend fun deleteSchedule(
        token: String,
        scheduleId: Long,
    ): DeleteScheduleOutcomeDto {
        recordedCalls.add("delete:$scheduleId")
        failWith?.let { throw it }
        val removed = personalSchedules.removeAll { it.scheduleId == scheduleId }
        if (!removed) throw ApiException(404, "見つからない")
        return DeleteScheduleOutcomeDto(scheduleId, true)
    }
}

class CalendarPresentersTest {
    private val fixedToday = JstDate(2026, 12, 17)

    private fun sampleSchedule(
        id: Long = 1L,
        title: String = "経済学入門",
        category: Int = 1,
        startsAt: String = "2026-12-17T04:00:00Z", // 12/17 13:00 JST
        endsAt: String = "2026-12-17T05:30:00Z",
        allDay: Boolean = false,
    ) = UserScheduleItemDto(
        scheduleId = id,
        userId = 10,
        title = title,
        category = category,
        categoryLabel = ScheduleCategoryOption.fromCode(category).label,
        startsAt = startsAt,
        endsAt = endsAt,
        allDay = allDay,
        place = "3号館 201",
        memo = "教科書持参",
    )

    private fun sampleEvent(
        id: Long = 200L,
        title: String = "おすすめの本トーク会",
        startsAt: String = "2026-12-17T05:00:00Z", // 12/17 14:00 JST
        endsAt: String = "2026-12-17T06:00:00Z",
        eventStatus: Int = 1,
        isParticipating: Boolean = true,
    ) = CalendarEventItemDto(
        eventId = id,
        eventTitle = title,
        organizerId = 99,
        organizerDisplayName = "図書委員",
        startsAt = startsAt,
        endsAt = endsAt,
        venueType = 1,
        facilityId = 5,
        place = "3号館 3F 305",
        eventStatus = eventStatus,
        cancelReason = if (eventStatus == 2) "悪天候のため" else null,
        isParticipating = isParticipating,
        isMine = false,
    )

    @Test
    fun sd11_個人と全体の切替と月週移動とカテゴリ絞り込みと削除とresetが正しく動く() = runTest {
        val api = FakeCalendarApi().apply {
            personalSchedules.add(sampleSchedule(id = 1, category = 1))
            personalSchedules.add(
                sampleSchedule(
                    id = 2,
                    title = "終日テスト",
                    category = 2,
                    startsAt = "2026-12-16T15:00:00Z", // 12/17 00:00 JST
                    endsAt = "2026-12-16T15:00:00Z",
                    allDay = true,
                ),
            )
            personalEvents.add(sampleEvent(id = 200, isParticipating = true))
            allEvents.add(sampleEvent(id = 200, isParticipating = true))
            allEvents.add(sampleEvent(id = 201, title = "全体説明会", isParticipating = false))
        }
        val presenter = CalendarPresenter(api, FakeCalendarTokenStorage()) { fixedToday }

        // 初期読み込み: 2026年12月のJST境界で個人カレンダーを取得
        presenter.load()
        assertEquals(
            "personal:2026-11-30T15:00:00Z..2026-12-31T15:00:00Z",
            api.recordedCalls.last(),
        )
        val entriesAll = presenter.state.value.entriesForDate(fixedToday)
        assertEquals(3, entriesAll.size)
        // 終日予定が先頭に来る
        assertTrue(entriesAll[0] is CalendarDayEntry.Schedule && entriesAll[0].allDay)

        // カテゴリ「イベント(3)」で絞り込むと参加イベントが含まれる(sd11-35)
        presenter.selectCategory(ScheduleCategoryOption.EVENT.code)
        val entriesEvent = presenter.state.value.entriesForDate(fixedToday)
        assertEquals(1, entriesEvent.size)
        assertTrue(entriesEvent[0] is CalendarDayEntry.Event)

        // カテゴリ「すべて(null)」に戻す
        presenter.selectCategory(null)
        assertEquals(3, presenter.state.value.entriesForDate(fixedToday).size)

        // 予定タップで詳細開閉、イベントタップでイベント詳細遷移(sd11-39)
        presenter.toggleScheduleDetail(1L)
        assertEquals(1L, presenter.state.value.expandedScheduleId)
        var openedEventId: Long? = null
        presenter.onEventTapped(sampleEvent(id = 200)) { openedEventId = it }
        assertEquals(200L, openedEventId)
        assertNull(presenter.state.value.expandedScheduleId)

        // 予定削除(sd11-43〜49)
        assertTrue(presenter.deleteSchedule(1L))
        assertEquals(1, presenter.state.value.schedules.size)

        // 全体カレンダーに切替(sd11-13〜18)
        presenter.selectMode(CalendarMode.ALL)
        assertEquals(CalendarMode.ALL, presenter.state.value.mode)
        assertEquals(2, presenter.state.value.events.size)
        assertTrue(presenter.state.value.schedules.isEmpty())

        // 週表示に切替(sd11-19〜21) → JST の日〜土の週境界で取得
        presenter.selectViewType(CalendarViewType.WEEK)
        assertEquals(
            "all:2026-12-12T15:00:00Z..2026-12-19T15:00:00Z",
            api.recordedCalls.last(),
        )

        // 次・前・今日(sd11-22〜30)
        presenter.moveNext()
        assertEquals(JstDate(2026, 12, 24), presenter.state.value.selectedDate)
        presenter.movePrevious()
        assertEquals(fixedToday, presenter.state.value.selectedDate)
        presenter.selectViewType(CalendarViewType.MONTH)
        presenter.moveNext()
        assertEquals(2027, presenter.state.value.displayYear)
        assertEquals(1, presenter.state.value.displayMonth)
        presenter.moveToday()
        assertEquals(fixedToday, presenter.state.value.selectedDate)

        // ログアウト・再ログイン時の reset()
        presenter.reset()
        assertEquals(CalendarMode.PERSONAL, presenter.state.value.mode)
        assertEquals(CalendarViewType.MONTH, presenter.state.value.viewType)
        assertTrue(presenter.state.value.schedules.isEmpty())
        assertTrue(presenter.state.value.events.isEmpty())
        assertFalse(presenter.state.value.sessionExpired)
    }

    @Test
    fun sd11_openOnDateで個人カレンダー月表示の指定日と予定詳細を開く() = runTest {
        val api = FakeCalendarApi()
        val presenter = CalendarPresenter(api, FakeCalendarTokenStorage()) { fixedToday }
        presenter.selectMode(CalendarMode.ALL)
        presenter.selectViewType(CalendarViewType.WEEK)

        // 検索の「次の予定」から 2027-01-15 の予定(id=42)を開く
        presenter.openOnDate(JstDate(2027, 1, 15), expandScheduleId = 42L)

        val st = presenter.state.value
        assertEquals(CalendarMode.PERSONAL, st.mode)
        assertEquals(CalendarViewType.MONTH, st.viewType)
        assertEquals(2027, st.displayYear)
        assertEquals(1, st.displayMonth)
        assertEquals(JstDate(2027, 1, 15), st.selectedDate)
        assertNull(st.selectedCategory)
        assertEquals(42L, st.expandedScheduleId)
        assertEquals(
            "personal:2026-12-31T15:00:00Z..2027-01-31T15:00:00Z",
            api.recordedCalls.last(),
        )
        // ホームの下部タブはレイアウト通りの 5 タブ(カレンダーの仮タブは無い)
        assertEquals(
            listOf(HomeTab.TIMELINE, HomeTab.EVENTS, HomeTab.MAP, HomeTab.SEARCH, HomeTab.DM),
            HomeTab.entries,
        )
    }

    @Test
    fun sd11_次を押した後に古い月の応答が遅れて届いても表示中の月の予定を上書きしない() = runTest {
        val december = sampleSchedule(id = 1, title = "12月の予定")
        val january = sampleSchedule(
            id = 2,
            title = "1月の予定",
            startsAt = "2027-01-05T01:00:00Z",
            endsAt = "2027-01-05T02:00:00Z",
        )
        val api = FakeCalendarApi().apply { personalSchedules.add(december) }
        val gate = CompletableDeferred<Unit>()
        api.beforePersonalReturn = { gate.await() }
        val presenter = CalendarPresenter(api, FakeCalendarTokenStorage()) { fixedToday }

        // 12 月の読み込みが応答待ちのまま、次の月(1 月)へ移る
        val slow = launch { presenter.load() }
        runCurrent()
        api.personalSchedules.clear()
        api.personalSchedules.add(january)
        presenter.moveNext()
        assertEquals(listOf(january), presenter.state.value.schedules)

        // 12 月の応答が後から届いても捨てる
        gate.complete(Unit)
        slow.join()
        assertEquals(1, presenter.state.value.displayMonth)
        assertEquals(listOf(january), presenter.state.value.schedules)
        assertFalse(presenter.state.value.isLoading)
    }

    @Test
    fun sd11_401応答でsessionExpiredが立つ() = runTest {
        val api = FakeCalendarApi().apply { failWith = ApiException(401, "認証されていない") }
        val presenter = CalendarPresenter(api, FakeCalendarTokenStorage()) { fixedToday }
        presenter.load()
        assertTrue(presenter.state.value.sessionExpired)
    }

    @Test
    fun sd12_新規追加の初期値はその他でバリデーションと終日登録と絵文字文字数が正しく動く() = runTest {
        val api = FakeCalendarApi()
        val presenter = ScheduleEditorPresenter(
            api = api,
            tokenStorage = FakeCalendarTokenStorage(),
            scheduleId = null,
            initialDate = "2026-12-17",
        )
        // 初期値はカテゴリ「その他」(6)
        assertEquals(6, presenter.state.value.category)
        assertFalse(presenter.state.value.isEditMode)

        // 空タイトル・終了 <= 開始は送信せずエラーを出す(sd12-27)
        presenter.updateStartTime("15:00")
        presenter.updateEndTime("14:00")
        assertFalse(presenter.submit())
        assertNotNull(presenter.state.value.titleError)
        assertNotNull(presenter.state.value.timeError)
        assertTrue(api.recordedCalls.isEmpty())

        // メモの文字数はコードポイント単位(絵文字 200 個 OK、201 個 NG)
        presenter.updateTitle("レポート提出")
        presenter.toggleAllDay(true)
        presenter.updateStartDate("2026-12-17")
        presenter.updateEndDate("2026-12-17")
        presenter.updateMemo("😀".repeat(201))
        assertFalse(presenter.submit())
        assertNotNull(presenter.state.value.validationError)

        presenter.updateMemo("😀".repeat(200))
        presenter.selectCategory(2)
        assertTrue(presenter.submit())
        val req = api.lastUpsertRequest!!
        assertEquals("レポート提出", req.title)
        assertEquals(2, req.category)
        assertTrue(req.allDay)
        assertEquals("2026-12-16T15:00:00Z", req.startsAt)
        assertEquals("2026-12-16T15:00:00Z", req.endsAt)
    }

    @Test
    fun sd12_編集モードは既存予定をJSTで読み込んで更新と削除ができる() = runTest {
        val api = FakeCalendarApi().apply {
            personalSchedules.add(
                sampleSchedule(
                    id = 55L,
                    title = "経済学入門",
                    category = 1,
                    startsAt = "2026-12-17T04:00:00Z", // 12/17 13:00 JST
                    endsAt = "2026-12-17T05:30:00Z",   // 12/17 14:30 JST
                ),
            )
        }
        val presenter = ScheduleEditorPresenter(
            api = api,
            tokenStorage = FakeCalendarTokenStorage(),
            scheduleId = 55L,
            initialDate = "2026-12-17",
        )
        assertTrue(presenter.state.value.isEditMode)
        presenter.loadIfEditing()
        assertEquals("経済学入門", presenter.state.value.title)
        assertEquals(1, presenter.state.value.category)
        assertEquals("2026-12-17", presenter.state.value.startDateText)
        assertEquals("13:00", presenter.state.value.startTimeText)
        assertEquals("14:30", presenter.state.value.endTimeText)

        presenter.updateTitle("経済学入門(変更)")
        assertTrue(presenter.submit())
        assertEquals("update:55", api.recordedCalls.last())
        assertEquals("経済学入門(変更)", api.personalSchedules[0].title)

        // 編集画面からの削除
        assertTrue(presenter.deleteEditingSchedule())
        assertTrue(api.personalSchedules.isEmpty())
    }
}
