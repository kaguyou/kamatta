package jp.kamatta.app.ui

import jp.kamatta.app.data.ApiException
import jp.kamatta.app.data.BuildingDto
import jp.kamatta.app.data.BuildingInfoResponse
import jp.kamatta.app.data.CongestionLevelOption
import jp.kamatta.app.data.FacilityApi
import jp.kamatta.app.data.FloorScheduleResponse
import jp.kamatta.app.platform.TokenStorage
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update

enum class BuildingSheetTab {
    SHARED,
    FLOORS,
}

sealed interface MapSelection {
    data object None : MapSelection
    data class Building(val buildingId: Long) : MapSelection
    data object Outdoor : MapSelection
}

data class CampusMapUiState(
    val isLoadingBuildings: Boolean = true,
    val buildings: List<BuildingDto> = emptyList(),
    val selection: MapSelection = MapSelection.None,
    val activeTab: BuildingSheetTab = BuildingSheetTab.SHARED,
    val isLoadingDetail: Boolean = false,
    val buildingInfo: BuildingInfoResponse? = null,
    val selectedFloor: Int? = null,
    val isLoadingSchedules: Boolean = false,
    val schedules: FloorScheduleResponse? = null,
    val submittingFacilityId: Long? = null,
    val infoMessage: String? = null,
    val errorMessage: String? = null,
    val sessionExpired: Boolean = false,
)

