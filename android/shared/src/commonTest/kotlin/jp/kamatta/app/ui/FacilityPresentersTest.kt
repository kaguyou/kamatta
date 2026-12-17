package jp.kamatta.app.ui

import jp.kamatta.app.data.ApiException
import jp.kamatta.app.data.BuildingDto
import jp.kamatta.app.data.BuildingInfoResponse
import jp.kamatta.app.data.BuildingsResponse
import jp.kamatta.app.data.CongestionLevelOption
import jp.kamatta.app.data.CongestionSummaryDto
import jp.kamatta.app.data.CreateFacilityUsePlanRequest
import jp.kamatta.app.data.FacilitiesResponse
import jp.kamatta.app.data.FacilityApi
import jp.kamatta.app.data.FacilityDto
import jp.kamatta.app.data.FacilityUsePlanItemDto
import jp.kamatta.app.data.FloorEventItemDto
import jp.kamatta.app.data.FloorScheduleResponse
import jp.kamatta.app.data.FloorsResponse
import jp.kamatta.app.data.SharedFacilityWithCongestionDto
import jp.kamatta.app.platform.TokenStorage
import kotlinx.coroutines.test.runTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

private class FakeFacilityTokenStorage(private var token: String? = "tok") : TokenStorage {
    override fun save(token: String) {
        this.token = token
    }
    override fun load(): String? = token
    override fun clear() {
        token = null
    }
}

private class FakeFacilityApi : FacilityApi {
    var buildings: List<BuildingDto> = listOf(
        BuildingDto(1L, "3号館", "x:65,y:55"),
        BuildingDto(2L, "6号館", "x:25,y:30"),
    )
    var floorsByBuilding: Map<Long, List<Int>> = mapOf(
        1L to listOf(2, 3, 4),
        2L to listOf(1, 2),
    )
    var sharedByBuilding: Map<Long, List<SharedFacilityWithCongestionDto>> = mapOf(
        1L to listOf(
            SharedFacilityWithCongestionDto(
                facilityId = 10L,
                facilityName = "図書館",
                floorNumber = 4,
                congestion = CongestionSummaryDto(facilityId = 10L),
            ),
        ),
    )
    var roomsByFloor: Map<Pair<Long, Int>, List<FacilityDto>> = mapOf(
        (1L to 3) to listOf(FacilityDto(11L, 1L, 3, "305", 1)),
        (2L to 2) to listOf(FacilityDto(21L, 2L, 2, "実習室", 1)),
    )
    var outdoorFacilities: List<FacilityDto> = listOf(
        FacilityDto(30L, null, null, "中央広場", 1),
    )
    var floorSchedules: FloorScheduleResponse = FloorScheduleResponse(
        events = listOf(
            FloorEventItemDto(
                eventId = 500L,
                facilityId = 11L,
                facilityName = "305",
                eventTitle = "読書会",
                organizerId = 1L,
                organizerDisplayName = "学生",
                startsAt = "2026-12-17T04:00:00Z",
                endsAt = "2026-12-17T06:00:00Z",
                eventStatus = 1,
                isMine = true,
            ),
        ),
        usePlans = emptyList(),
    )
    var outdoorSchedules: FloorScheduleResponse = FloorScheduleResponse()
    val createdRequests = mutableListOf<CreateFacilityUsePlanRequest>()
    var failWith: Throwable? = null

    override suspend fun listBuildings(token: String): BuildingsResponse {
        failWith?.let { throw it }
        return BuildingsResponse(buildings)
    }

    override suspend fun getBuildingInfo(token: String, buildingId: Long): BuildingInfoResponse {
        failWith?.let { throw it }
        val b = buildings.first { it.buildingId == buildingId }
        return BuildingInfoResponse(
            building = b,
            floors = floorsByBuilding[buildingId].orEmpty(),
            sharedFacilities = sharedByBuilding[buildingId].orEmpty(),
        )
    }

    override suspend fun listFloors(token: String, buildingId: Long): FloorsResponse {
        failWith?.let { throw it }
        return FloorsResponse(floorsByBuilding[buildingId].orEmpty())
    }

