package jp.kamatta.app.data

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

/** sd03・sd10 のタイムライン絞り込み条件(product-specs/アカウントと設定.md: カレッジ・学科・学年)。 */
data class PostFilter(
    val college: String? = null,
    val departmentId: Long? = null,
    val departmentName: String? = null,
    val grade: Int? = null,
) {
    val isActive: Boolean
        get() = college != null || departmentId != null || grade != null

    fun summaryLabel(): String {
        val parts = buildList {
            college?.let { add(it) }
            departmentName?.let { add(it) }
            grade?.let { add("${it}年") }
        }
        return parts.joinToString(" / ")
    }
}

@Serializable
data class DepartmentItem(
    @SerialName("department_id") val departmentId: Long,
    val college: String,
    @SerialName("department_name") val departmentName: String,
)

@Serializable
data class DepartmentsResponse(
    val departments: List<DepartmentItem>,
    val grades: List<Int> = listOf(1, 2, 3, 4),
)

@Serializable
data class PostAuthor(
    @SerialName("user_id") val userId: Long,
    @SerialName("display_name") val displayName: String,
    @SerialName("user_type") val userType: String,
    val college: String? = null,
    @SerialName("department_name") val departmentName: String? = null,
    val grade: Int? = null,
    @SerialName("icon_url") val iconUrl: String? = null,
) {
    val isStaff: Boolean
        get() = userType == "staff"

    fun affiliationSubtitle(): String? {
        if (isStaff) return "教職員"
        val parts = buildList {
            departmentName?.let { add(it) }
            grade?.let { add("${it}年") }
        }
        return parts.joinToString(" ").takeIf { it.isNotEmpty() }
    }
}

@Serializable
data class PostMediaItem(
    @SerialName("sort_order") val sortOrder: Int,
    @SerialName("file_kind") val fileKind: String,
    val url: String,
)

@Serializable
data class PollOptionItem(
    @SerialName("sort_order") val sortOrder: Int,
    @SerialName("option_text") val optionText: String,
    @SerialName("vote_count") val voteCount: Long,
)

@Serializable
data class PostPoll(
    val options: List<PollOptionItem>,
    @SerialName("total_votes") val totalVotes: Long,
    @SerialName("my_vote") val myVote: Int? = null,
)

@Serializable
data class PostItem(
    @SerialName("post_id") val postId: Long,
    @SerialName("reply_to_id") val replyToId: Long? = null,
    val author: PostAuthor,
    val body: String,
    val place: String? = null,
    val visibility: String,
    @SerialName("visibility_department_ids") val visibilityDepartmentIds: List<Long> = emptyList(),
    @SerialName("posted_at") val postedAt: String,
    @SerialName("updated_at") val updatedAt: String? = null,
    @SerialName("is_edited") val isEdited: Boolean = false,
    @SerialName("is_pinned") val isPinned: Boolean = false,
    @SerialName("like_count") val likeCount: Int = 0,
    @SerialName("share_count") val shareCount: Int = 0,
    @SerialName("comment_count") val commentCount: Long = 0,
    @SerialName("liked_by_me") val likedByMe: Boolean = false,
    @SerialName("shared_by_me") val sharedByMe: Boolean = false,
    @SerialName("can_delete") val canDelete: Boolean = false,
    @SerialName("shared_by_display_name") val sharedByDisplayName: String? = null,
    val media: List<PostMediaItem> = emptyList(),
    val poll: PostPoll? = null,
)

@Serializable
data class TimelineResponse(
    val posts: List<PostItem>,
    @SerialName("has_unread_dm") val hasUnreadDm: Boolean = false,
)

@Serializable
data class FollowingTimelineResponse(
    val posts: List<PostItem>,
)

@Serializable
data class PostDetailResponse(
    val post: PostItem,
    val comments: List<PostItem>,
)

@Serializable
data class PostCountResponse(
    val count: Long,
)

@Serializable
data class DraftItem(
    @SerialName("post_id") val postId: Long,
    val body: String,
    val place: String? = null,
    val visibility: String,
    @SerialName("visibility_department_ids") val visibilityDepartmentIds: List<Long> = emptyList(),
    @SerialName("poll_options") val pollOptions: List<String> = emptyList(),
    @SerialName("saved_at") val savedAt: String,
)

@Serializable
data class DraftListResponse(
    val drafts: List<DraftItem>,
)

@Serializable
data class SaveDraftRequest(
    @SerialName("draft_id") val draftId: Long? = null,
    val body: String,
    val visibility: String,
    @SerialName("department_ids") val departmentIds: List<Long> = emptyList(),
    val place: String? = null,
    @SerialName("poll_options") val pollOptions: List<String> = emptyList(),
)

@Serializable
data class UploadFileSpec(
    @SerialName("content_type") val contentType: String,
    @SerialName("size_bytes") val sizeBytes: Long,
)

@Serializable
data class UploadUrlsRequest(
    @SerialName("file_kind") val fileKind: String,
    val files: List<UploadFileSpec>,
)

@Serializable
data class IssuedUploadUrl(
    @SerialName("upload_url") val uploadUrl: String,
    @SerialName("storage_path") val storagePath: String,
    val method: String,
    @SerialName("content_type") val contentType: String,
    @SerialName("expires_in_secs") val expiresInSecs: Long,
)

@Serializable
data class UploadUrlsResponse(
    val uploads: List<IssuedUploadUrl>,
)

@Serializable
data class PostMediaRequest(
    @SerialName("file_kind") val fileKind: String,
    @SerialName("storage_paths") val storagePaths: List<String>,
)

@Serializable
data class CreatePostRequest(
    @SerialName("draft_id") val draftId: Long? = null,
    val body: String,
    val visibility: String,
    @SerialName("department_ids") val departmentIds: List<Long> = emptyList(),
    val place: String? = null,
    val media: PostMediaRequest? = null,
    @SerialName("poll_options") val pollOptions: List<String> = emptyList(),
)

@Serializable
data class CreateCommentRequest(
    val body: String,
)

@Serializable
data class LikeToggleResponse(
    @SerialName("post_id") val postId: Long,
    val liked: Boolean,
    @SerialName("like_count") val likeCount: Int,
)

@Serializable
data class ShareToggleResponse(
    @SerialName("post_id") val postId: Long,
    val shared: Boolean,
    @SerialName("share_count") val shareCount: Int,
)

@Serializable
data class PollVoteRequest(
    @SerialName("sort_order") val sortOrder: Int,
)

@Serializable
data class PollVoteResponse(
    @SerialName("post_id") val postId: Long,
    @SerialName("already_voted") val alreadyVoted: Boolean,
    val poll: PostPoll,
)

@Serializable
data class DeletePostResponse(
    @SerialName("post_id") val postId: Long,
    val status: String,
)
