package jp.kamatta.app.ui

// sd12 予定の追加・編集画面 Presenter
import jp.kamatta.app.data.ApiException
import jp.kamatta.app.data.CalendarApi
import jp.kamatta.app.data.SCHEDULE_MEMO_MAX_LENGTH
import jp.kamatta.app.data.SCHEDULE_PLACE_MAX_LENGTH
import jp.kamatta.app.data.SCHEDULE_TITLE_MAX_LENGTH
import jp.kamatta.app.data.ScheduleCategoryOption
import jp.kamatta.app.data.UpsertScheduleRequest
import jp.kamatta.app.platform.TokenStorage
import jp.kamatta.app.util.JstDate
import jp.kamatta.app.util.jstAllDayDateToUtcIso
import jp.kamatta.app.util.jstDateAndTimeToUtcIso
import jp.kamatta.app.util.parseIsoToJstDateTime
import jp.kamatta.app.util.todayJst
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlin.time.ExperimentalTime
import kotlin.time.Instant

data class ScheduleEditorUiState(
    val scheduleId: Long? = null,
    val title: String = "",
    /** 追加時の初期値は「その他」(6: `docs/product-specs/予定.md`・sd12-7)。 */
    val category: Int = ScheduleCategoryOption.OTHER.code,
    val allDay: Boolean = false,
    val startDateText: String = todayJst(),
    val startTimeText: String = "10:00",
    val endDateText: String = todayJst(),
    val endTimeText: String = "11:00",
    val place: String = "",
    val memo: String = "",
    val titleError: String? = null,
    val timeError: String? = null,
    val validationError: String? = null,
    val isLoading: Boolean = false,
    val isSubmitting: Boolean = false,
    val isDeleting: Boolean = false,
    val errorMessage: String? = null,
    val sessionExpired: Boolean = false,
) {
    val isEditMode: Boolean get() = scheduleId != null
}

/**
 * sd12 予定の追加・編集画面の Presenter。
 * - `scheduleId == null`: 新規追加(カテゴリ初期値 = その他、日付 = 選択中の日付)
 * - `scheduleId != null`: 既存予定を `GET /calendar/schedules/{id}` で取得して編集(sd12-2〜6)
 */