/** sd13 学内マップ画面の Presenter。 */
class CampusMapPresenter(
    private val api: FacilityApi,
    private val tokenStorage: TokenStorage,
) {
    private val _state = MutableStateFlow(CampusMapUiState())
    val state: StateFlow<CampusMapUiState> = _state.asStateFlow()

    /** sd13-1〜6: 学内マップを開き、主要施設(建物一覧)を取得する。 */
    suspend fun loadBuildings() {
        val token = tokenStorage.load()
        if (token.isNullOrBlank()) {
            _state.update { it.copy(isLoadingBuildings = false, sessionExpired = true) }
            return
        }
        _state.update { it.copy(isLoadingBuildings = true, errorMessage = null) }
        runCatching { api.listBuildings(token) }.fold(
            onSuccess = { res ->
                _state.update {
                    it.copy(
                        isLoadingBuildings = false,
                        buildings = res.buildings,
                        errorMessage = null,
                    )
                }
            },
            onFailure = { e -> handleFailure(e) { it.copy(isLoadingBuildings = false) } },
        )
    }

    /** sd13-7〜15: 建物を選び、建物のシートを開いて共有施設タブを表示する。 */
    suspend fun selectBuilding(buildingId: Long) {
        val token = tokenStorage.load() ?: return expireSession()
        _state.update {
            it.copy(
                selection = MapSelection.Building(buildingId),
                activeTab = BuildingSheetTab.SHARED,
                isLoadingDetail = true,
                buildingInfo = null,
                selectedFloor = null,
                schedules = null,
                infoMessage = null,
                errorMessage = null,
            )
        }
        runCatching { api.getBuildingInfo(token, buildingId) }.fold(
            onSuccess = { info ->
                _state.update {
                    it.copy(
                        isLoadingDetail = false,
                        buildingInfo = info,
                        errorMessage = null,
                    )
                }
            },
            onFailure = { e -> handleFailure(e) { it.copy(isLoadingDetail = false) } },
        )
    }

    /** product-specs/施設.md: 「屋外」を押し、屋外のイベント・施設利用予定を表示する。 */
    suspend fun selectOutdoor() {
        val token = tokenStorage.load() ?: return expireSession()
        _state.update {
            it.copy(
                selection = MapSelection.Outdoor,
                isLoadingSchedules = true,
                buildingInfo = null,
                selectedFloor = null,
                schedules = null,
                infoMessage = null,
                errorMessage = null,
            )
        }
        runCatching { api.getOutdoorSchedules(token) }.fold(
            onSuccess = { sched ->
                _state.update {
                    it.copy(
                        isLoadingSchedules = false,
                        schedules = sched,
                        errorMessage = null,
                    )
                }
            },
            onFailure = { e -> handleFailure(e) { it.copy(isLoadingSchedules = false) } },
        )
    }

    /** sd13-16〜27: 共有施設の混雑状況を選び、集計表示を更新する。 */
    suspend fun selectCongestion(facilityId: Long, level: CongestionLevelOption) {
        val token = tokenStorage.load() ?: return expireSession()
        _state.update { it.copy(submittingFacilityId = facilityId, errorMessage = null, infoMessage = null) }
        runCatching { api.selectCongestion(token, facilityId, level.code) }.fold(
            onSuccess = { updated ->
                _state.update { s ->
                    val updatedInfo = s.buildingInfo?.let { info ->
                        info.copy(
                            sharedFacilities = info.sharedFacilities.map { sf ->
                                if (sf.facilityId == facilityId) sf.copy(congestion = updated) else sf
                            },
                        )
                    }
                    s.copy(
                        submittingFacilityId = null,
                        buildingInfo = updatedInfo,
                        infoMessage = "混雑状況を「${level.label}」で更新しました",
                    )
                }
            },
            onFailure = { e -> handleFailure(e) { it.copy(submittingFacilityId = null) } },
        )
    }

    /** 建物シート内のタブを切り替える(共有施設 / 階を選ぶ)。 */
    suspend fun selectTab(tab: BuildingSheetTab) {
        _state.update { it.copy(activeTab = tab, infoMessage = null) }
        if (tab == BuildingSheetTab.FLOORS) {
            val current = _state.value
            val bid = (current.selection as? MapSelection.Building)?.buildingId ?: return
            val targetFloor = current.selectedFloor ?: current.buildingInfo?.floors?.firstOrNull()
            if (targetFloor != null && current.schedules == null) {
                selectFloor(bid, targetFloor)
            }
        }
    }

    /** sd13-28〜37: 階を押し、その階のイベント・施設利用予定を取得する。 */
    suspend fun selectFloor(buildingId: Long, floorNumber: Int) {
        val token = tokenStorage.load() ?: return expireSession()
        _state.update {
            it.copy(
                activeTab = BuildingSheetTab.FLOORS,
                selectedFloor = floorNumber,
                isLoadingSchedules = true,
                schedules = null,
                infoMessage = null,
                errorMessage = null,
            )
        }
        runCatching { api.getFloorSchedules(token, buildingId, floorNumber) }.fold(
            onSuccess = { sched ->
                _state.update {
                    it.copy(
                        isLoadingSchedules = false,
                        schedules = sched,
                        errorMessage = null,
                    )
                }
            },
            onFailure = { e -> handleFailure(e) { it.copy(isLoadingSchedules = false) } },
        )
    }

    /** sd13-47〜48: シートを閉じてマップ初期表示に戻す。 */
    fun closeSheet() {
        _state.update {
            it.copy(
                selection = MapSelection.None,
                activeTab = BuildingSheetTab.SHARED,
                buildingInfo = null,
                selectedFloor = null,
                schedules = null,
                infoMessage = null,
                errorMessage = null,
            )
        }
    }

    /** sd14 から戻ったときに現在開いている階/屋外の予定を再取得する。 */
    suspend fun refreshCurrentSchedules() {
        val current = _state.value
        when (val sel = current.selection) {
            MapSelection.Outdoor -> selectOutdoor()
            is MapSelection.Building -> {
                val floor = current.selectedFloor
                if (floor != null) {
                    selectFloor(sel.buildingId, floor)
                }
            }
            MapSelection.None -> Unit
        }
    }

    /**
     * 初期状態に戻す。App 直下で remember しているので、ログイン・新規登録・ログアウトのたびに呼び、
     * 401 で立てた `sessionExpired` と前の人のデータ(`my_level`・`is_mine`)を残さない。
     */
    fun reset() {
        _state.value = CampusMapUiState()
    }

    fun showNotice(message: String) {
        _state.update { it.copy(infoMessage = message) }
    }

    private fun expireSession() {
        _state.update {
            it.copy(
                isLoadingBuildings = false,
                isLoadingDetail = false,
                isLoadingSchedules = false,
                submittingFacilityId = null,
                sessionExpired = true,
            )
        }
    }

    private fun handleFailure(e: Throwable, clearLoading: (CampusMapUiState) -> CampusMapUiState) {
        if (e is ApiException && e.statusCode == 401) {
            expireSession()
            return
        }
        _state.update {
            clearLoading(it).copy(errorMessage = e.message ?: "通信に失敗しました")
        }
    }
}
