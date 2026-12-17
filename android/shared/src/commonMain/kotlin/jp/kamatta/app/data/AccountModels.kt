package jp.kamatta.app.data

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

/**
 * backend の sd01・sd02・sd23 API に対応する JSON 型(snake_case)。
 * backend/src/domain/{auth,settings,notification_setting}.rs と形を合わせる。
 */

@Serializable
data class SessionCheckResponse(
    val status: String,
    @SerialName("user_id") val userId: Long? = null,
)

@Serializable
data class IdTokenRequest(
    @SerialName("id_token") val idToken: String,
)

@Serializable
data class LoginResponse(
    val status: String,
    @SerialName("user_id") val userId: Long? = null,
    val token: String? = null,
    @SerialName("expires_at") val expiresAt: String? = null,
)

@Serializable
data class RegisterCheckResponse(
    val status: String,
    @SerialName("user_type") val userType: String? = null,
    @SerialName("student_number") val studentNumber: String? = null,
    @SerialName("deleted_at") val deletedAt: String? = null,
    @SerialName("restore_deadline") val restoreDeadline: String? = null,
)

@Serializable
data class RegisterChoiceRequest(
    @SerialName("id_token") val idToken: String,
    val choice: String,
)

@Serializable
data class RegisterResponse(
    val status: String,
    @SerialName("user_id") val userId: Long? = null,
    val token: String? = null,
    @SerialName("expires_at") val expiresAt: String? = null,
    @SerialName("deleted_at") val deletedAt: String? = null,
    @SerialName("restore_deadline") val restoreDeadline: String? = null,
)

@Serializable
data class UserSettingsResponse(
    @SerialName("user_id") val userId: Long,
    @SerialName("display_name") val displayName: String,
    @SerialName("user_type") val userType: String,
    val college: String? = null,
    @SerialName("department_name") val departmentName: String? = null,
    val grade: Int? = null,
    val email: String,
    @SerialName("notify_on") val notifyOn: Boolean,
    @SerialName("disabled_notification_kinds") val disabledNotificationKinds: List<Int> = emptyList(),
)

@Serializable
data class UpdateNotifyOnRequest(
    @SerialName("notify_on") val notifyOn: Boolean,
)

@Serializable
data class UpdateNotifyOnResponse(
    @SerialName("notify_on") val notifyOn: Boolean,
)

@Serializable
data class UpdateNotificationKindRequest(
    val enabled: Boolean,
)

@Serializable
data class UpdateNotificationKindResponse(
    val kind: Int,
    val enabled: Boolean,
)

@Serializable
data class StatusResponse(
    val status: String,
)

@Serializable
data class ErrorResponse(
    val error: String,
)

/**
 * 通知種別 1〜9(product-specs/通知.md、fragment_settings.xml の並び順と文言に一致)。
 */
enum class NotificationKind(val code: Int, val label: String) {
    LIKE(1, "いいね"),
    SHARE(2, "共有"),
    REPLY(3, "返信"),
    FOLLOW(4, "フォロー"),
    NEW_POST_OR_EVENT(5, "新しい投稿・イベント（ベルをオンにした人）"),
    EVENT_PARTICIPATION(6, "イベントへの参加・取り消し"),
    EVENT_CHAT(7, "イベントチャット"),
    EVENT_DAY_BEFORE(8, "前日のお知らせ"),
    DIRECT_MESSAGE(9, "DM"),
}

/** 開発用 ID トークン文字列(`dev:<sub>:<email>`, ADR-0060)を組み立てる。 */
fun buildDevIdToken(sub: String, email: String): String =
    "dev:${sub.trim()}:${email.trim()}"