    override suspend fun listFloorFacilities(
        token: String,
        buildingId: Long,
        floorNumber: Int,
    ): FacilitiesResponse {
        failWith?.let { throw it }
        return FacilitiesResponse(roomsByFloor[buildingId to floorNumber].orEmpty())
    }

    override suspend fun listOutdoorFacilities(token: String): FacilitiesResponse {
        failWith?.let { throw it }
        return FacilitiesResponse(outdoorFacilities)
    }

    override suspend fun getFloorSchedules(
        token: String,
        buildingId: Long,
        floorNumber: Int,
    ): FloorScheduleResponse {
        failWith?.let { throw it }
        return floorSchedules
    }

    override suspend fun getOutdoorSchedules(token: String): FloorScheduleResponse {
        failWith?.let { throw it }
        return outdoorSchedules
    }

    override suspend fun selectCongestion(
        token: String,
        facilityId: Long,
        level: Int,
    ): CongestionSummaryDto {
        failWith?.let { throw it }
        val label = CongestionLevelOption.entries.first { it.code == level }.label
        return CongestionSummaryDto(
            facilityId = facilityId,
            currentLevel = level,
            currentLevelLabel = label,
            emptyCount = if (level == 1) 1 else 0,
            moderateCount = if (level == 2) 1 else 0,
            crowdedCount = if (level == 3) 1 else 0,
            totalVotes = 1,
            myLevel = level,
        )
    }

    override suspend fun createUsePlan(
        token: String,
        request: CreateFacilityUsePlanRequest,
    ): FacilityUsePlanItemDto {
        failWith?.let { throw it }
        createdRequests.add(request)
        return FacilityUsePlanItemDto(
            usePlanId = 99L,
            facilityId = request.facilityId,
            facilityName = "305",
            buildingId = 1L,
            floorNumber = 3,
            authorId = 1L,
            authorDisplayName = "学生",
            startsAt = request.startsAt,
            endsAt = request.endsAt,
            comment = request.comment,
            postedAt = "2026-12-17T12:00:00Z",
            isMine = true,
        )
    }
}

class FacilityPresentersTest {
    @Test
    fun campusMapLoadsBuildingsSelectsCongestionFloorAndOutdoor() = runTest {
        val api = FakeFacilityApi()
        val presenter = CampusMapPresenter(api, FakeFacilityTokenStorage())

        presenter.loadBuildings()
        assertEquals(2, presenter.state.value.buildings.size)

        // sd13-7〜15: 建物選択で共有施設タブが開く
        presenter.selectBuilding(1L)
        assertEquals(BuildingSheetTab.SHARED, presenter.state.value.activeTab)
        assertEquals(1, presenter.state.value.buildingInfo?.sharedFacilities?.size)

        // sd13-16〜27: 混雑度選択で更新される
        presenter.selectCongestion(10L, CongestionLevelOption.CROWDED)
        val updated = presenter.state.value.buildingInfo?.sharedFacilities?.first()?.congestion
        assertEquals(3, updated?.currentLevel)
        assertEquals(3, updated?.myLevel)

        // sd13-28〜37: 階タブで予定取得
        presenter.selectFloor(1L, 3)
        assertEquals(3, presenter.state.value.selectedFloor)
        assertEquals(1, presenter.state.value.schedules?.events?.size)

        // 屋外選択
        presenter.selectOutdoor()
        assertEquals(MapSelection.Outdoor, presenter.state.value.selection)
        assertNotNull(presenter.state.value.schedules)

        // sd13-47〜48: シートを閉じる
        presenter.closeSheet()
        assertEquals(MapSelection.None, presenter.state.value.selection)
        assertNull(presenter.state.value.buildingInfo)
    }

    @Test
    fun campusMapExpiresSessionOn401() = runTest {
        val api = FakeFacilityApi().apply { failWith = ApiException(401, "未認証") }
        val presenter = CampusMapPresenter(api, FakeFacilityTokenStorage())
        presenter.loadBuildings()
        assertTrue(presenter.state.value.sessionExpired)
    }

