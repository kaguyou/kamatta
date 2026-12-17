package jp.kamatta.app.ui

// sd11 カレンダー画面 Presenter
import jp.kamatta.app.data.ApiException
import jp.kamatta.app.data.CalendarApi
import jp.kamatta.app.data.CalendarEventItemDto
import jp.kamatta.app.data.ScheduleCategoryOption
import jp.kamatta.app.data.UserScheduleItemDto
import jp.kamatta.app.platform.TokenStorage
import jp.kamatta.app.util.JstDate
import jp.kamatta.app.util.doesItemOccurOnJstDate
import jp.kamatta.app.util.monthBoundsUtcIso
import jp.kamatta.app.util.todayJstDate
import jp.kamatta.app.util.weekBoundsUtcIso
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update

/** sd11: カレンダー種別(個人 / 全体)。 */
enum class CalendarMode(val label: String) {
    PERSONAL("個人カレンダー"),
    ALL("全体カレンダー"),
}

/** sd11: 表示形式(月 / 週)。 */
enum class CalendarViewType(val label: String) {
    MONTH("月"),
    WEEK("週"),
}

/** 1 日の予定一覧に表示する 1 行(自分の予定 または イベント)。 */
sealed interface CalendarDayEntry {
    val startsAt: String
    val endsAt: String
    val allDay: Boolean
    val categoryCode: Int

    data class Schedule(val item: UserScheduleItemDto) : CalendarDayEntry {
        override val startsAt: String get() = item.startsAt
        override val endsAt: String get() = item.endsAt
        override val allDay: Boolean get() = item.allDay
        override val categoryCode: Int get() = item.category
    }

    data class Event(val item: CalendarEventItemDto) : CalendarDayEntry {
        override val startsAt: String get() = item.startsAt
        override val endsAt: String get() = item.endsAt
        override val allDay: Boolean get() = false
        override val categoryCode: Int get() = ScheduleCategoryOption.EVENT.code
    }
}

data class CalendarUiState(
    val mode: CalendarMode = CalendarMode.PERSONAL,
    val viewType: CalendarViewType = CalendarViewType.MONTH,
    val displayYear: Int,
    val displayMonth: Int,
    val selectedDate: JstDate,
    /** null = すべて、1..6 = 選択中カテゴリ(product-specs/予定.md)。 */
    val selectedCategory: Int? = null,
    val schedules: List<UserScheduleItemDto> = emptyList(),
    val events: List<CalendarEventItemDto> = emptyList(),
    val expandedScheduleId: Long? = null,
    val isLoading: Boolean = false,
    val isDeleting: Boolean = false,
    val hasLoadedOnce: Boolean = false,
    val errorMessage: String? = null,
    val sessionExpired: Boolean = false,
) {
    /** 指定日(JST)に表示すべき予定・イベントを絞り込み・並び替えして返す。 */
    fun entriesForDate(date: JstDate): List<CalendarDayEntry> {
        val cat = if (mode == CalendarMode.PERSONAL) selectedCategory else null
        val matchedSchedules = if (mode == CalendarMode.PERSONAL) {
            schedules.filter { s ->
                doesItemOccurOnJstDate(s.startsAt, s.endsAt, s.allDay, date) &&
                    (cat == null || s.category == cat)
            }.map { CalendarDayEntry.Schedule(it) }
        } else {
            emptyList()
        }
        val matchedEvents = events.filter { e ->
            doesItemOccurOnJstDate(e.startsAt, e.endsAt, allDay = false, target = date) &&
                (cat == null || cat == ScheduleCategoryOption.EVENT.code)
        }.map { CalendarDayEntry.Event(it) }

        return (matchedSchedules + matchedEvents).sortedWith(
            compareByDescending<CalendarDayEntry> { it.allDay }.thenBy { it.startsAt },
        )
    }

    /** 指定日(JST)に存在するカテゴリ番号一覧(月カレンダーのドット表示用、重複なし)。 */
    fun categoryCodesForDate(date: JstDate): List<Int> =
        entriesForDate(date).map { it.categoryCode }.distinct()
}

/**
 * sd11 カレンダー画面の Presenter。
 * App 直下で remember するため、ログイン・新規登録・ログアウト時は [reset] を呼ぶ。
 */
