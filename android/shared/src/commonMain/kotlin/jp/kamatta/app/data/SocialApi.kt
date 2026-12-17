package jp.kamatta.app.data

import io.ktor.client.HttpClient
import io.ktor.client.call.body
import io.ktor.client.request.get
import io.ktor.client.request.header
import io.ktor.client.request.parameter
import io.ktor.client.request.patch
import io.ktor.client.request.post
import io.ktor.client.request.put
import io.ktor.client.request.setBody
import io.ktor.client.statement.HttpResponse
import io.ktor.http.ContentType
import io.ktor.http.HttpHeaders
import io.ktor.http.contentType
import io.ktor.http.isSuccess

/** sd19・sd20・sd21・sd22・sd16・sd06 が呼ぶ交流 API クライアント。 */
interface SocialApi {
    suspend fun getOwnProfile(token: String, limit: Int = 20, offset: Int = 0): OwnProfileResponse
    suspend fun getOwnSharedPosts(
        token: String,
        limit: Int = 20,
        offset: Int = 0,
    ): SharedPostsResponse
    suspend fun editPost(token: String, postId: Long, body: String): PostItem
    suspend fun togglePinPost(token: String, postId: Long): PinPostResponse
    suspend fun getEditableProfile(token: String): EditableProfileResponse
    suspend fun issueProfileImageUploadUrl(token: String, spec: UploadFileSpec): IssuedUploadUrl
    suspend fun uploadBinary(uploadUrl: String, contentType: String, bytes: ByteArray)
    suspend fun updateProfile(token: String, request: UpdateProfileRequest): UserProfileDetail
    suspend fun getFollows(
        token: String,
        userId: Long,
        tab: String,
        query: String? = null,
        filter: PostFilter = PostFilter(),
        limit: Int = 50,
        offset: Int = 0,
    ): FollowListResponse
    suspend fun getUserProfile(
        token: String,
        userId: Long,
        limit: Int = 20,
        offset: Int = 0,
    ): OtherUserProfileResponse
    suspend fun toggleFollow(token: String, userId: Long): FollowToggleResponse
    suspend fun toggleUserNotification(token: String, userId: Long): UserNotificationToggleResponse
    suspend fun getNotifications(
        token: String,
        filter: String = "all",
        limit: Int = 50,
        offset: Int = 0,
    ): NotificationListResponse
    suspend fun getReportTarget(
        token: String,
        targetType: String,
        targetId: Long,
    ): ReportTargetPreview
    suspend fun createReport(token: String, request: CreateReportRequest): CreateReportResponse
}

