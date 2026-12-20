package jp.kamatta.app.data

import io.ktor.client.HttpClient
import io.ktor.client.call.body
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

/** sd17 DM一覧画面・sd18 DMトーク画面が呼ぶ DM API クライアント。 */
interface DmApi {
    suspend fun listRooms(token: String): DmRoomListResponse
    suspend fun openRoom(token: String, partnerUserId: Long): OpenDmRoomResponse
    suspend fun listMessages(
        token: String,
        roomId: Long,
        afterId: Long? = null,
        beforeId: Long? = null,
        limit: Int = 50,
    ): DmMessagesResponse
    suspend fun issueUploadUrls(token: String, request: UploadUrlsRequest): UploadUrlsResponse
    suspend fun uploadBinary(uploadUrl: String, contentType: String, bytes: ByteArray)
    suspend fun sendMessage(token: String, roomId: Long, request: SendDmRequest): DmMessageItem
}

class HttpDmApi(
    private val baseUrl: String,
    private val client: HttpClient = HttpAccountApi.defaultClient(),
) : DmApi {
    private val root = baseUrl.trimEnd('/')

    override suspend fun listRooms(token: String): DmRoomListResponse {
        val res = client.get("$root/dm/rooms") {
            header(HttpHeaders.Authorization, "Bearer $token")
        }
        return parseOrThrow(res)
    }

    override suspend fun openRoom(token: String, partnerUserId: Long): OpenDmRoomResponse {
        val res = client.post("$root/dm/rooms") {
            header(HttpHeaders.Authorization, "Bearer $token")
            contentType(ContentType.Application.Json)
            setBody(OpenDmRoomRequest(partnerUserId = partnerUserId))
        }
        return parseOrThrow(res)
    }

    override suspend fun listMessages(
        token: String,
        roomId: Long,
        afterId: Long?,
        beforeId: Long?,
        limit: Int,
    ): DmMessagesResponse {
        val res = client.get("$root/dm/rooms/$roomId/messages") {
            header(HttpHeaders.Authorization, "Bearer $token")
            afterId?.let { parameter("after_id", it) }
            beforeId?.let { parameter("before_id", it) }
            parameter("limit", limit)
        }
        return parseOrThrow(res)
    }

    override suspend fun issueUploadUrls(
        token: String,
        request: UploadUrlsRequest,
    ): UploadUrlsResponse {
        val res = client.post("$root/dm/media/upload-urls") {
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

    override suspend fun sendMessage(
        token: String,
        roomId: Long,
        request: SendDmRequest,
    ): DmMessageItem {
        val res = client.post("$root/dm/rooms/$roomId/messages") {
            header(HttpHeaders.Authorization, "Bearer $token")
            contentType(ContentType.Application.Json)
            setBody(request)
        }
        return parseOrThrow(res)
    }

    private fun resolveUrl(url: String): String =
        if (url.startsWith("http://") || url.startsWith("https://")) url else "$root$url"

    private suspend inline fun <reified T> parseOrThrow(res: HttpResponse): T {
        if (res.status.isSuccess()) return res.body()
        val errMsg = runCatching { res.body<ErrorResponse>().error }.getOrNull()
            ?: "HTTP ${res.status.value}"
        throw ApiException(res.status.value, errMsg)
    }
}