class CalendarPresenter(
    private val api: CalendarApi,
    private val tokenStorage: TokenStorage,
    private val todayProvider: () -> JstDate = { todayJstDate() },
) {
    private val _state = MutableStateFlow(initialState())
    val state: StateFlow<CalendarUiState> = _state.asStateFlow()

    /** 最後に始めた読み込みの番号。前・次を続けて押したとき、古い期間の応答で上書きしないために使う。 */
    private var loadSeq = 0L

    private fun initialState(): CalendarUiState {
        val today = todayProvider()
        return CalendarUiState(
            displayYear = today.year,
            displayMonth = today.month,
            selectedDate = today,
        )
    }

    /** ログイン・新規登録・ログアウト時に状態を初期化する(android/AGENTS.md)。 */
    fun reset() {
        loadSeq++
        _state.value = initialState()
    }

    /** sd11-1〜12・23〜30: 現在のモード・期間(JST 境界)の予定を取得する。 */
    suspend fun load() {
        val token = tokenStorage.load() ?: run {
            expireSession()
            return
        }
        val current = _state.value
        val (fromIso, toIso) = currentBoundsUtcIso(current)
        val seq = ++loadSeq
        _state.update { it.copy(isLoading = true, errorMessage = null) }
        val result = runCatching {
            when (current.mode) {
                CalendarMode.PERSONAL -> {
                    val res = api.getPersonalCalendar(token, fromIso, toIso)
                    res.schedules to res.events
                }
                CalendarMode.ALL -> {
                    val res = api.getAllCalendar(token, fromIso, toIso)
                    emptyList<UserScheduleItemDto>() to res.events
                }
            }
        }
        // 後から始めた読み込みがあれば、この応答は捨てる(表示中の期間と食い違うため)
        if (seq != loadSeq) return
        result.onSuccess { (schedules, events) ->
            _state.update {
                it.copy(
                    schedules = schedules,
                    events = events,
                    isLoading = false,
                    hasLoadedOnce = true,
                )
            }
        }.onFailure { e ->
            handleFailure(e) { it.copy(isLoading = false) }
        }
    }

    /** sd11-13〜18: 個人カレンダー / 全体カレンダーを切り替える。 */
    suspend fun selectMode(mode: CalendarMode) {
        if (_state.value.mode == mode && _state.value.hasLoadedOnce) return
        _state.update {
            it.copy(
                mode = mode,
                selectedCategory = if (mode == CalendarMode.ALL) null else it.selectedCategory,
                expandedScheduleId = null,
            )
        }
        load()
    }

    /** sd11-19〜21: 月表示 / 週表示を切り替える。 */
    suspend fun selectViewType(viewType: CalendarViewType) {
        if (_state.value.viewType == viewType) return
        _state.update {
            it.copy(
                viewType = viewType,
                expandedScheduleId = null,
            )
        }
        load()
    }

    /** sd11-22〜30: 前の月(または前の週)へ移動する。 */
    suspend fun movePrevious() {
        val current = _state.value
        when (current.viewType) {
            CalendarViewType.MONTH -> {
                val targetMonth = JstDate(current.displayYear, current.displayMonth, 1).plusMonths(-1)
                val today = todayProvider()
                val nextSelected = if (targetMonth.year == today.year && targetMonth.month == today.month) {
                    today
                } else {
                    targetMonth
                }
                _state.update {
                    it.copy(
                        displayYear = targetMonth.year,
                        displayMonth = targetMonth.month,
                        selectedDate = nextSelected,
                        expandedScheduleId = null,
                    )
                }
            }
            CalendarViewType.WEEK -> {
                val nextDate = current.selectedDate.plusDays(-7)
                _state.update {
                    it.copy(
                        displayYear = nextDate.year,
                        displayMonth = nextDate.month,
                        selectedDate = nextDate,
                        expandedScheduleId = null,
                    )
                }
            }
        }
        load()
    }

    /** sd11-22〜30: 次の月(または次の週)へ移動する。 */
    suspend fun moveNext() {
        val current = _state.value
        when (current.viewType) {
            CalendarViewType.MONTH -> {
                val targetMonth = JstDate(current.displayYear, current.displayMonth, 1).plusMonths(1)
                val today = todayProvider()
                val nextSelected = if (targetMonth.year == today.year && targetMonth.month == today.month) {
                    today
                } else {
                    targetMonth
                }
                _state.update {
                    it.copy(
                        displayYear = targetMonth.year,
                        displayMonth = targetMonth.month,
                        selectedDate = nextSelected,
                        expandedScheduleId = null,
                    )
                }
            }
            CalendarViewType.WEEK -> {
                val nextDate = current.selectedDate.plusDays(7)
                _state.update {
                    it.copy(
                        displayYear = nextDate.year,
                        displayMonth = nextDate.month,
                        selectedDate = nextDate,
                        expandedScheduleId = null,
                    )
                }
            }
        }
        load()
    }

    /** sd11-22〜30: 今日へ移動する。 */
    suspend fun moveToday() {
        val today = todayProvider()
        _state.update {
            it.copy(
                displayYear = today.year,
                displayMonth = today.month,
                selectedDate = today,
                expandedScheduleId = null,
            )
        }
        load()
    }

    /** sd11-31〜32: 日付を選択し、その日の予定を下に表示する。 */
    suspend fun selectDate(date: JstDate) {
        val current = _state.value
        val needsReload = when (current.viewType) {
            CalendarViewType.MONTH -> date.year != current.displayYear || date.month != current.displayMonth
            CalendarViewType.WEEK -> date.startOfWeekSunday() != current.selectedDate.startOfWeekSunday()
        }
        _state.update {
            it.copy(
                displayYear = date.year,
                displayMonth = date.month,
                selectedDate = date,
                expandedScheduleId = null,
            )
        }
        if (needsReload) {
            load()
        }
    }

    /**
     * sd15「次の予定」の「見る」から開く(product-specs/検索.md):
     * 個人カレンダー・月表示・カテゴリすべてに切り替え、対象日を選択(ユーザー予定なら詳細を開く)して読み込む。
     */
    suspend fun openOnDate(date: JstDate, expandScheduleId: Long? = null) {
        _state.update {
            it.copy(
                mode = CalendarMode.PERSONAL,
                viewType = CalendarViewType.MONTH,
                displayYear = date.year,
                displayMonth = date.month,
                selectedDate = date,
                selectedCategory = null,
                expandedScheduleId = expandScheduleId,
                errorMessage = null,
            )
        }
        load()
    }

    /** sd11-33〜35: カテゴリで絞り込む(null = すべて)。 */
    fun selectCategory(category: Int?) {
        _state.update { it.copy(selectedCategory = category, expandedScheduleId = null) }
    }

    /** sd11-36〜38: 自分で追加した予定の詳細の開閉を切り替える。 */
    fun toggleScheduleDetail(scheduleId: Long) {
        _state.update { current ->
            val next = if (current.expandedScheduleId == scheduleId) null else scheduleId
            current.copy(expandedScheduleId = next)
        }
    }

    /** sd11-39: カレンダーのイベントを押したらイベント詳細画面(sd08)へ移る。 */
    fun onEventTapped(event: CalendarEventItemDto, onOpenEventDetail: (Long) -> Unit) {
        _state.update { it.copy(expandedScheduleId = null) }
        onOpenEventDetail(event.eventId)
    }

    /** sd11-42〜49: 自分で追加した予定を削除する。成功時 true。 */
    suspend fun deleteSchedule(scheduleId: Long): Boolean {
        val token = tokenStorage.load() ?: run {
            expireSession()
            return false
        }
        _state.update { it.copy(isDeleting = true, errorMessage = null) }
        return runCatching {
            api.deleteSchedule(token, scheduleId)
        }.fold(
            onSuccess = {
                _state.update { current ->
                    current.copy(
                        schedules = current.schedules.filterNot { it.scheduleId == scheduleId },
                        expandedScheduleId = if (current.expandedScheduleId == scheduleId) null else current.expandedScheduleId,
                        isDeleting = false,
                    )
                }
                true
            },
            onFailure = { e ->
                handleFailure(e) { it.copy(isDeleting = false) }
                false
            },
        )
    }

    /** sd12 から戻ったあとに再読み込みする。 */
    suspend fun refresh() {
        load()
    }

    private fun currentBoundsUtcIso(s: CalendarUiState): Pair<String, String> = when (s.viewType) {
        CalendarViewType.MONTH -> monthBoundsUtcIso(s.displayYear, s.displayMonth)
        CalendarViewType.WEEK -> weekBoundsUtcIso(s.selectedDate)
    }

    private fun expireSession() {
        _state.update { it.copy(isLoading = false, isDeleting = false, sessionExpired = true) }
    }

    private fun handleFailure(
        e: Throwable,
        clearLoading: (CalendarUiState) -> CalendarUiState,
    ) {
        if (e is ApiException && e.statusCode == 401) {
            expireSession()
            return
        }
        _state.update {
            clearLoading(it).copy(errorMessage = e.message ?: "通信に失敗しました")
        }
    }
}
