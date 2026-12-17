package jp.kamatta.app.data

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

class FacilityModelsTest {
    private val json = HttpAccountApi.defaultJson

    @Test
    fun buildingInfoAndSchedulesDecodeFromSnakeCaseJson() {
        val raw = """
            {
              "building": {"building_id": 1, "building_name": "3号館", "map_position": "x:65,y:55"},
              "floors": [1, 2, 3],
              "shared_facilities": [
                {
                  "facility_id": 10,
                  "facility_name": "図書館",
                  "floor_number": 4,
                  "congestion": {
                    "facility_id": 10,
                    "current_level": 2,
                    "current_level_label": "やや混雑",
                    "empty_count": 1,
                    "moderate_count": 3,
                    "crowded_count": 0,
                    "total_votes": 4,
                    "my_level": 2
                  }
                }
              ]
            }
        """.trimIndent()
        val decoded = json.decodeFromString<BuildingInfoResponse>(raw)
        assertEquals("3号館", decoded.building.buildingName)
        assertEquals(listOf(1, 2, 3), decoded.floors)
        assertEquals("図書館", decoded.sharedFacilities[0].facilityName)
        assertEquals(2, decoded.sharedFacilities[0].congestion.myLevel)

        val emptySched = json.decodeFromString<FloorScheduleResponse>("""{"events":[],"use_plans":[]}""")
        assertEquals(0, emptySched.events.size)
        assertEquals(0, emptySched.usePlans.size)

        val noVotes = json.decodeFromString<CongestionSummaryDto>("""{"facility_id":10}""")
        assertNull(noVotes.currentLevel)
        assertEquals(0L, noVotes.totalVotes)
    }
}