    @Test
    fun campusMapResetClearsSessionExpiredAndPreviousUsersData() = runTest {
        val api = FakeFacilityApi()
        val presenter = CampusMapPresenter(api, FakeFacilityTokenStorage())
        presenter.loadBuildings()
        presenter.selectBuilding(1L)
        presenter.selectFloor(1L, 3)
        assertNotNull(presenter.state.value.schedules)

        // 401 で sessionExpired が立つ
        api.failWith = ApiException(401, "未認証")
        presenter.selectFloor(1L, 2)
        assertTrue(presenter.state.value.sessionExpired)

        // ログインし直したときの reset() で初期状態に戻る
        presenter.reset()
        val state = presenter.state.value
        assertFalse(state.sessionExpired)
        assertTrue(state.buildings.isEmpty())
        assertNull(state.buildingInfo)
        assertNull(state.schedules)
        assertNull(state.selectedFloor)
        assertEquals(MapSelection.None, state.selection)
        assertEquals(CampusMapUiState(), state)
    }

    @Test
    fun facilityPostValidatesInputsAndSubmitsIndoorAndOutdoor() = runTest {
        val api = FakeFacilityApi()
        val presenter = FacilityPostPresenter(
            api = api,
            tokenStorage = FakeFacilityTokenStorage(),
            initialBuildingId = 1L,
            initialFloorNumber = 3,
            today = "2026-12-17",
        )

        presenter.loadInitial()
        assertEquals(1L, presenter.state.value.selectedBuildingId)
        assertEquals(3, presenter.state.value.selectedFloor)
        assertEquals(11L, presenter.state.value.selectedFacilityId)

        // sd14-26: ひとこと空は拒否
        assertFalse(presenter.submit())
        assertNotNull(presenter.state.value.validationError)

        // 終了 <= 開始は拒否
        presenter.updateComment("勉強会")
        presenter.updateStartTime("13:00")
        presenter.updateEndTime("13:00")
        assertFalse(presenter.submit())
        assertNotNull(presenter.state.value.validationError)

        // 正常送信
        presenter.updateStartTime("11:00")
        presenter.updateEndTime("13:00")
        assertTrue(presenter.submit())
        assertEquals(1, api.createdRequests.size)
        assertEquals(11L, api.createdRequests[0].facilityId)
        assertEquals("2026-12-17T11:00:00+09:00", api.createdRequests[0].startsAt)

        // 屋外モード切替 & 送信
        presenter.selectPlaceMode(PlaceMode.OUTDOOR)
        assertEquals(30L, presenter.state.value.selectedFacilityId)
        assertTrue(presenter.submit())
        assertEquals(30L, api.createdRequests[1].facilityId)
    }

    @Test
    fun facilityPostCountsCommentLengthInCodePointsLikeBackend() = runTest {
        val api = FakeFacilityApi()
        val presenter = FacilityPostPresenter(
            api = api,
            tokenStorage = FakeFacilityTokenStorage(),
            initialBuildingId = 1L,
            initialFloorNumber = 3,
            today = "2026-12-17",
        )
        presenter.loadInitial()
        presenter.updateStartTime("11:00")
        presenter.updateEndTime("13:00")

        // 絵文字 50 個は UTF-16 では 100 だが、コードポイントでは 50 文字なので通る
        val fifty = "😀".repeat(50)
        assertEquals(100, fifty.length)
        assertEquals(50, countCodePoints(fifty))
        presenter.updateComment(fifty)
        assertTrue(presenter.submit())
        assertEquals(fifty, api.createdRequests.last().comment)

        // 51 個は断る
        presenter.updateComment("😀".repeat(51))
        assertFalse(presenter.submit())
        assertNotNull(presenter.state.value.validationError)
        assertEquals(1, api.createdRequests.size)
    }

    @Test
    fun parseJstDateTimeRangeRejectsInvalidDatesAndReversedTimes() {
        assertNull(parseJstDateTimeRange("2026-02-30", "10:00", "11:00"))
        assertNull(parseJstDateTimeRange("2026-12-17", "14:00", "13:00"))
        assertNull(parseJstDateTimeRange("2026-12-17", "25:00", "26:00"))
        assertEquals(
            "2026-12-17T09:00:00+09:00" to "2026-12-17T10:30:00+09:00",
            parseJstDateTimeRange("2026-12-17", "9:00", "10:30"),
        )
    }
}
