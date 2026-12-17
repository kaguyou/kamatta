package jp.kamatta.app.ui

import jp.kamatta.app.data.ApiException
import jp.kamatta.app.data.BuildingDto
import jp.kamatta.app.data.CreateFacilityUsePlanRequest
import jp.kamatta.app.data.FacilityApi
import jp.kamatta.app.data.FacilityDto
import jp.kamatta.app.data.USE_PLAN_COMMENT_MAX_LENGTH
import jp.kamatta.app.platform.TokenStorage
import jp.kamatta.app.util.todayJst
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update

enum class PlaceMode {
    INDOOR,
    OUTDOOR,
}

data class FacilityPostUiState(
    val isLoading: Boolean = true,
    val isSubmitting: Boolean = false,
    val placeMode: PlaceMode = PlaceMode.INDOOR,
    val buildings: List<BuildingDto> = emptyList(),
    val selectedBuildingId: Long? = null,
    val floors: List<Int> = emptyList(),
    val selectedFloor: Int? = null,
    val facilities: List<FacilityDto> = emptyList(),
    val selectedFacilityId: Long? = null,
    val dateText: String = "",
    val startTimeText: String = "11:00",
    val endTimeText: String = "13:00",
    val comment: String = "",
    val validationError: String? = null,
    val errorMessage: String? = null,
    val sessionExpired: Boolean = false,
)

