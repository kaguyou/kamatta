package jp.kamatta.app.data

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

/**
 * backend の sd13・sd14 施設 API に対応する JSON 型(snake_case)。
 * backend/src/domain/facility.rs と形を合わせる。
 */

@Serializable
data class BuildingDto(
    @SerialName("building_id") val buildingId: Long,
    @SerialName("building_name") val buildingName: String,
    @SerialName("map_position") val mapPosition: String,
)

@Serializable
data class BuildingsResponse(
    val buildings: List<BuildingDto> = emptyList(),
)

@Serializable
data class FloorsResponse(
    val floors: List<Int> = emptyList(),
)

@Serializable
data class FacilityDto(
    @SerialName("facility_id") val facilityId: Long,
    @SerialName("building_id") val buildingId: Long? = null,
    @SerialName("floor_number") val floorNumber: Int? = null,
    @SerialName("facility_name") val facilityName: String,
    @SerialName("facility_kind") val facilityKind: Int,
)

@Serializable
data class FacilitiesResponse(
    val facilities: List<FacilityDto> = emptyList(),
)

@Serializable
data class CongestionSummaryDto(
    @SerialName("facility_id") val facilityId: Long,
    @SerialName("current_level") val currentLevel: Int? = null,
    @SerialName("current_level_label") val currentLevelLabel: String? = null,
    @SerialName("empty_count") val emptyCount: Long = 0,
    @SerialName("moderate_count") val moderateCount: Long = 0,
    @SerialName("crowded_count") val crowdedCount: Long = 0,
    @SerialName("total_votes") val totalVotes: Long = 0,
    @SerialName("my_level") val myLevel: Int? = null,
)

@Serializable
data class SharedFacilityWithCongestionDto(
    @SerialName("facility_id") val facilityId: Long,
    @SerialName("facility_name") val facilityName: String,
    @SerialName("floor_number") val floorNumber: Int? = null,
    val congestion: CongestionSummaryDto,
)

@Serializable
data class BuildingInfoResponse(
    val building: BuildingDto,
    val floors: List<Int> = emptyList(),
    @SerialName("shared_facilities") val sharedFacilities: List<SharedFacilityWithCongestionDto> = emptyList(),
)

@Serializable
data class FloorEventItemDto(
    @SerialName("event_id") val eventId: Long,
    @SerialName("facility_id") val facilityId: Long,
    @SerialName("facility_name") val facilityName: String,
    @SerialName("event_title") val eventTitle: String,
    @SerialName("organizer_id") val organizerId: Long,
    @SerialName("organizer_display_name") val organizerDisplayName: String,
    @SerialName("starts_at") val startsAt: String,
    @SerialName("ends_at") val endsAt: String,
    @SerialName("event_status") val eventStatus: Int,
    @SerialName("is_mine") val isMine: Boolean = false,
)

@Serializable
data class FacilityUsePlanItemDto(
    @SerialName("use_plan_id") val usePlanId: Long,
    @SerialName("facility_id") val facilityId: Long,
    @SerialName("facility_name") val facilityName: String,
    @SerialName("building_id") val buildingId: Long? = null,
    @SerialName("floor_number") val floorNumber: Int? = null,
    @SerialName("author_id") val authorId: Long,
    @SerialName("author_display_name") val authorDisplayName: String? = null,
    @SerialName("starts_at") val startsAt: String,
    @SerialName("ends_at") val endsAt: String,
    val comment: String,
    @SerialName("posted_at") val postedAt: String,
    @SerialName("is_mine") val isMine: Boolean = false,
)

@Serializable
data class FloorScheduleResponse(
    val events: List<FloorEventItemDto> = emptyList(),
    @SerialName("use_plans") val usePlans: List<FacilityUsePlanItemDto> = emptyList(),
)

@Serializable
data class SelectCongestionRequest(
    val level: Int,
)

@Serializable
data class CreateFacilityUsePlanRequest(
    @SerialName("facility_id") val facilityId: Long,
    @SerialName("starts_at") val startsAt: String,
    @SerialName("ends_at") val endsAt: String,
    val comment: String,
)

/** 混雑度の選択肢(1=空いている・2=やや混雑・3=混雑、マイグレーション 0009)。 */
enum class CongestionLevelOption(val code: Int, val label: String) {
    EMPTY(1, "空いている"),
    MODERATE(2, "やや混雑"),
    CROWDED(3, "混雑"),
}

/** ひとことの最大文字数(facility_use_plans.comment VARCHAR(50))。 */
const val USE_PLAN_COMMENT_MAX_LENGTH = 50