class HttpSocialApi(
    private val baseUrl: String,
    private val client: HttpClient = HttpAccountApi.defaultClient(),
) : SocialApi {
    private val root = baseUrl.trimEnd('/')

    override suspend fun getOwnProfile(
        token: String,
        limit: Int,
        offset: Int,
    ): OwnProfileResponse {
        val res = client.get("$root/profile/me") {
            header(HttpHeaders.Authorization, "Bearer $token")
            parameter("limit", limit)
            parameter("offset", offset)
        }
        return parseOrThrow(res)
    }

    override suspend fun getOwnSharedPosts(
        token: String,
        limit: Int,
        offset: Int,
    ): SharedPostsResponse {
        val res = client.get("$root/profile/me/shares") {
            header(HttpHeaders.Authorization, "Bearer $token")
            parameter("limit", limit)
            parameter("offset", offset)
        }
        return parseOrThrow(res)
    }

    override suspend fun editPost(token: String, postId: Long, body: String): PostItem {
        val res = client.patch("$root/posts/$postId") {
            header(HttpHeaders.Authorization, "Bearer $token")
            contentType(ContentType.Application.Json)
            setBody(EditPostRequest(body))
        }
        return parseOrThrow(res)
    }

    override suspend fun togglePinPost(token: String, postId: Long): PinPostResponse {
        val res = client.post("$root/posts/$postId/pin") {
            header(HttpHeaders.Authorization, "Bearer $token")
        }
        return parseOrThrow(res)
    }

    override suspend fun getEditableProfile(token: String): EditableProfileResponse {
        val res = client.get("$root/profile/me/edit") {
            header(HttpHeaders.Authorization, "Bearer $token")
        }
        return parseOrThrow(res)
    }

    override suspend fun issueProfileImageUploadUrl(
        token: String,
        spec: UploadFileSpec,
    ): IssuedUploadUrl {
        val res = client.post("$root/profile/me/media/upload-url") {
            header(HttpHeaders.Authorization, "Bearer $token")
            contentType(ContentType.Application.Json)
            setBody(spec)
        }
        return parseOrThrow(res)
    }

    override suspend fun uploadBinary(uploadUrl: String, contentType: String, bytes: ByteArray) {
        val resolved = resolveUrl(uploadUrl)
        val parsedType = runCatching { ContentType.parse(contentType) }
            .getOrDefault(ContentType.Application.OctetStream)
        val res = client.put(resolved) {
            contentType(parsedType)
            setBody(bytes)
        }
        if (!res.status.isSuccess()) {
            val errMsg = runCatching { res.body<ErrorResponse>().error }.getOrNull()
                ?: "アップロード失敗 (HTTP ${res.status.value})"
            throw ApiException(res.status.value, errMsg)
        }
    }

    override suspend fun updateProfile(
        token: String,
        request: UpdateProfileRequest,
    ): UserProfileDetail {
        val res = client.patch("$root/profile/me") {
            header(HttpHeaders.Authorization, "Bearer $token")
            contentType(ContentType.Application.Json)
            setBody(request)
        }
        return parseOrThrow(res)
    }

    override suspend fun getFollows(
        token: String,
        userId: Long,
        tab: String,
        query: String?,
        filter: PostFilter,
        limit: Int,
        offset: Int,
    ): FollowListResponse {
        val res = client.get("$root/users/$userId/follows") {
            header(HttpHeaders.Authorization, "Bearer $token")
            parameter("tab", tab)
            query?.takeIf { it.isNotBlank() }?.let { parameter("q", it) }
            filter.college?.let { parameter("college", it) }
            filter.departmentId?.let { parameter("department_id", it) }
            filter.grade?.let { parameter("grade", it) }
            parameter("limit", limit)
            parameter("offset", offset)
        }
        return parseOrThrow(res)
    }

    override suspend fun getUserProfile(
        token: String,
        userId: Long,
        limit: Int,
        offset: Int,
    ): OtherUserProfileResponse {
        val res = client.get("$root/users/$userId/profile") {
            header(HttpHeaders.Authorization, "Bearer $token")
            parameter("limit", limit)
            parameter("offset", offset)
        }
        return parseOrThrow(res)
    }

    override suspend fun toggleFollow(token: String, userId: Long): FollowToggleResponse {
        val res = client.post("$root/users/$userId/follow") {
            header(HttpHeaders.Authorization, "Bearer $token")
        }
        return parseOrThrow(res)
    }

    override suspend fun toggleUserNotification(
        token: String,
        userId: Long,
    ): UserNotificationToggleResponse {
        val res = client.post("$root/users/$userId/notification") {
            header(HttpHeaders.Authorization, "Bearer $token")
        }
        return parseOrThrow(res)
    }

    override suspend fun getNotifications(
        token: String,
        filter: String,
        limit: Int,
        offset: Int,
    ): NotificationListResponse {
        val res = client.get("$root/notifications") {
            header(HttpHeaders.Authorization, "Bearer $token")
            parameter("filter", filter)
            parameter("limit", limit)
            parameter("offset", offset)
        }
        return parseOrThrow(res)
    }

    override suspend fun getReportTarget(
        token: String,
        targetType: String,
        targetId: Long,
    ): ReportTargetPreview {
        val res = client.get("$root/reports/target") {
            header(HttpHeaders.Authorization, "Bearer $token")
            parameter("target_type", targetType)
            parameter("target_id", targetId)
        }
        return parseOrThrow(res)
    }

    override suspend fun createReport(
        token: String,
        request: CreateReportRequest,
    ): CreateReportResponse {
        val res = client.post("$root/reports") {
            header(HttpHeaders.Authorization, "Bearer $token")
            contentType(ContentType.Application.Json)
            setBody(request)
        }
        return parseOrThrow(res)
    }

    private fun resolveUrl(raw: String): String =
        if (raw.startsWith("http://") || raw.startsWith("https://")) {
            raw
        } else {
            "$root/${raw.trimStart('/')}"
        }

    private suspend inline fun <reified T> parseOrThrow(response: HttpResponse): T {
        if (response.status.isSuccess()) {
            return response.body()
        }
        val errMsg = runCatching { response.body<ErrorResponse>().error }.getOrNull()
            ?: "HTTP ${response.status.value}"
        throw ApiException(response.status.value, errMsg)
    }
}
