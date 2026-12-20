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

/** sd07・sd08・sd09・sd40 が呼ぶイベント API クライアント。 */
interface EventApi {
    suspend fun listEvents(
        token: String,
        sort: EventSortOption = EventSortOption.SOONEST,
        participatingOnly: Boolean = false,
        filter: PostFilter = PostFilter(),
        limit: Int = 20,
        offset: Int = 0,
    ): EventListResponse

    /** sd10-12〜14: 絞り込み条件に該当する公開範囲内のイベント件数を数える。 */
    suspend fun getEventCount(
        token: String,
        participatingOnly: Boolean = false,
        filter: PostFilter = PostFilter(),
    ): EventCountResponse

    /** sd19-10〜18: 自分のプロフィールのイベントタブ(主催・参加中イベント一覧)。 */
    suspend fun listOwnEvents(
        token: String,
        limit: Int = 20,
        offset: Int = 0,
    ): EventListResponse

    /** sd22-20〜25: 指定ユーザーのイベントタブ(公開範囲内の主催・参加中イベント一覧)。 */
    suspend fun listUserEvents(
        token: String,
        userId: Long,
        limit: Int = 20,
        offset: Int = 0,
    ): EventListResponse

    suspend fun getEventDetail(token: String, eventId: Long): EventDetailDto
    suspend fun issueCoverUploadUrl(token: String, spec: UploadFileSpec): IssuedUploadUrl
    suspend fun uploadBinary(uploadUrl: String, contentType: String, bytes: ByteArray)
    suspend fun createEvent(token: String, request: CreateEventRequest): EventDetailDto
    suspend fun updateEvent(token: String, eventId: Long, request: UpdateEventRequest): EventDetailDto
    suspend fun deleteEvent(token: String, eventId: Long): DeleteEventResponse
    suspend fun cancelEvent(token: String, eventId: Long, cancelReason: String): EventDetailDto
    suspend fun toggleLike(token: String, eventId: Long): EventLikeToggleResponse
    suspend fun toggleShare(token: String, eventId: Long): EventShareToggleResponse
    suspend fun joinEvent(token: String, eventId: Long): EventJoinResponse
    suspend fun cancelParticipation(token: String, eventId: Long): EventCancelParticipationResponse
    suspend fun createAnnouncement(token: String, eventId: Long, body: String): EventAnnouncementDto
    suspend fun createQuestion(token: String, eventId: Long, body: String): EventQuestionDto
    suspend fun createQuestionReply(
        token: String,
        eventId: Long,
        questionId: Long,
        body: String,
    ): EventQuestionReplyDto
    suspend fun deleteQuestion(token: String, eventId: Long, questionId: Long): DeleteEventQuestionResponse
}

