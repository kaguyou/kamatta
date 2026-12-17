package jp.kamatta.app.data

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

/** 予定の入力上限(`backend/src/domain/calendar.rs` と一致)。 */
const val SCHEDULE_TITLE_MAX_LENGTH = 255
const val SCHEDULE_PLACE_MAX_LENGTH = 255
const val SCHEDULE_MEMO_MAX_LENGTH = 200

/** 固定 6 カテゴリの定義(ADR-0029・`docs/product-specs/予定.md`)。 */
enum class ScheduleCategoryOption(val code: Int, val label: String) {
    CLASS(1, "授業"),
    ASSIGNMENT(2, "課題・試験"),
    EVENT(3, "イベント"),
    PART_TIME(4, "バイト"),
    PRIVATE(5, "プライベート"),
    OTHER(6, "その他"),
    ;

    companion object {
        fun fromCode(code: Int): ScheduleCategoryOption =
            entries.firstOrNull { it.code == code } ?: OTHER
    }
}

/** ユーザー予定 1 件(`backend/src/domain/calendar.rs` の `UserScheduleItem` に一致)。 */
@Serializable
data class UserScheduleItemDto(
    @SerialName("schedule_id") val scheduleId: Long,
    @SerialName("user_id") val userId: Long,
    val title: String,
    val category: Int,
    @SerialName("category_label") val categoryLabel: String,
    @SerialName("starts_at") val startsAt: String,
    @SerialName("ends_at") val endsAt: String,
    @SerialName("all_day") val allDay: Boolean,
    val place: String? = null,
    val memo: String? = null,
)

/** カレンダーに表示するイベント 1 件(`backend/src/domain/calendar.rs` の `CalendarEventItem` に一致)。 */
@Serializable
data class CalendarEventItemDto(
    @SerialName("event_id") val eventId: Long,
    @SerialName("event_title") val eventTitle: String,
    @SerialName("organizer_id") val organizerId: Long,
    @SerialName("organizer_display_name") val organizerDisplayName: String,
    @SerialName("starts_at") val startsAt: String,
    @SerialName("ends_at") val endsAt: String,
    @SerialName("venue_type") val venueType: Int,
    @SerialName("facility_id") val facilityId: Long? = null,
    val place: String,
    @SerialName("event_status") val eventStatus: Int,
    @SerialName("cancel_reason") val cancelReason: String? = null,
    @SerialName("is_participating") val isParticipating: Boolean,
    @SerialName("is_mine") val isMine: Boolean,
)

@Serializable
data class PersonalCalendarResponse(
    val schedules: List<UserScheduleItemDto>,
    val events: List<CalendarEventItemDto>,
)

@Serializable
data class AllCalendarResponse(
    val events: List<CalendarEventItemDto>,
)

@Serializable
data class UpsertScheduleRequest(
    val title: String,
    val category: Int,
    @SerialName("starts_at") val startsAt: String,
    @SerialName("ends_at") val endsAt: String,
    @SerialName("all_day") val allDay: Boolean,
    val place: String? = null,
    val memo: String? = null,
)

@Serializable
data class DeleteScheduleOutcomeDto(
    @SerialName("schedule_id") val scheduleId: Long,
    val deleted: Boolean,
)
