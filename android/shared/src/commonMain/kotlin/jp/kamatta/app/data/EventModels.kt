package jp.kamatta.app.data

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

/** sd07 イベント一覧の並び順。 */
enum class EventSortOption(val apiValue: String, val label: String) {
    SOONEST("soonest", "開催が近い順"),
    POPULAR("popular", "人気順"),
}

/** sd09 開催形式(product-specs/イベント.md)。 */
enum class EventVenueTypeOption(val apiValue: String, val label: String) {
    ON_CAMPUS("on_campus", "学内"),
    OFF_CAMPUS("off_campus", "学外"),
    ONLINE("online", "オンライン"),
    ;

    companion object {
        fun fromApi(value: String): EventVenueTypeOption =
            entries.firstOrNull { it.apiValue == value } ?: ON_CAMPUS
    }
}

@Serializable
data class EventListItemDto(
    @SerialName("event_id") val eventId: Long,
    @SerialName("organizer_id") val organizerId: Long,
    @SerialName("organizer_display_name") val organizerDisplayName: String,
    val title: String,
    @SerialName("cover_image_url") val coverImageUrl: String? = null,
    @SerialName("starts_at") val startsAt: String,
    @SerialName("ends_at") val endsAt: String,
    @SerialName("doors_open_at") val doorsOpenAt: String? = null,
    @SerialName("venue_type") val venueType: String,
    @SerialName("facility_id") val facilityId: Long? = null,
    @SerialName("facility_name") val facilityName: String? = null,
    @SerialName("building_id") val buildingId: Long? = null,
    @SerialName("building_name") val buildingName: String? = null,
    @SerialName("floor_number") val floorNumber: Int? = null,
    val place: String? = null,
    val visibility: String,
    @SerialName("visibility_department_ids") val visibilityDepartmentIds: List<Long> = emptyList(),
    @SerialName("has_capacity") val hasCapacity: Boolean = false,
    val capacity: Int? = null,
    @SerialName("entry_deadline") val entryDeadline: String? = null,
    val description: String? = null,
    @SerialName("event_status") val eventStatus: String = "scheduled",
    @SerialName("cancel_reason") val cancelReason: String? = null,
    @SerialName("canceled_at") val canceledAt: String? = null,
    @SerialName("like_count") val likeCount: Int = 0,
    @SerialName("share_count") val shareCount: Int = 0,
    @SerialName("liked_by_me") val likedByMe: Boolean = false,
    @SerialName("shared_by_me") val sharedByMe: Boolean = false,
    @SerialName("participant_count") val participantCount: Long = 0,
    @SerialName("remaining_capacity") val remainingCapacity: Long? = null,
    @SerialName("my_participation_status") val myParticipationStatus: String? = null,
    @SerialName("is_organizer") val isOrganizer: Boolean = false,
    @SerialName("is_entry_closed") val isEntryClosed: Boolean = false,
    @SerialName("posted_at") val postedAt: String = "",
) {
    val isCanceled: Boolean get() = eventStatus == "canceled"

    fun venueSummary(): String = when (venueType) {
        "on_campus" -> buildString {
            buildingName?.let { append(it).append(" ") }
            floorNumber?.let { append("${it}F ") }
            append(facilityName ?: "学内施設")
        }.trim()
        "online" -> place ?: "オンライン"
        else -> place ?: "学外"
    }
}

@Serializable
data class EventListResponse(
    val events: List<EventListItemDto>,
)

@Serializable
data class EventCountResponse(
    val count: Long,
)

@Serializable
data class EventAnnouncementDto(
    @SerialName("announcement_id") val announcementId: Long,
    @SerialName("event_id") val eventId: Long,
    @SerialName("author_id") val authorId: Long,
    @SerialName("author_display_name") val authorDisplayName: String,
    val body: String,
    @SerialName("posted_at") val postedAt: String,
)

@Serializable
data class EventQuestionReplyDto(
    @SerialName("question_id") val questionId: Long,
    @SerialName("event_id") val eventId: Long,
    @SerialName("reply_to_id") val replyToId: Long,
    @SerialName("author_id") val authorId: Long,
    @SerialName("author_display_name") val authorDisplayName: String,
    @SerialName("is_organizer") val isOrganizer: Boolean = false,
    val body: String,
    @SerialName("posted_at") val postedAt: String,
    @SerialName("can_delete") val canDelete: Boolean = false,
    @SerialName("is_mine") val isMine: Boolean = false,
)

@Serializable
data class EventQuestionDto(
    @SerialName("question_id") val questionId: Long,
    @SerialName("event_id") val eventId: Long,
    @SerialName("author_id") val authorId: Long,
    @SerialName("author_display_name") val authorDisplayName: String,
    val body: String,
    @SerialName("posted_at") val postedAt: String,
    @SerialName("can_delete") val canDelete: Boolean = false,
    @SerialName("can_reply") val canReply: Boolean = false,
    val replies: List<EventQuestionReplyDto> = emptyList(),
    @SerialName("is_mine") val isMine: Boolean = false,
)