class ScheduleEditorPresenter(
    private val api: CalendarApi,
    private val tokenStorage: TokenStorage,
    private val scheduleId: Long? = null,
    initialDate: String = todayJst(),
) {
    private val _state = MutableStateFlow(
        ScheduleEditorUiState(
            scheduleId = scheduleId,
            startDateText = initialDate,
            endDateText = initialDate,
        ),
    )
    val state: StateFlow<ScheduleEditorUiState> = _state.asStateFlow()

    /** sd12-1〜7: 編集モードなら既存の予定を読み込んで入力欄にセットする。 */
    suspend fun loadIfEditing() {
        val id = scheduleId ?: return
        val token = tokenStorage.load() ?: run {
            expireSession()
            return
        }
        _state.update { it.copy(isLoading = true, errorMessage = null) }
        runCatching { api.getSchedule(token, id) }
            .onSuccess { item ->
                val startJst = parseIsoToJstDateTime(item.startsAt)
                val endJst = parseIsoToJstDateTime(item.endsAt)
                _state.update {
                    it.copy(
                        title = item.title,
                        category = item.category,
                        allDay = item.allDay,
                        startDateText = startJst?.date?.toIsoDate() ?: it.startDateText,
                        startTimeText = startJst?.timeText() ?: it.startTimeText,
                        endDateText = endJst?.date?.toIsoDate() ?: it.endDateText,
                        endTimeText = endJst?.timeText() ?: it.endTimeText,
                        place = item.place.orEmpty(),
                        memo = item.memo.orEmpty(),
                        isLoading = false,
                    )
                }
            }
            .onFailure { e ->
                handleFailure(e) { it.copy(isLoading = false) }
            }
    }

    fun updateTitle(value: String) {
        _state.update { it.copy(title = value, titleError = null, validationError = null) }
    }

    /** sd12-8〜9: 6 カテゴリのうち 1 つを選ぶ。 */
    fun selectCategory(categoryCode: Int) {
        _state.update { it.copy(category = categoryCode, validationError = null) }
    }

    /** sd12-10〜12: 終日トグルを切り替える。 */
    fun toggleAllDay(allDay: Boolean) {
        _state.update { it.copy(allDay = allDay, timeError = null, validationError = null) }
    }

    fun updateStartDate(value: String) {
        _state.update { it.copy(startDateText = value, timeError = null, validationError = null) }
    }

    fun updateStartTime(value: String) {
        _state.update { it.copy(startTimeText = value, timeError = null, validationError = null) }
    }

    fun updateEndDate(value: String) {
        _state.update { it.copy(endDateText = value, timeError = null, validationError = null) }
    }

    fun updateEndTime(value: String) {
        _state.update { it.copy(endTimeText = value, timeError = null, validationError = null) }
    }

    fun updatePlace(value: String) {
        _state.update { it.copy(place = value, validationError = null) }
    }

    fun updateMemo(value: String) {
        _state.update { it.copy(memo = value, validationError = null) }
    }

    /** sd12-13〜27: 入力内容を検証し、問題なければ登録または更新する。成功時 true。 */
    @OptIn(ExperimentalTime::class)
    suspend fun submit(): Boolean {
        val current = _state.value
        val trimmedTitle = current.title.trim()
        val titleError = when {
            trimmedTitle.isEmpty() -> "タイトルを入力してください"
            countCodePoints(trimmedTitle) > SCHEDULE_TITLE_MAX_LENGTH ->
                "タイトルは${SCHEDULE_TITLE_MAX_LENGTH}文字以内で入力してください"
            else -> null
        }

        val rangeResult = buildScheduleUtcRange(
            allDay = current.allDay,
            startDateText = current.startDateText,
            startTimeText = current.startTimeText,
            endDateText = current.endDateText,
            endTimeText = current.endTimeText,
        )
        val timeError = rangeResult.error

        val trimmedPlace = current.place.trim().ifEmpty { null }
        val trimmedMemo = current.memo.trim().ifEmpty { null }
        val extraError = when {
            current.category !in 1..6 -> "カテゴリを選んでください"
            trimmedPlace != null && countCodePoints(trimmedPlace) > SCHEDULE_PLACE_MAX_LENGTH ->
                "場所は${SCHEDULE_PLACE_MAX_LENGTH}文字以内で入力してください"
            trimmedMemo != null && countCodePoints(trimmedMemo) > SCHEDULE_MEMO_MAX_LENGTH ->
                "メモは${SCHEDULE_MEMO_MAX_LENGTH}文字以内で入力してください"
            else -> null
        }

        if (titleError != null || timeError != null || extraError != null) {
            _state.update {
                it.copy(
                    titleError = titleError,
                    timeError = timeError,
                    validationError = extraError,
                )
            }
            return false
        }

        val token = tokenStorage.load() ?: run {
            expireSession()
            return false
        }
        val req = UpsertScheduleRequest(
            title = trimmedTitle,
            category = current.category,
            startsAt = rangeResult.startsAtIso!!,
            endsAt = rangeResult.endsAtIso!!,
            allDay = current.allDay,
            place = trimmedPlace,
            memo = trimmedMemo,
        )
        _state.update {
            it.copy(
                isSubmitting = true,
                titleError = null,
                timeError = null,
                validationError = null,
                errorMessage = null,
            )
        }
        return runCatching {
            val editId = current.scheduleId
            if (editId == null) {
                api.createSchedule(token, req)
            } else {
                api.updateSchedule(token, editId, req)
            }
        }.fold(
            onSuccess = {
                _state.update { it.copy(isSubmitting = false) }
                true
            },
            onFailure = { e ->
                handleFailure(e) { it.copy(isSubmitting = false) }
                false
            },
        )
    }

    /** 編集画面からの予定削除(`fragment_calendar_edit.xml` の「この予定を削除」)。成功時 true。 */
    suspend fun deleteEditingSchedule(): Boolean {
        val id = scheduleId ?: return false
        val token = tokenStorage.load() ?: run {
            expireSession()
            return false
        }
        _state.update { it.copy(isDeleting = true, errorMessage = null) }
        return runCatching { api.deleteSchedule(token, id) }.fold(
            onSuccess = {
                _state.update { it.copy(isDeleting = false) }
                true
            },
            onFailure = { e ->
                handleFailure(e) { it.copy(isDeleting = false) }
                false
            },
        )
    }

    private fun expireSession() {
        _state.update {
            it.copy(isLoading = false, isSubmitting = false, isDeleting = false, sessionExpired = true)
        }
    }

    private fun handleFailure(
        e: Throwable,
        clearLoading: (ScheduleEditorUiState) -> ScheduleEditorUiState,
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

internal data class ScheduleRangeValidation(
    val startsAtIso: String? = null,
    val endsAtIso: String? = null,
    val error: String? = null,
)

@OptIn(ExperimentalTime::class)
internal fun buildScheduleUtcRange(
    allDay: Boolean,
    startDateText: String,
    startTimeText: String,
    endDateText: String,
    endTimeText: String,
): ScheduleRangeValidation {
    if (allDay) {
        val sDate = JstDate.parse(startDateText)
        val eDate = JstDate.parse(endDateText)
        if (sDate == null || eDate == null) {
            return ScheduleRangeValidation(error = "日付は YYYY-MM-DD 形式で正しく入力してください")
        }
        if (eDate < sDate) {
            return ScheduleRangeValidation(error = "終了日は開始日以降にしてください")
        }
        val sIso = jstAllDayDateToUtcIso(startDateText)
        val eIso = jstAllDayDateToUtcIso(endDateText)
        return ScheduleRangeValidation(startsAtIso = sIso, endsAtIso = eIso)
    }

    val sIso = jstDateAndTimeToUtcIso(startDateText, startTimeText)
    val eIso = jstDateAndTimeToUtcIso(endDateText, endTimeText)
    if (sIso == null || eIso == null) {
        return ScheduleRangeValidation(error = "日付(YYYY-MM-DD)と時刻(HH:MM)を正しく入力してください")
    }
    val sInstant = Instant.parse(sIso)
    val eInstant = Instant.parse(eIso)
    if (eInstant <= sInstant) {
        return ScheduleRangeValidation(error = "終了は開始より後の日時にしてください")
    }
    return ScheduleRangeValidation(startsAtIso = sIso, endsAtIso = eIso)
}
