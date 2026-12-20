package jp.kamatta.app.ui

import jp.kamatta.app.data.ApiException
import jp.kamatta.app.data.BuildingDto
import jp.kamatta.app.data.CreateEventRequest
import jp.kamatta.app.data.DepartmentItem
import jp.kamatta.app.data.EventApi
import jp.kamatta.app.data.EventVenueTypeOption
import jp.kamatta.app.data.FacilityApi
import jp.kamatta.app.data.FacilityDto
import jp.kamatta.app.data.PostApi
import jp.kamatta.app.data.UpdateEventRequest
import jp.kamatta.app.data.UploadFileSpec
import jp.kamatta.app.platform.MediaPickResult
import jp.kamatta.app.platform.MediaPicker
import jp.kamatta.app.platform.PickedMedia
import jp.kamatta.app.platform.TokenStorage
import jp.kamatta.app.util.JstDate
import jp.kamatta.app.util.codePointLength
import jp.kamatta.app.util.formatHourMinute
import jp.kamatta.app.util.formatJstDate
import jp.kamatta.app.util.formatJstDateTime
import jp.kamatta.app.util.formatJstTime
import jp.kamatta.app.util.jstDateFromUtcMidnightMillis
import jp.kamatta.app.util.parseJstDateTimeStringToUtcIso
import jp.kamatta.app.util.parseJstDateTimeToUtcIso
import jp.kamatta.app.util.splitJstDateTime
import jp.kamatta.app.util.todayJst
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update

/** 入力欄の名前(欄の下に理由を出すためのキー。sd09-67・69)。 */
enum class EventField { TITLE, DATE, START, END, DOORS_OPEN, FACILITY, PLACE, VISIBILITY, CAPACITY, DEADLINE, DESCRIPTION }

data class EventEditorUiState(
    val eventId: Long? = null,
    val isLoading: Boolean = true,
    val isSubmitting: Boolean = false,
    /** sd09-12: 編集の場合で、主催者でない・中止した・見つからない。 */
    val cannotEditMessage: String? = null,
    val title: String = "",
    val organizerDisplayName: String = "",
    val dateText: String = "",
    val startTimeText: String = "",
    val endTimeText: String = "",
    val doorsOpenText: String = "",
    val venueType: EventVenueTypeOption = EventVenueTypeOption.ON_CAMPUS,
    val place: String = "",
    val placeMode: PlaceMode = PlaceMode.INDOOR,
    val buildings: List<BuildingDto> = emptyList(),
    val selectedBuildingId: Long? = null,
    val floors: List<Int> = emptyList(),
    val selectedFloor: Int? = null,
    val facilities: List<FacilityDto> = emptyList(),
    val selectedFacilityId: Long? = null,
    val visibility: String = "whole_campus",
    val departments: List<DepartmentItem> = emptyList(),
    val selectedDepartmentIds: Set<Long> = emptySet(),
    val hasCapacity: Boolean = false,
    val capacityText: String = "",
    /** 編集のときの現在の参加人数(sd09-9〜11・16)。 */
    val currentParticipantCount: Long = 0,
    val deadlineText: String = "",
    val description: String = "",
    /** 登録済みのカバー画像の閲覧 URL(編集)。 */
    val existingCoverUrl: String? = null,
    val hasExistingCover: Boolean = false,
    /** 新しく選んだカバー画像(sd09-20〜21)。 */
    val newCover: PickedMedia? = null,
    /** 登録済みのカバー画像を外した(sd09-22〜23)。 */
    val clearCover: Boolean = false,
    val fieldErrors: Map<EventField, String> = emptyMap(),
    val errorMessage: String? = null,
    val sessionExpired: Boolean = false,
) {
    val isEdit: Boolean get() = eventId != null

    /** sd09-13・17: 見出しとボタン。 */
    val heading: String get() = if (isEdit) "イベント編集" else "イベント投稿"
    val submitLabel: String get() = if (isEdit) "更新する" else "投稿する"

    val showsCover: Boolean get() = newCover != null || (hasExistingCover && !clearCover)

    /** 申込締切の日付部分(`YYYY-MM-DD`)。未設定・形式不正なら空文字。 */
    val deadlineDateText: String get() = splitJstDateTime(deadlineText)?.first.orEmpty()

    /** 申込締切の時刻部分(`HH:MM`)。未設定・形式不正なら空文字。 */
    val deadlineTimeText: String get() = splitJstDateTime(deadlineText)?.second.orEmpty()
}

