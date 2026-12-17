package jp.kamatta.app.data

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

/** sd19・sd20・sd22: プロフィール詳細(API 応答)。 */
@Serializable
data class UserProfileDetail(
    @SerialName("user_id") val userId: Long,
    @SerialName("display_name") val displayName: String,
    @SerialName("user_type") val userType: String,
    val college: String? = null,
    @SerialName("department_name") val departmentName: String? = null,
    val grade: Int? = null,
    val bio: String? = null,
    @SerialName("icon_url") val iconUrl: String? = null,
    @SerialName("header_url") val headerUrl: String? = null,
    @SerialName("post_count") val postCount: Long = 0,
    @SerialName("following_count") val followingCount: Int = 0,
    @SerialName("follower_count") val followerCount: Int = 0,
) {
    val isStaff: Boolean
        get() = userType == "staff"

    fun affiliationLabel(): String? {
        if (isStaff) return "教職員"
        val deptPart = listOfNotNull(college, departmentName).joinToString("・")
        val gradePart = grade?.let { "${it}年" }
        return listOfNotNull(deptPart.takeIf { it.isNotEmpty() }, gradePart)
            .joinToString(" ")
            .takeIf { it.isNotEmpty() }
    }
}

/** sd19-2〜9: 自分のプロフィールと自分の投稿一覧応答。 */
@Serializable
data class OwnProfileResponse(
    val profile: UserProfileDetail,
    val posts: List<PostItem> = emptyList(),
)

/** sd19-19〜24: 自分が共有した投稿一覧応答。 */
@Serializable
data class SharedPostsResponse(
    val posts: List<PostItem> = emptyList(),
)

/** sd19-28: 投稿本文編集リクエスト。 */
@Serializable
data class EditPostRequest(
    val body: String,
)

/** sd19-37〜41: 固定切り替え応答。 */
@Serializable
data class PinPostResponse(
    @SerialName("post_id") val postId: Long,
    @SerialName("is_pinned") val isPinned: Boolean,
)

/** sd20-2〜8: プロフィール編集画面の初期データ。 */
@Serializable
data class EditableProfileResponse(
    @SerialName("user_id") val userId: Long,
    @SerialName("display_name") val displayName: String,
    @SerialName("user_type") val userType: String,
    val college: String? = null,
    @SerialName("department_name") val departmentName: String? = null,
    val grade: Int? = null,
    val bio: String? = null,
    @SerialName("icon_url") val iconUrl: String? = null,
    @SerialName("icon_storage_path") val iconStoragePath: String? = null,
    @SerialName("header_url") val headerUrl: String? = null,
    @SerialName("header_storage_path") val headerStoragePath: String? = null,
    @SerialName("available_grades") val availableGrades: List<Int> = emptyList(),
) {
    val isStaff: Boolean
        get() = userType == "staff"
}

/** sd20-20: プロフィール更新リクエスト。 */
@Serializable
data class UpdateProfileRequest(
    @SerialName("display_name") val displayName: String,
    val grade: Int? = null,
    val bio: String? = null,
    @SerialName("icon_url") val iconUrl: String? = null,
    @SerialName("header_url") val headerUrl: String? = null,
)

/** sd21: フォロー一覧の 1 ユーザー分。 */
@Serializable
data class FollowUserItem(
    @SerialName("user_id") val userId: Long,
    @SerialName("display_name") val displayName: String,
    @SerialName("user_type") val userType: String,
    val college: String? = null,
    @SerialName("department_name") val departmentName: String? = null,
    val grade: Int? = null,
    @SerialName("icon_url") val iconUrl: String? = null,
    @SerialName("is_self") val isSelf: Boolean = false,
    @SerialName("is_following") val isFollowing: Boolean = false,
    @SerialName("is_followed_by") val isFollowedBy: Boolean = false,
    @SerialName("is_mutual") val isMutual: Boolean = false,
) {
    val isStaff: Boolean
        get() = userType == "staff"

    fun affiliationLabel(): String? {
        if (isStaff) return "教職員"
        val deptPart = listOfNotNull(college, departmentName).joinToString("・")
        val gradePart = grade?.let { "${it}年" }
        return listOfNotNull(deptPart.takeIf { it.isNotEmpty() }, gradePart)
            .joinToString(" ")
            .takeIf { it.isNotEmpty() }
    }
}

/** sd21-2〜27: フォロー一覧応答。 */
@Serializable
data class FollowListResponse(
    @SerialName("user_id") val userId: Long,
    @SerialName("display_name") val displayName: String,
    @SerialName("following_count") val followingCount: Int = 0,
    @SerialName("follower_count") val followerCount: Int = 0,
    val tab: String,
    val users: List<FollowUserItem> = emptyList(),
)

