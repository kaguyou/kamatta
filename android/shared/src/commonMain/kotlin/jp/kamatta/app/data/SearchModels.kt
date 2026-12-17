package jp.kamatta.app.data

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

/**
 * backend の sd15 検索 API に対応する JSON 型(snake_case)。
 * backend/src/domain/search.rs と形を合わせる。
 */

@Serializable
data class TrendingKeyword(
    val keyword: String,
    @SerialName("post_count") val postCount: Long = 0,
)

@Serializable
data class NextScheduleItem(
    val kind: String,
    val id: Long,
    val title: String,
    @SerialName("starts_at") val startsAt: String,
    @SerialName("ends_at") val endsAt: String,
    @SerialName("all_day") val allDay: Boolean = false,
    val category: Int? = null,
    val place: String? = null,
)

@Serializable
data class SearchDiscoverResponse(
    @SerialName("recent_keywords") val recentKeywords: List<String> = emptyList(),
    val trending: List<TrendingKeyword> = emptyList(),
    @SerialName("next_schedule") val nextSchedule: NextScheduleItem? = null,
)

@Serializable
data class SearchFacilityItem(
    @SerialName("facility_id") val facilityId: Long,
    @SerialName("facility_name") val facilityName: String,
    @SerialName("facility_kind") val facilityKind: Int,
    @SerialName("building_id") val buildingId: Long? = null,
    @SerialName("building_name") val buildingName: String? = null,
    @SerialName("floor_number") val floorNumber: Int? = null,
    val congestion: CongestionSummaryDto? = null,
    @SerialName("today_event_count") val todayEventCount: Long = 0,
) {
    fun locationLabel(): String = buildList {
        buildingName?.let { add(it) }
        floorNumber?.let { add("${it}F") }
    }.joinToString(" ").ifEmpty { "屋外" }
}

@Serializable
data class SearchUserItem(
    @SerialName("user_id") val userId: Long,
    @SerialName("display_name") val displayName: String,
    @SerialName("user_type") val userType: String,
    val college: String? = null,
    @SerialName("department_name") val departmentName: String? = null,
    val grade: Int? = null,
    val bio: String? = null,
    @SerialName("icon_url") val iconUrl: String? = null,
) {
    val isStaff: Boolean
        get() = userType == "staff"

    fun affiliationLabel(): String? {
        if (isStaff) return "教職員"
        val parts = buildList {
            college?.let { add(it) }
            departmentName?.let { add(it) }
            grade?.let { add("${it}年") }
        }
        return parts.joinToString(" / ").takeIf { it.isNotEmpty() }
    }
}

@Serializable
data class SearchEventItem(
    @SerialName("event_id") val eventId: Long,
    @SerialName("event_title") val eventTitle: String,
    @SerialName("organizer_id") val organizerId: Long,
    @SerialName("organizer_display_name") val organizerDisplayName: String,
    @SerialName("cover_image_url") val coverImageUrl: String? = null,
    @SerialName("starts_at") val startsAt: String,
    @SerialName("ends_at") val endsAt: String,
    @SerialName("venue_type") val venueType: Int,
    @SerialName("facility_name") val facilityName: String? = null,
    @SerialName("event_place") val eventPlace: String? = null,
    @SerialName("event_status") val eventStatus: Int,
    val visibility: String,
) {
    val isCanceled: Boolean
        get() = eventStatus == 2

    fun placeLabel(): String = facilityName ?: eventPlace ?: when (venueType) {
        3 -> "オンライン"
        else -> "場所未設定"
    }
}

@Serializable
data class SearchResponse(
    val keyword: String,
    val tab: String,
    val facilities: List<SearchFacilityItem> = emptyList(),
    val posts: List<PostItem> = emptyList(),
    val users: List<SearchUserItem> = emptyList(),
    val events: List<SearchEventItem> = emptyList(),
)

/** sd15 検索結果画面のタブ。 */
enum class SearchTab(val apiValue: String, val label: String) {
    POPULAR("popular", "人気"),
    LATEST("latest", "最新"),
    USERS("users", "ユーザー"),
    EVENTS("events", "イベント"),
}
