package jp.kamatta.app.data

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

/**
 * backend の sd17 DM一覧・sd18 DMトーク API に対応する JSON 型(snake_case)。
 * backend/src/domain/dm.rs と形を合わせる。
 */

@Serializable
data class DmPartner(
    @SerialName("user_id") val userId: Long,
    @SerialName("display_name") val displayName: String,
    @SerialName("user_type") val userType: String,
    @SerialName("icon_url") val iconUrl: String? = null,
    @SerialName("is_deleted") val isDeleted: Boolean = false,
    // 停止中かどうかは backend が返さない(管理者の処分は他の利用者に見せない: product-specs/投稿とDM.md)
    @SerialName("can_send") val canSend: Boolean = true,
) {
    val isStaff: Boolean
        get() = userType == "staff"

    /** 名前の横に出す印。退会済みはそう出し、それ以外で送れない相手は「送信できない相手」とだけ出す。 */
    fun inactiveStatusLabel(): String? = when {
        isDeleted -> "退会済み"
        !canSend -> "送信できない相手"
        else -> null
    }
}

@Serializable
data class DmRoomSummary(
    @SerialName("room_id") val roomId: Long,
    val partner: DmPartner,
    @SerialName("last_message_body") val lastMessageBody: String? = null,
    @SerialName("last_message_media_kind") val lastMessageMediaKind: String? = null,
    @SerialName("last_message_at") val lastMessageAt: String? = null,
    @SerialName("last_message_sender_id") val lastMessageSenderId: Long? = null,
    @SerialName("unread_count") val unreadCount: Long = 0,
) {
    fun previewText(): String = when {
        !lastMessageBody.isNullOrBlank() -> lastMessageBody
        lastMessageMediaKind == "photo" -> "写真を送信しました"
        lastMessageMediaKind == "video" -> "動画を送信しました"
        else -> "メッセージはまだありません"
    }
}

@Serializable
data class DmRoomListResponse(
    val rooms: List<DmRoomSummary> = emptyList(),
    @SerialName("has_unread_dm") val hasUnreadDm: Boolean = false,
)

@Serializable
data class OpenDmRoomRequest(
    @SerialName("partner_user_id") val partnerUserId: Long,
)

@Serializable
data class OpenDmRoomResponse(
    @SerialName("room_id") val roomId: Long,
    val partner: DmPartner,
    val created: Boolean = false,
)

@Serializable
data class DmMediaItem(
    @SerialName("sort_order") val sortOrder: Int,
    @SerialName("file_kind") val fileKind: String,
    val url: String,
)

@Serializable
data class DmMessageItem(
    @SerialName("message_id") val messageId: Long,
    @SerialName("room_id") val roomId: Long,
    @SerialName("sender_id") val senderId: Long,
    @SerialName("is_mine") val isMine: Boolean = false,
    val body: String? = null,
    @SerialName("sent_at") val sentAt: String,
    @SerialName("is_read") val isRead: Boolean = false,
    val media: List<DmMediaItem> = emptyList(),
)

@Serializable
data class DmMessagesResponse(
    @SerialName("room_id") val roomId: Long,
    val partner: DmPartner,
    val messages: List<DmMessageItem> = emptyList(),
    @SerialName("has_more") val hasMore: Boolean = false,
)

@Serializable
data class SendDmMediaInput(
    @SerialName("file_kind") val fileKind: String,
    @SerialName("storage_paths") val storagePaths: List<String>,
)

@Serializable
data class SendDmRequest(
    val body: String? = null,
    val media: SendDmMediaInput? = null,
)