/** sd22-2〜19: 他ユーザーのプロフィール応答。 */
@Serializable
data class OtherUserProfileResponse(
    val profile: UserProfileDetail,
    @SerialName("is_self") val isSelf: Boolean = false,
    @SerialName("is_following") val isFollowing: Boolean = false,
    @SerialName("is_followed_by") val isFollowedBy: Boolean = false,
    @SerialName("notify_enabled") val notifyEnabled: Boolean = false,
    val posts: List<PostItem> = emptyList(),
)

/** sd21・sd22: フォロー切り替え応答。 */
@Serializable
data class FollowToggleResponse(
    @SerialName("user_id") val userId: Long,
    val following: Boolean,
    @SerialName("follower_count") val followerCount: Int,
)

/** sd22: 相手別通知(ベル)切り替え応答。 */
@Serializable
data class UserNotificationToggleResponse(
    @SerialName("user_id") val userId: Long,
    @SerialName("notify_enabled") val notifyEnabled: Boolean,
)

/** sd16: 通知を起こした相手の情報(ADR-0039)。 */
@Serializable
data class NotificationActor(
    @SerialName("user_id") val userId: Long,
    @SerialName("display_name") val displayName: String,
    @SerialName("user_type") val userType: String,
    @SerialName("icon_url") val iconUrl: String? = null,
) {
    val isStaff: Boolean
        get() = userType == "staff"
}

/** sd16: 通知 1 件。 */
@Serializable
data class NotificationItem(
    @SerialName("notification_id") val notificationId: Long,
    @SerialName("notification_kind") val notificationKind: Int,
    val detail: String,
    @SerialName("was_read") val wasRead: Boolean = false,
    @SerialName("created_at") val createdAt: String,
    val actor: NotificationActor? = null,
    @SerialName("post_id") val postId: Long? = null,
    @SerialName("target_post_id") val targetPostId: Long? = null,
    @SerialName("target_post_preview") val targetPostPreview: String? = null,
    @SerialName("reply_body") val replyBody: String? = null,
    @SerialName("event_id") val eventId: Long? = null,
    @SerialName("event_title") val eventTitle: String? = null,
)

/** sd16-2〜10: 通知一覧応答。 */
@Serializable
data class NotificationListResponse(
    val notifications: List<NotificationItem> = emptyList(),
    @SerialName("marked_read_count") val markedReadCount: Long = 0,
)

/** sd06: 通報対象の種類。 */
enum class ReportTargetKind(val apiValue: String, val headingLabel: String) {
    POST("post", "通報する投稿"),
    USER("user", "通報するユーザー"),
    EVENT("event", "通報するイベント"),
    QUESTION("question", "通報する質問・回答"),
    DIRECT_MESSAGE("direct_message", "通報するメッセージ"),
}

/** sd06: 通報理由の固定 7 択(product-specs/通報.md)。 */
enum class ReportReasonOption(val code: Int, val title: String, val description: String) {
    HARASSMENT(1, "嫌がらせ・誹謗中傷", "特定の人を攻撃・侮辱する内容"),
    PERSONAL_INFO_LEAK(2, "個人情報の晒し", "本人の同意なく氏名・連絡先・写真などを公開している"),
    INAPPROPRIATE(3, "不適切な表現", "暴力的・差別的など、学内SNSにふさわしくない内容"),
    SEXUAL_CONTENT(4, "性的なコンテンツ", "性的な文章・画像・リンクを含む"),
    IMPERSONATION(5, "なりすまし", "他の学生・教職員・団体のふりをしている"),
    SPAM(6, "スパム", "宣伝や同じ内容の繰り返し投稿"),
    OTHER(7, "その他", "上記に当てはまらない問題"),
    ;

    val requiresDetail: Boolean
        get() = this == OTHER
}

/** sd06-2〜15: 通報対象の要約応答。 */
@Serializable
data class ReportTargetPreview(
    @SerialName("target_type") val targetType: String,
    @SerialName("target_id") val targetId: Long,
    @SerialName("display_name") val displayName: String,
    @SerialName("user_type") val userType: String? = null,
    val summary: String,
    @SerialName("occurred_at") val occurredAt: String? = null,
    @SerialName("already_reported") val alreadyReported: Boolean = false,
)

/** sd06-20: 通報登録リクエスト。 */
@Serializable
data class CreateReportRequest(
    @SerialName("target_type") val targetType: String,
    @SerialName("target_id") val targetId: Long,
    val reason: Int,
    val detail: String? = null,
)

/** sd06-27: 通報登録応答。 */
@Serializable
data class CreateReportResponse(
    @SerialName("report_id") val reportId: Long,
    val status: String,
)