class HttpEventApi(
    private val baseUrl: String,
    private val client: HttpClient = HttpAccountApi.defaultClient(),
) : EventApi {
    private val root = baseUrl.trimEnd('/')

    override suspend fun listEvents(
        token: String,
        sort: EventSortOption,
        participatingOnly: Boolean,
        filter: PostFilter,
        limit: Int,
        offset: Int,
    ): EventListResponse {
        val res = client.get("$root/events") {
            header(HttpHeaders.Authorization, "Bearer $token")
            parameter("sort", sort.apiValue)
            if (participatingOnly) parameter("participating", "true")
            filter.college?.let { parameter("college", it) }
            filter.departmentId?.let { parameter("department_id", it) }
            filter.grade?.let { parameter("grade", it) }
            parameter("limit", limit)
            parameter("offset", offset)
        }
        return parseOrThrow(res)
    }

    override suspend fun getEventCount(
        token: String,
        participatingOnly: Boolean,
        filter: PostFilter,
    ): EventCountResponse {
        val res = client.get("$root/events/count") {
            header(HttpHeaders.Authorization, "Bearer $token")
            if (participatingOnly) parameter("participating", "true")
            filter.college?.let { parameter("college", it) }
            filter.departmentId?.let { parameter("department_id", it) }
            filter.grade?.let { parameter("grade", it) }
        }
        return parseOrThrow(res)
    }

    override suspend fun listOwnEvents(
        token: String,
        limit: Int,
        offset: Int,
    ): EventListResponse {
        val res = client.get("$root/profile/me/events") {
            header(HttpHeaders.Authorization, "Bearer $token")
            parameter("limit", limit)
            parameter("offset", offset)
        }
        return parseOrThrow(res)
    }

    override suspend fun listUserEvents(
        token: String,
        userId: Long,
        limit: Int,
        offset: Int,
    ): EventListResponse {
        val res = client.get("$root/users/$userId/events") {
            header(HttpHeaders.Authorization, "Bearer $token")
            parameter("limit", limit)
            parameter("offset", offset)
        }
        return parseOrThrow(res)
    }

    override suspend fun getEventDetail(token: String, eventId: Long): EventDetailDto {
        val res = client.get("$root/events/$eventId") {
            header(HttpHeaders.Authorization, "Bearer $token")
        }
        return parseOrThrow(res)
    }

    override suspend fun issueCoverUploadUrl(token: String, spec: UploadFileSpec): IssuedUploadUrl {
        val res = client.post("$root/events/cover/upload-url") {
            header(HttpHeaders.Authorization, "Bearer $token")
            contentType(ContentType.Application.Json)
            setBody(spec)
        }
        return parseOrThrow(res)
    }

    override suspend fun uploadBinary(uploadUrl: String, contentType: String, bytes: ByteArray) {
        val resolved = if (uploadUrl.startsWith("http://") || uploadUrl.startsWith("https://")) {
            uploadUrl
        } else {
            "$root/${uploadUrl.trimStart('/')}"
        }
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

    override suspend fun createEvent(token: String, request: CreateEventRequest): EventDetailDto {
        val res = client.post("$root/events") {
            header(HttpHeaders.Authorization, "Bearer $token")
            contentType(ContentType.Application.Json)
            setBody(request)
        }
        return parseOrThrow(res)
    }

    override suspend fun updateEvent(
        token: String,
        eventId: Long,
        request: UpdateEventRequest,
    ): EventDetailDto {
        val res = client.put("$root/events/$eventId") {
            header(HttpHeaders.Authorization, "Bearer $token")
            contentType(ContentType.Application.Json)
            setBody(request)
        }
        return parseOrThrow(res)
    }

    override suspend fun deleteEvent(token: String, eventId: Long): DeleteEventResponse {
        val res = client.delete("$root/events/$eventId") {
            header(HttpHeaders.Authorization, "Bearer $token")
        }
        return parseOrThrow(res)
    }

    override suspend fun cancelEvent(
        token: String,
        eventId: Long,
        cancelReason: String,
    ): EventDetailDto {
        val res = client.post("$root/events/$eventId/cancel") {
            header(HttpHeaders.Authorization, "Bearer $token")
            contentType(ContentType.Application.Json)
            setBody(CancelEventRequest(cancelReason))
        }
        return parseOrThrow(res)
    }

    override suspend fun toggleLike(token: String, eventId: Long): EventLikeToggleResponse {
        val res = client.post("$root/events/$eventId/like") {
            header(HttpHeaders.Authorization, "Bearer $token")
        }
        return parseOrThrow(res)
    }

    override suspend fun toggleShare(token: String, eventId: Long): EventShareToggleResponse {
        val res = client.post("$root/events/$eventId/share") {
            header(HttpHeaders.Authorization, "Bearer $token")
        }
        return parseOrThrow(res)
    }

    override suspend fun joinEvent(token: String, eventId: Long): EventJoinResponse {
        val res = client.post("$root/events/$eventId/participations") {
            header(HttpHeaders.Authorization, "Bearer $token")
        }
        return parseOrThrow(res)
    }

    override suspend fun cancelParticipation(
        token: String,
        eventId: Long,
    ): EventCancelParticipationResponse {
        val res = client.delete("$root/events/$eventId/participations/me") {
            header(HttpHeaders.Authorization, "Bearer $token")
        }
        return parseOrThrow(res)
    }

    override suspend fun createAnnouncement(
        token: String,
        eventId: Long,
        body: String,
    ): EventAnnouncementDto {
        val res = client.post("$root/events/$eventId/announcements") {
            header(HttpHeaders.Authorization, "Bearer $token")
            contentType(ContentType.Application.Json)
            setBody(EventTextBodyRequest(body))
        }
        return parseOrThrow(res)
    }

    override suspend fun createQuestion(
        token: String,
        eventId: Long,
        body: String,
    ): EventQuestionDto {
        val res = client.post("$root/events/$eventId/questions") {
            header(HttpHeaders.Authorization, "Bearer $token")
            contentType(ContentType.Application.Json)
            setBody(EventTextBodyRequest(body))
        }
        return parseOrThrow(res)
    }

    override suspend fun createQuestionReply(
        token: String,
        eventId: Long,
        questionId: Long,
        body: String,
    ): EventQuestionReplyDto {
        val res = client.post("$root/events/$eventId/questions/$questionId/replies") {
            header(HttpHeaders.Authorization, "Bearer $token")
            contentType(ContentType.Application.Json)
            setBody(EventTextBodyRequest(body))
        }
        return parseOrThrow(res)
    }

    override suspend fun deleteQuestion(
        token: String,
        eventId: Long,
        questionId: Long,
    ): DeleteEventQuestionResponse {
        val res = client.delete("$root/events/$eventId/questions/$questionId") {
            header(HttpHeaders.Authorization, "Bearer $token")
        }
        return parseOrThrow(res)
    }

    private suspend inline fun <reified T> parseOrThrow(res: HttpResponse): T {
        if (res.status.isSuccess()) {
            return res.body()
        }
        val errMsg = runCatching { res.body<ErrorResponse>().error }.getOrNull()
            ?: "通信エラー (HTTP ${res.status.value})"
        throw ApiException(res.status.value, errMsg)
    }
}