@Serializable
data class EventDetailDto(
    @SerialName("event_id") val eventId: Long,
    @SerialName("organizer_id") val organizerId: Long,
    @SerialName("organizer_display_name") val organizerDisplayName: String,
    val title: String,
    @SerialName("cover_image_url") val coverImageUrl: String? = null,
    @SerialName("has_cover_image") val hasCoverImage: Boolean = false,
    @SerialName("starts_at") val startsAt: String,
    @SerialName("ends_at") val endsAt: String,
    @SerialName("doors_open_at") val doorsOpenAt: String? = null,
    @SerialName("venue_type") val venueType: String,
    @SerialName("facility_id") val facilityId: Long? = null,
    @SerialName("facility_name") val facilityName: String? = null,
    @SerialName("building_id") val buildingId: Long? = null,
    @SerialName("building_name") val buildingName: String? = null,
    @SerialName("floor_number") val floorNumber: Int? = null,
    val place: String? = null,
    val visibility: String,
    @SerialName("visibility_department_ids") val visibilityDepartmentIds: List<Long> = emptyList(),
    @SerialName("has_capacity") val hasCapacity: Boolean = false,
    val capacity: Int? = null,
    @SerialName("entry_deadline") val entryDeadline: String? = null,
    val description: String? = null,
    @SerialName("event_status") val eventStatus: String = "scheduled",
    @SerialName("cancel_reason") val cancelReason: String? = null,
    @SerialName("canceled_at") val canceledAt: String? = null,
    @SerialName("like_count") val likeCount: Int = 0,
    @SerialName("share_count") val shareCount: Int = 0,
    @SerialName("liked_by_me") val likedByMe: Boolean = false,
    @SerialName("shared_by_me") val sharedByMe: Boolean = false,
    @SerialName("participant_count") val participantCount: Long = 0,
    @SerialName("remaining_capacity") val remainingCapacity: Long? = null,
    @SerialName("my_participation_status") val myParticipationStatus: String? = null,
    @SerialName("is_organizer") val isOrganizer: Boolean = false,
    @SerialName("is_entry_closed") val isEntryClosed: Boolean = false,
    @SerialName("posted_at") val postedAt: String = "",
    val announcements: List<EventAnnouncementDto> = emptyList(),
    val questions: List<EventQuestionDto> = emptyList(),
    @SerialName("unanswered_question_count") val unansweredQuestionCount: Long = 0,
) {
    val isCanceled: Boolean get() = eventStatus == "canceled"
    val isParticipating: Boolean get() = myParticipationStatus == "participating"

    fun venueSummary(): String = when (venueType) {
        "on_campus" -> buildString {
            buildingName?.let { append(it).append(" ") }
            floorNumber?.let { append("${it}F ") }
            append(facilityName ?: "学内施設")
        }.trim()
        "online" -> place ?: "オンライン"
        else -> place ?: "学外"
    }
}

@Serializable
data class CreateEventRequest(
    val title: String,
    @SerialName("organizer_display_name") val organizerDisplayName: String? = null,
    @SerialName("cover_image_path") val coverImagePath: String? = null,
    @SerialName("starts_at") val startsAt: String,
    @SerialName("ends_at") val endsAt: String,
    @SerialName("doors_open_at") val doorsOpenAt: String? = null,
    @SerialName("venue_type") val venueType: String,
    @SerialName("facility_id") val facilityId: Long? = null,
    val place: String? = null,
    val visibility: String,
    @SerialName("department_ids") val departmentIds: List<Long> = emptyList(),
    @SerialName("has_capacity") val hasCapacity: Boolean,
    val capacity: Int? = null,
    @SerialName("entry_deadline") val entryDeadline: String? = null,
    val description: String? = null,
)

@Serializable
data class UpdateEventRequest(
    val title: String,
    @SerialName("organizer_display_name") val organizerDisplayName: String? = null,
    @SerialName("cover_image_path") val coverImagePath: String? = null,
    @SerialName("clear_cover_image") val clearCoverImage: Boolean = false,
    @SerialName("starts_at") val startsAt: String,
    @SerialName("ends_at") val endsAt: String,
    @SerialName("doors_open_at") val doorsOpenAt: String? = null,
    @SerialName("venue_type") val venueType: String,
    @SerialName("facility_id") val facilityId: Long? = null,
    val place: String? = null,
    val visibility: String,
    @SerialName("department_ids") val departmentIds: List<Long> = emptyList(),
    val capacity: Int? = null,
    @SerialName("entry_deadline") val entryDeadline: String? = null,
    val description: String? = null,
)

@Serializable
data class EventLikeToggleResponse(
    @SerialName("event_id") val eventId: Long,
    val liked: Boolean,
    @SerialName("like_count") val likeCount: Int,
)

@Serializable
data class EventShareToggleResponse(
    @SerialName("event_id") val eventId: Long,
    val shared: Boolean,
    @SerialName("share_count") val shareCount: Int,
)

@Serializable
data class EventJoinResponse(
    @SerialName("event_id") val eventId: Long,
    val joined: Boolean,
    @SerialName("already_joined") val alreadyJoined: Boolean,
    @SerialName("participant_count") val participantCount: Long,
    @SerialName("remaining_capacity") val remainingCapacity: Long? = null,
)

@Serializable
data class EventCancelParticipationResponse(
    @SerialName("event_id") val eventId: Long,
    val canceled: Boolean,
    @SerialName("participant_count") val participantCount: Long,
    @SerialName("remaining_capacity") val remainingCapacity: Long? = null,
)

@Serializable
data class DeleteEventResponse(
    @SerialName("event_id") val eventId: Long,
    val status: String,
)

@Serializable
data class DeleteEventQuestionResponse(
    @SerialName("question_id") val questionId: Long,
    val status: String,
)

@Serializable
data class CancelEventRequest(
    @SerialName("cancel_reason") val cancelReason: String,
)

@Serializable
data class EventTextBodyRequest(
    val body: String,
)