/** sd14 施設の投稿画面の Presenter。 */
class FacilityPostPresenter(
    private val api: FacilityApi,
    private val tokenStorage: TokenStorage,
    private val initialOutdoor: Boolean = false,
    private val initialBuildingId: Long? = null,
    private val initialFloorNumber: Int? = null,
    /** 日付の初期値(日本時間の今日)。テストでは固定の日付を渡す。 */
    private val today: String = todayJst(),
) {
    private val _state = MutableStateFlow(
        FacilityPostUiState(
            placeMode = if (initialOutdoor) PlaceMode.OUTDOOR else PlaceMode.INDOOR,
            dateText = today,
        ),
    )
    val state: StateFlow<FacilityPostUiState> = _state.asStateFlow()

    /** sd14-1〜7: 選べる場所(建物一覧・初期選択の階と施設)を取得する。 */
    suspend fun loadInitial() {
        val token = tokenStorage.load()
        if (token.isNullOrBlank()) {
            _state.update { it.copy(isLoading = false, sessionExpired = true) }
            return
        }
        _state.update { it.copy(isLoading = true, errorMessage = null, validationError = null) }
        val buildingsRes = runCatching { api.listBuildings(token) }.getOrElse { e ->
            handleFailure(e) { it.copy(isLoading = false) }
            return
        }
        _state.update { it.copy(buildings = buildingsRes.buildings) }

        if (initialOutdoor) {
            selectPlaceMode(PlaceMode.OUTDOOR)
            _state.update { it.copy(isLoading = false) }
            return
        }

        val targetBuilding = initialBuildingId
            ?: buildingsRes.buildings.firstOrNull()?.buildingId
        if (targetBuilding != null) {
            selectBuilding(targetBuilding, preferredFloor = initialFloorNumber)
        }
        _state.update { it.copy(isLoading = false) }
    }

    /** sd14-8〜9: 「建物の中」と「屋外」を切り替える。 */
    suspend fun selectPlaceMode(mode: PlaceMode) {
        val token = tokenStorage.load() ?: return expireSession()
        _state.update {
            it.copy(
                placeMode = mode,
                selectedFacilityId = null,
                facilities = emptyList(),
                validationError = null,
                errorMessage = null,
            )
        }
        if (mode == PlaceMode.OUTDOOR) {
            runCatching { api.listOutdoorFacilities(token) }.fold(
                onSuccess = { res ->
                    _state.update {
                        it.copy(
                            facilities = res.facilities,
                            selectedFacilityId = res.facilities.firstOrNull()?.facilityId,
                        )
                    }
                },
                onFailure = { e -> handleFailure(e) { it } },
            )
        } else {
            val bid = _state.value.selectedBuildingId ?: _state.value.buildings.firstOrNull()?.buildingId
            if (bid != null) {
                selectBuilding(bid, preferredFloor = _state.value.selectedFloor)
            }
        }
    }

    /** sd14-10〜15: 建物を選び、その建物の階一覧を取得する。 */
    suspend fun selectBuilding(buildingId: Long, preferredFloor: Int? = null) {
        val token = tokenStorage.load() ?: return expireSession()
        _state.update {
            it.copy(
                selectedBuildingId = buildingId,
                floors = emptyList(),
                selectedFloor = null,
                facilities = emptyList(),
                selectedFacilityId = null,
                validationError = null,
                errorMessage = null,
            )
        }
        val floorsRes = runCatching { api.listFloors(token, buildingId) }.getOrElse { e ->
            handleFailure(e) { it }
            return
        }
        _state.update { it.copy(floors = floorsRes.floors) }

        val targetFloor = preferredFloor?.takeIf { floorsRes.floors.contains(it) }
            ?: floorsRes.floors.firstOrNull()
        if (targetFloor != null) {
            selectFloor(targetFloor)
        }
    }

    /** C14(sd14): 階を選び、その階で選べる施設(`facility_kind = 1`)を取得する。 */
    suspend fun selectFloor(floorNumber: Int) {
        val token = tokenStorage.load() ?: return expireSession()
        val bid = _state.value.selectedBuildingId ?: return
        _state.update {
            it.copy(
                selectedFloor = floorNumber,
                facilities = emptyList(),
                selectedFacilityId = null,
                validationError = null,
                errorMessage = null,
            )
        }
        runCatching { api.listFloorFacilities(token, bid, floorNumber) }.fold(
            onSuccess = { res ->
                _state.update {
                    it.copy(
                        facilities = res.facilities,
                        selectedFacilityId = res.facilities.firstOrNull()?.facilityId,
                    )
                }
            },
            onFailure = { e -> handleFailure(e) { it } },
        )
    }

    fun selectFacility(facilityId: Long) {
        _state.update { it.copy(selectedFacilityId = facilityId, validationError = null) }
    }

    fun updateDate(value: String) {
        _state.update { it.copy(dateText = value, validationError = null) }
    }

    fun updateStartTime(value: String) {
        _state.update { it.copy(startTimeText = value, validationError = null) }
    }

    fun updateEndTime(value: String) {
        _state.update { it.copy(endTimeText = value, validationError = null) }
    }

    fun updateComment(value: String) {
        _state.update { it.copy(comment = value, validationError = null) }
    }

    /** sd14-16〜26: 入力内容を確認し、問題なければ施設利用予定を登録する。成功時 true。 */
    suspend fun submit(): Boolean {
        val current = _state.value
        val facilityId = current.selectedFacilityId
        if (facilityId == null) {
            _state.update { it.copy(validationError = "施設を選んでください") }
            return false
        }
        val trimmedComment = current.comment.trim()
        if (trimmedComment.isEmpty()) {
            _state.update { it.copy(validationError = "ひとことを入力してください") }
            return false
        }
        if (countCodePoints(trimmedComment) > USE_PLAN_COMMENT_MAX_LENGTH) {
            _state.update {
                it.copy(validationError = "ひとことは${USE_PLAN_COMMENT_MAX_LENGTH}文字以内で入力してください")
            }
            return false
        }
        val range = parseJstDateTimeRange(current.dateText, current.startTimeText, current.endTimeText)
        if (range == null) {
            _state.update {
                it.copy(validationError = "日付(YYYY-MM-DD)と利用時間(HH:MM、終了は開始より後)を正しく入力してください")
            }
            return false
        }

        val token = tokenStorage.load() ?: run {
            expireSession()
            return false
        }
        _state.update { it.copy(isSubmitting = true, validationError = null, errorMessage = null) }
        return runCatching {
            api.createUsePlan(
                token,
                CreateFacilityUsePlanRequest(
                    facilityId = facilityId,
                    startsAt = range.first,
                    endsAt = range.second,
                    comment = trimmedComment,
                ),
            )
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

    private fun expireSession() {
        _state.update { it.copy(isLoading = false, isSubmitting = false, sessionExpired = true) }
    }

    private fun handleFailure(
        e: Throwable,
        clearLoading: (FacilityPostUiState) -> FacilityPostUiState,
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

/**
 * 文字数を Unicode のコードポイントで数える。backend(`chars().count()`)と PostgreSQL の `VARCHAR(50)` に合わせ、
 * 絵文字などのサロゲートペアを 1 文字とする(Kotlin の `length` は UTF-16 の数)。
 */
internal fun countCodePoints(text: String): Int {
    var count = 0
    var i = 0
    while (i < text.length) {
        val isPair = text[i].isHighSurrogate() && i + 1 < text.length && text[i + 1].isLowSurrogate()
        i += if (isPair) 2 else 1
        count++
    }
    return count
}

/**
 * `YYYY-MM-DD` と `HH:MM` 2 つを検証し、JST(+09:00) の RFC3339 ペア `(startsAt, endsAt)` を返す。
 * 終了が開始以前、または不正な日付/時刻なら null。
 */
internal fun parseJstDateTimeRange(
    dateText: String,
    startTimeText: String,
    endTimeText: String,
): Pair<String, String>? {
    val date = parseDate(dateText.trim()) ?: return null
    val start = parseTime(startTimeText.trim()) ?: return null
    val end = parseTime(endTimeText.trim()) ?: return null
    if (end.first * 60 + end.second <= start.first * 60 + start.second) {
        return null
    }
    val d = "${date.first.toString().padStart(4, '0')}-${date.second.toString().padStart(2, '0')}-${date.third.toString().padStart(2, '0')}"
    val s = "${start.first.toString().padStart(2, '0')}:${start.second.toString().padStart(2, '0')}:00+09:00"
    val e = "${end.first.toString().padStart(2, '0')}:${end.second.toString().padStart(2, '0')}:00+09:00"
    return "${d}T$s" to "${d}T$e"
}

private fun parseDate(text: String): Triple<Int, Int, Int>? {
    val parts = text.split("-")
    if (parts.size != 3) return null
    val y = parts[0].toIntOrNull() ?: return null
    val m = parts[1].toIntOrNull() ?: return null
    val d = parts[2].toIntOrNull() ?: return null
    if (y !in 2000..2100 || m !in 1..12) return null
    val maxDay = when (m) {
        1, 3, 5, 7, 8, 10, 12 -> 31
        4, 6, 9, 11 -> 30
        2 -> if ((y % 4 == 0 && y % 100 != 0) || y % 400 == 0) 29 else 28
        else -> return null
    }
    if (d !in 1..maxDay) return null
    return Triple(y, m, d)
}

private fun parseTime(text: String): Pair<Int, Int>? {
    val parts = text.split(":")
    if (parts.size != 2) return null
    val h = parts[0].toIntOrNull() ?: return null
    val m = parts[1].toIntOrNull() ?: return null
    if (h !in 0..23 || m !in 0..59) return null
    return h to m
}