/** sd09 イベント投稿・編集画面の Presenter。eventId が null なら新規。 */
class EventEditorPresenter(
    private val eventId: Long?,
    private val eventApi: EventApi,
    private val facilityApi: FacilityApi,
    private val postApi: PostApi,
    private val tokenStorage: TokenStorage,
    private val mediaPicker: MediaPicker,
    /** 日付の初期値(日本時間の今日)。テストでは固定の日付を渡す。 */
    private val today: String = todayJst(),
) {
    private val _state = MutableStateFlow(EventEditorUiState(eventId = eventId, dateText = today))
    val state: StateFlow<EventEditorUiState> = _state.asStateFlow()

    /** sd09-1〜19: 施設(建物)一覧・公開先の学科・編集なら登録済みの内容と参加人数を取得する。 */
    suspend fun loadInitial() {
        val token = tokenStorage.load()
        if (token.isNullOrBlank()) {
            expireSession()
            return
        }
        _state.update { it.copy(isLoading = true, errorMessage = null) }
        // sd09-3〜5: 施設一覧(建物 → 階 → 施設の順に選ぶ。product-specs/施設.md)
        val buildings = runCatching { facilityApi.listBuildings(token) }.getOrElse { e ->
            handleFailure(e)
            return
        }.buildings
        val departments = runCatching { postApi.getDepartments(token) }.getOrElse { e ->
            handleFailure(e)
            return
        }.departments
        _state.update { it.copy(buildings = buildings, departments = departments) }

        val editingId = eventId
        if (editingId == null) {
            // sd09-17: 新規は公開範囲を学内全体にする(初期値のまま)
            buildings.firstOrNull()?.let { selectBuilding(it.buildingId) }
            _state.update { it.copy(isLoading = false) }
            return
        }

        // sd09-6〜11: 登録済みの内容と参加人数
        val ev = runCatching { eventApi.getEventDetail(token, editingId) }.getOrElse { e ->
            if (e is ApiException && e.statusCode == 404) {
                _state.update { it.copy(isLoading = false, cannotEditMessage = "イベントが見つかりませんでした") }
            } else {
                handleFailure(e)
            }
            return
        }
        if (!ev.isOrganizer || ev.isCanceled) {
            // sd09-12: 編集できないことを表示し、前の画面へ戻る
            val msg = if (ev.isCanceled) "中止したイベントは編集できません" else "主催者だけが編集できます"
            _state.update { it.copy(isLoading = false, cannotEditMessage = msg) }
            return
        }
        // sd09-14〜16: 登録済みの内容を入力欄に表示する
        _state.update {
            it.copy(
                title = ev.title,
                organizerDisplayName = ev.organizerDisplayName,
                dateText = formatJstDate(ev.startsAt),
                startTimeText = formatJstTime(ev.startsAt),
                endTimeText = formatJstTime(ev.endsAt),
                doorsOpenText = ev.doorsOpenAt?.let(::formatJstTime).orEmpty(),
                venueType = EventVenueTypeOption.fromApi(ev.venueType),
                place = ev.place.orEmpty(),
                visibility = ev.visibility,
                selectedDepartmentIds = ev.visibilityDepartmentIds.toSet(),
                hasCapacity = ev.hasCapacity,
                capacityText = ev.capacity?.toString().orEmpty(),
                currentParticipantCount = ev.participantCount,
                deadlineText = ev.entryDeadline?.let(::formatJstDateTime).orEmpty(),
                description = ev.description.orEmpty(),
                existingCoverUrl = ev.coverImageUrl,
                hasExistingCover = ev.hasCoverImage,
            )
        }
        if (ev.venueType == EventVenueTypeOption.ON_CAMPUS.apiValue) {
            if (ev.buildingId == null) {
                selectPlaceMode(PlaceMode.OUTDOOR)
            } else {
                selectBuilding(ev.buildingId, preferredFloor = ev.floorNumber)
            }
            ev.facilityId?.let { fid -> _state.update { it.copy(selectedFacilityId = fid) } }
        } else {
            buildings.firstOrNull()?.let { selectBuilding(it.buildingId) }
        }
        _state.update { it.copy(isLoading = false) }
    }

    fun updateTitle(value: String) = edit(EventField.TITLE) { it.copy(title = value) }
    fun updateOrganizerDisplayName(value: String) = _state.update { it.copy(organizerDisplayName = value) }
    fun updateDate(value: String) = edit(EventField.DATE) { it.copy(dateText = value) }
    fun updateStartTime(value: String) = edit(EventField.START) { it.copy(startTimeText = value) }
    fun updateEndTime(value: String) = edit(EventField.END) { it.copy(endTimeText = value) }
    fun updateDoorsOpen(value: String) = edit(EventField.DOORS_OPEN) { it.copy(doorsOpenText = value) }
    fun updatePlace(value: String) = edit(EventField.PLACE) { it.copy(place = value) }
    fun updateCapacity(value: String) = edit(EventField.CAPACITY) { it.copy(capacityText = value) }
    fun updateDeadline(value: String) = edit(EventField.DEADLINE) { it.copy(deadlineText = value) }
    fun updateDescription(value: String) = edit(EventField.DESCRIPTION) { it.copy(description = value) }

    /** sd09: Material3 `DatePicker` で選んだ開催日(UTC 00:00 ミリ秒)を反映する。 */
    fun selectDateMillis(utcMidnightMillis: Long) {
        updateDate(jstDateFromUtcMidnightMillis(utcMidnightMillis).toIsoDate())
    }

    /** sd09: Material3 `TimePicker` で選んだ開始時刻を反映する。 */
    fun selectStartTime(hour: Int, minute: Int) {
        updateStartTime(formatHourMinute(hour, minute))
    }

    /** sd09: Material3 `TimePicker` で選んだ終了時刻を反映する。 */
    fun selectEndTime(hour: Int, minute: Int) {
        updateEndTime(formatHourMinute(hour, minute))
    }

    /** sd09: Material3 `TimePicker` で選んだ開場時刻を反映する。 */
    fun selectDoorsOpenTime(hour: Int, minute: Int) {
        updateDoorsOpen(formatHourMinute(hour, minute))
    }

    /** sd09: 開場時刻を未設定に戻す。 */
    fun clearDoorsOpen() {
        updateDoorsOpen("")
    }

    /** sd09: Material3 `DatePicker` で選んだ申込締切の日付を反映する(時刻未設定なら 23:59)。 */
    fun selectDeadlineDateMillis(utcMidnightMillis: Long) {
        val dateYmd = jstDateFromUtcMidnightMillis(utcMidnightMillis).toIsoDate()
        val timeHm = splitJstDateTime(_state.value.deadlineText)?.second ?: "23:59"
        updateDeadline("$dateYmd $timeHm")
    }

    /** sd09: Material3 `TimePicker` で選んだ申込締切の時刻を反映する(日付未設定なら開催日または今日)。 */
    fun selectDeadlineTime(hour: Int, minute: Int) {
        val timeHm = formatHourMinute(hour, minute)
        val dateYmd = splitJstDateTime(_state.value.deadlineText)?.first
            ?: JstDate.parse(_state.value.dateText)?.toIsoDate()
            ?: today
        updateDeadline("$dateYmd $timeHm")
    }

    /** sd09: 申込締切を未設定に戻す。 */
    fun clearDeadline() {
        updateDeadline("")
    }

    /** 開催形式(学内・学外・オンライン)をラジオボタンで選ぶ(product-specs/イベント.md)。 */
    fun selectVenueType(type: EventVenueTypeOption) {
        _state.update {
            it.copy(
                venueType = type,
                fieldErrors = it.fieldErrors - EventField.FACILITY - EventField.PLACE,
            )
        }
    }

    /** sd09-24〜26: 新規の場合だけ人数制限のあり・なしを選べる(編集では押せない: sd09-15)。 */
    fun setHasCapacity(value: Boolean) {
        if (_state.value.isEdit) return
        _state.update {
            it.copy(
                hasCapacity = value,
                capacityText = if (value) it.capacityText else "",
                fieldErrors = it.fieldErrors - EventField.CAPACITY,
            )
        }
    }

    fun setVisibilityWholeCampus() {
        _state.update {
            it.copy(visibility = "whole_campus", selectedDepartmentIds = emptySet(), fieldErrors = it.fieldErrors - EventField.VISIBILITY)
        }
    }

    fun setVisibilitySelectedDepartments() {
        _state.update { it.copy(visibility = "selected_departments") }
    }

    fun toggleDepartment(departmentId: Long) {
        _state.update { s ->
            val next = if (departmentId in s.selectedDepartmentIds) {
                s.selectedDepartmentIds - departmentId
            } else {
                s.selectedDepartmentIds + departmentId
            }
            s.copy(
                visibility = "selected_departments",
                selectedDepartmentIds = next,
                fieldErrors = s.fieldErrors - EventField.VISIBILITY,
            )
        }
    }

    /** 建物の中・屋外を切り替える(屋外の場所も施設として選ぶ。product-specs/施設.md)。 */
    suspend fun selectPlaceMode(mode: PlaceMode) {
        val token = tokenStorage.load() ?: return expireSession()
        _state.update {
            it.copy(placeMode = mode, facilities = emptyList(), selectedFacilityId = null, fieldErrors = it.fieldErrors - EventField.FACILITY)
        }
        if (mode == PlaceMode.OUTDOOR) {
            runCatching { facilityApi.listOutdoorFacilities(token) }.fold(
                onSuccess = { res -> _state.update { it.copy(facilities = res.facilities) } },
                onFailure = { handleFailure(it) },
            )
        } else {
            val bid = _state.value.selectedBuildingId ?: _state.value.buildings.firstOrNull()?.buildingId
            if (bid != null) selectBuilding(bid, _state.value.selectedFloor)
        }
    }

    suspend fun selectBuilding(buildingId: Long, preferredFloor: Int? = null) {
        val token = tokenStorage.load() ?: return expireSession()
        _state.update {
            it.copy(
                placeMode = PlaceMode.INDOOR,
                selectedBuildingId = buildingId,
                floors = emptyList(),
                selectedFloor = null,
                facilities = emptyList(),
                selectedFacilityId = null,
            )
        }
        val floors = runCatching { facilityApi.listFloors(token, buildingId) }.getOrElse { e ->
            handleFailure(e)
            return
        }.floors
        _state.update { it.copy(floors = floors) }
        val target = preferredFloor?.takeIf { it in floors } ?: floors.firstOrNull()
        if (target != null) selectFloor(target)
    }

    suspend fun selectFloor(floorNumber: Int) {
        val token = tokenStorage.load() ?: return expireSession()
        val bid = _state.value.selectedBuildingId ?: return
        _state.update { it.copy(selectedFloor = floorNumber, facilities = emptyList(), selectedFacilityId = null) }
        runCatching { facilityApi.listFloorFacilities(token, bid, floorNumber) }.fold(
            onSuccess = { res -> _state.update { it.copy(facilities = res.facilities) } },
            onFailure = { handleFailure(it) },
        )
    }

    fun selectFacility(facilityId: Long) {
        _state.update { it.copy(selectedFacilityId = facilityId, fieldErrors = it.fieldErrors - EventField.FACILITY) }
    }

    /** sd09-20〜21: カバー画像を追加・変更を押して画像を選ぶ(写真 1 枚)。 */
    suspend fun pickCover() {
        when (val res = mediaPicker.pickPhotos(1)) {
            is MediaPickResult.Success -> {
                val picked = res.items.firstOrNull { !it.isVideo } ?: return
                _state.update { it.copy(newCover = picked, clearCover = false, errorMessage = null) }
            }
            MediaPickResult.Cancelled -> Unit
            is MediaPickResult.Error -> _state.update { it.copy(errorMessage = res.message) }
        }
    }

    /** sd09-22〜23: カバー画像の×を押す。 */
    fun removeCover() {
        _state.update { it.copy(newCover = null, clearCover = it.hasExistingCover) }
    }

    /** sd09-27〜69: 入力を確かめ、カバー画像を送ってから登録・更新する。成功時 true(sd09-65 で前の画面へ戻る)。 */
    suspend fun submit(): Boolean {
        val s = _state.value
        val form = validate(s)
        if (form == null) return false
        val token = tokenStorage.load()
        if (token.isNullOrBlank()) {
            expireSession()
            return false
        }
        _state.update { it.copy(isSubmitting = true, errorMessage = null) }
        return runCatching {
            // sd09-28〜32: カバー画像を新しく選んだ場合はアップロード先を発行して直接送る
            val coverPath = s.newCover?.let { picked ->
                val issued = eventApi.issueCoverUploadUrl(
                    token,
                    UploadFileSpec(contentType = picked.contentType, sizeBytes = picked.bytes.size.toLong()),
                )
                eventApi.uploadBinary(issued.uploadUrl, picked.contentType, picked.bytes)
                issued.storagePath
            }
            // sd09-33: イベントを登録・更新する
            if (eventId == null) {
                eventApi.createEvent(
                    token,
                    CreateEventRequest(
                        title = form.title,
                        organizerDisplayName = form.organizerDisplayName,
                        coverImagePath = coverPath,
                        startsAt = form.startsAt,
                        endsAt = form.endsAt,
                        doorsOpenAt = form.doorsOpenAt,
                        venueType = s.venueType.apiValue,
                        facilityId = form.facilityId,
                        place = form.place,
                        visibility = s.visibility,
                        departmentIds = form.departmentIds,
                        hasCapacity = s.hasCapacity,
                        capacity = form.capacity,
                        entryDeadline = form.entryDeadline,
                        description = form.description,
                    ),
                )
            } else {
                eventApi.updateEvent(
                    token,
                    eventId,
                    UpdateEventRequest(
                        title = form.title,
                        organizerDisplayName = form.organizerDisplayName,
                        coverImagePath = coverPath,
                        clearCoverImage = s.clearCover && coverPath == null,
                        startsAt = form.startsAt,
                        endsAt = form.endsAt,
                        doorsOpenAt = form.doorsOpenAt,
                        venueType = s.venueType.apiValue,
                        facilityId = form.facilityId,
                        place = form.place,
                        visibility = s.visibility,
                        departmentIds = form.departmentIds,
                        capacity = form.capacity,
                        entryDeadline = form.entryDeadline,
                        description = form.description,
                    ),
                )
            }
        }.fold(
            onSuccess = {
                _state.update { it.copy(isSubmitting = false) }
                true
            },
            onFailure = { e ->
                when {
                    e is ApiException && e.statusCode == 401 -> expireSession()
                    // sd09-66: 定員が参加人数より少ない
                    e is ApiException && e.statusCode == 409 && e.message.contains("定員") -> _state.update {
                        it.copy(isSubmitting = false, fieldErrors = it.fieldErrors + (EventField.CAPACITY to e.message))
                    }
                    // sd09-68: 中止した・主催者でない・見つからない
                    e is ApiException && e.statusCode in setOf(403, 404, 409) -> _state.update {
                        it.copy(isSubmitting = false, errorMessage = "更新できませんでした: ${e.message}")
                    }
                    // sd09-67: 入力内容に問題がある(サーバーの理由をそのまま出す)
                    else -> _state.update {
                        it.copy(isSubmitting = false, errorMessage = "送信に失敗しました: ${e.message ?: "通信エラー"}")
                    }
                }
                false
            },
        )
    }

    private class Form(
        val title: String,
        val organizerDisplayName: String?,
        val startsAt: String,
        val endsAt: String,
        val doorsOpenAt: String?,
        val facilityId: Long?,
        val place: String?,
        val departmentIds: List<Long>,
        val capacity: Int?,
        val entryDeadline: String?,
        val description: String?,
    )

    /** sd09-28・69: 必須の項目と日時の条件を画面で確かめる。満たさなければ欄ごとの理由を出して null。 */
    private fun validate(s: EventEditorUiState): Form? {
        val errors = mutableMapOf<EventField, String>()
        val title = s.title.trim()
        if (title.isEmpty()) errors[EventField.TITLE] = "イベント名を入力してください"
        if (s.dateText.isBlank()) errors[EventField.DATE] = "日付を入力してください"
        if (s.startTimeText.isBlank()) errors[EventField.START] = "開始時刻を入力してください"
        if (s.endTimeText.isBlank()) errors[EventField.END] = "終了時刻を入力してください"

        val startsAt = if (s.dateText.isNotBlank() && s.startTimeText.isNotBlank()) {
            parseJstDateTimeToUtcIso(s.dateText, s.startTimeText).also {
                if (it == null) errors[EventField.START] = "日付と時刻は 2026-12-24 と 17:00 の形で入力してください"
            }
        } else {
            null
        }
        val endsAt = if (s.dateText.isNotBlank() && s.endTimeText.isNotBlank()) {
            parseJstDateTimeToUtcIso(s.dateText, s.endTimeText).also {
                if (it == null) errors[EventField.END] = "時刻は 18:00 の形で入力してください"
            }
        } else {
            null
        }
        // UTC の ISO 文字列(同じ桁数)なので、文字列の大小で前後を比べられる
        if (startsAt != null && endsAt != null && endsAt <= startsAt) {
            errors[EventField.END] = "終了は開始より後にしてください"
        }
        val doorsOpenAt = if (s.doorsOpenText.isNotBlank()) {
            parseJstDateTimeToUtcIso(s.dateText, s.doorsOpenText).also {
                if (it == null) {
                    errors[EventField.DOORS_OPEN] = "時刻は 16:30 の形で入力してください"
                } else if (startsAt != null && it >= startsAt) {
                    errors[EventField.DOORS_OPEN] = "開始時刻より前の時刻を入れてください"
                }
            }
        } else {
            null
        }
        val entryDeadline = if (s.deadlineText.isNotBlank()) {
            parseJstDateTimeStringToUtcIso(s.deadlineText).also {
                if (it == null) {
                    errors[EventField.DEADLINE] = "申込締切は 2026-12-23 23:59 の形で入力してください"
                } else if (startsAt != null && it >= startsAt) {
                    errors[EventField.DEADLINE] = "開始日時より前にしてください"
                }
            }
        } else {
            null
        }

        var facilityId: Long? = null
        var place: String? = null
        when (s.venueType) {
            EventVenueTypeOption.ON_CAMPUS -> {
                facilityId = s.selectedFacilityId
                if (facilityId == null) errors[EventField.FACILITY] = "施設を選んでください"
            }
            else -> {
                place = s.place.trim()
                if (place.isEmpty()) {
                    errors[EventField.PLACE] = "開催場所または URL を入力してください"
                } else if (place.codePointLength() > 500) {
                    errors[EventField.PLACE] = "場所は 500 文字以内で入力してください"
                }
            }
        }

        val departmentIds = if (s.visibility == "selected_departments") {
            if (s.selectedDepartmentIds.isEmpty()) errors[EventField.VISIBILITY] = "公開する学科を 1 つ以上選んでください"
            s.selectedDepartmentIds.sorted()
        } else {
            emptyList()
        }

        val capacity = if (s.hasCapacity) {
            val n = s.capacityText.trim().toIntOrNull()
            when {
                n == null || n < 1 -> errors[EventField.CAPACITY] = "定員は 1 人以上の数で入力してください"
                n < s.currentParticipantCount -> errors[EventField.CAPACITY] =
                    "定員は現在の参加人数(${s.currentParticipantCount}人)より少なくできません"
            }
            n
        } else {
            null
        }

        val description = s.description.trim()
        if (description.codePointLength() > 800) errors[EventField.DESCRIPTION] = "説明は 800 文字以内で入力してください"

        _state.update { it.copy(fieldErrors = errors) }
        if (errors.isNotEmpty() || startsAt == null || endsAt == null) return null
        return Form(
            title = title,
            organizerDisplayName = s.organizerDisplayName.trim().takeIf { it.isNotEmpty() },
            startsAt = startsAt,
            endsAt = endsAt,
            doorsOpenAt = doorsOpenAt,
            facilityId = facilityId,
            place = place,
            departmentIds = departmentIds,
            capacity = capacity,
            entryDeadline = entryDeadline,
            description = description.takeIf { it.isNotEmpty() },
        )
    }

    private fun edit(field: EventField, change: (EventEditorUiState) -> EventEditorUiState) {
        _state.update { change(it).copy(fieldErrors = it.fieldErrors - field) }
    }

    private fun expireSession() {
        tokenStorage.clear()
        _state.update { it.copy(isLoading = false, isSubmitting = false, sessionExpired = true) }
    }

    private fun handleFailure(e: Throwable) {
        if (e is ApiException && e.statusCode == 401) {
            expireSession()
        } else {
            _state.update {
                it.copy(
                    isLoading = false,
                    isSubmitting = false,
                    errorMessage = "通信エラーが発生しました: ${e.message ?: "不明なエラー"}",
                )
            }
        }
    }
}
