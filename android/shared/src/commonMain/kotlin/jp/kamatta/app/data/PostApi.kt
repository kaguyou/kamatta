package jp.kamatta.app.data

import io.ktor.client.HttpClient
import io.ktor.client.call.body
import io.ktor.client.request.delete
import io.ktor.client.request.get
import io.ktor.client.request.header
import io.ktor.client.request.parameter
import io.ktor.client.request.post
import io.ktor.client.request.put
import io.ktor.client.request.setBody
import io.ktor.client.statement.HttpResponse
import io.ktor.http.ContentType
import io.ktor.http.HttpHeaders
import io.ktor.http.contentType
import io.ktor.http.isSuccess

/** sd03・sd04・sd05・sd10・sd39・sd41 が呼ぶ投稿 API クライアント。 */
interface PostApi {
    suspend fun getDepartments(token: String): DepartmentsResponse
    suspend fun getTimeline(
        token: String,
        filter: PostFilter = PostFilter(),
        limit: Int = 20,
        offset: Int = 0,
    ): TimelineResponse
    suspend fun getFollowingTimeline(
        token: String,
        filter: PostFilter = PostFilter(),
        limit: Int = 20,
        offset: Int = 0,
    ): FollowingTimelineResponse
    suspend fun getPostCount(
        token: String,
        tab: String = "all",
        filter: PostFilter = PostFilter(),
    ): PostCountResponse
    suspend fun getDrafts(token: String): DraftListResponse
    suspend fun saveDraft(token: String, request: SaveDraftRequest): DraftItem
    suspend fun issueUploadUrls(token: String, request: UploadUrlsRequest): UploadUrlsResponse
    suspend fun uploadBinary(uploadUrl: String, contentType: String, bytes: ByteArray)
    suspend fun createPost(token: String, request: CreatePostRequest): PostItem
    suspend fun getPostDetail(token: String, postId: Long): PostDetailResponse
    suspend fun createComment(token: String, postId: Long, body: String): PostItem
    suspend fun toggleLike(token: String, postId: Long): LikeToggleResponse
    suspend fun toggleShare(token: String, postId: Long): ShareToggleResponse
    suspend fun votePoll(token: String, postId: Long, sortOrder: Int): PollVoteResponse
    suspend fun deletePost(token: String, postId: Long): DeletePostResponse
}

class HttpPostApi(
    private val baseUrl: String,
    private val client: HttpClient = HttpAccountApi.defaultClient(),
) : PostApi {
    private val root = baseUrl.trimEnd('/')

    override suspend fun getDepartments(token: String): DepartmentsResponse {
        val res = client.get("$root/departments") {
            header(HttpHeaders.Authorization, "Bearer $token")
        }
        return parseOrThrow(res)
    }

    override suspend fun getTimeline(
        token: String,
        filter: PostFilter,
        limit: Int,
        offset: Int,
    ): TimelineResponse {
        val res = client.get("$root/posts") {
            header(HttpHeaders.Authorization, "Bearer $token")
            filter.college?.let { parameter("college", it) }
            filter.departmentId?.let { parameter("department_id", it) }
            filter.grade?.let { parameter("grade", it) }
            parameter("limit", limit)
            parameter("offset", offset)
        }
        return parseOrThrow(res)
    }

    override suspend fun getFollowingTimeline(
        token: String,
        filter: PostFilter,
        limit: Int,
        offset: Int,
    ): FollowingTimelineResponse {
        val res = client.get("$root/posts/following") {
            header(HttpHeaders.Authorization, "Bearer $token")
            filter.college?.let { parameter("college", it) }
            filter.departmentId?.let { parameter("department_id", it) }
            filter.grade?.let { parameter("grade", it) }
            parameter("limit", limit)
            parameter("offset", offset)
        }
        return parseOrThrow(res)
    }

    override suspend fun getPostCount(
        token: String,
        tab: String,
        filter: PostFilter,
    ): PostCountResponse {
        val res = client.get("$root/posts/count") {
            header(HttpHeaders.Authorization, "Bearer $token")
            parameter("tab", tab)
            filter.college?.let { parameter("college", it) }
            filter.departmentId?.let { parameter("department_id", it) }
            filter.grade?.let { parameter("grade", it) }
        }
        return parseOrThrow(res)
    }

    override suspend fun getDrafts(token: String): DraftListResponse {
        val res = client.get("$root/posts/drafts") {
            header(HttpHeaders.Authorization, "Bearer $token")
        }
        return parseOrThrow(res)
    }

    override suspend fun saveDraft(token: String, request: SaveDraftRequest): DraftItem {
        val res = client.post("$root/posts/drafts") {
            header(HttpHeaders.Authorization, "Bearer $token")
            contentType(ContentType.Application.Json)
            setBody(request)
        }
        return parseOrThrow(res)
    }

    override suspend fun issueUploadUrls(
        token: String,
        request: UploadUrlsRequest,
    ): UploadUrlsResponse {
        val res = client.post("$root/posts/media/upload-urls") {
            header(HttpHeaders.Authorization, "Bearer $token")
            contentType(ContentType.Application.Json)
            setBody(request)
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

    override suspend fun createPost(token: String, request: CreatePostRequest): PostItem {
        val res = client.post("$root/posts") {
            header(HttpHeaders.Authorization, "Bearer $token")
            contentType(ContentType.Application.Json)
            setBody(request)
        }
        return parseOrThrow(res)
    }

    override suspend fun getPostDetail(token: String, postId: Long): PostDetailResponse {
        val res = client.get("$root/posts/$postId") {
            header(HttpHeaders.Authorization, "Bearer $token")
        }
        return parseOrThrow(res)
    }

    override suspend fun createComment(token: String, postId: Long, body: String): PostItem {
        val res = client.post("$root/posts/$postId/comments") {
            header(HttpHeaders.Authorization, "Bearer $token")
            contentType(ContentType.Application.Json)
            setBody(CreateCommentRequest(body))
        }
        return parseOrThrow(res)
    }

    override suspend fun toggleLike(token: String, postId: Long): LikeToggleResponse {
        val res = client.post("$root/posts/$postId/like") {
            header(HttpHeaders.Authorization, "Bearer $token")
        }
        return parseOrThrow(res)
    }

    override suspend fun toggleShare(token: String, postId: Long): ShareToggleResponse {
        val res = client.post("$root/posts/$postId/share") {
            header(HttpHeaders.Authorization, "Bearer $token")
        }
        return parseOrThrow(res)
    }

    override suspend fun votePoll(token: String, postId: Long, sortOrder: Int): PollVoteResponse {
        val res = client.post("$root/posts/$postId/poll/vote") {
            header(HttpHeaders.Authorization, "Bearer $token")
            contentType(ContentType.Application.Json)
            setBody(PollVoteRequest(sortOrder))
        }
        return parseOrThrow(res)
    }

    override suspend fun deletePost(token: String, postId: Long): DeletePostResponse {
        val res = client.delete("$root/posts/$postId") {
            header(HttpHeaders.Authorization, "Bearer $token")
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
