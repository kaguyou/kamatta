package jp.kamatta.app.data

import io.ktor.client.HttpClient
import io.ktor.client.call.body
import io.ktor.client.request.get
import io.ktor.client.request.header
import io.ktor.client.request.parameter
import io.ktor.client.statement.HttpResponse
import io.ktor.http.HttpHeaders
import io.ktor.http.isSuccess

/** sd15 検索画面が呼ぶ検索 API クライアント。 */
interface SearchApi {
    suspend fun getDiscover(token: String): SearchDiscoverResponse
    suspend fun search(
        token: String,
        query: String,
        tab: SearchTab = SearchTab.POPULAR,
        filter: PostFilter = PostFilter(),
        recordHistory: Boolean = true,
        limit: Int = 20,
        offset: Int = 0,
    ): SearchResponse
}

class HttpSearchApi(
    private val baseUrl: String,
    private val client: HttpClient = HttpAccountApi.defaultClient(),
) : SearchApi {
    private val root = baseUrl.trimEnd('/')

    override suspend fun getDiscover(token: String): SearchDiscoverResponse {
        val res = client.get("$root/search/discover") {
            header(HttpHeaders.Authorization, "Bearer $token")
        }
        return parseOrThrow(res)
    }

    override suspend fun search(
        token: String,
        query: String,
        tab: SearchTab,
        filter: PostFilter,
        recordHistory: Boolean,
        limit: Int,
        offset: Int,
    ): SearchResponse {
        val res = client.get("$root/search") {
            header(HttpHeaders.Authorization, "Bearer $token")
            parameter("q", query)
            parameter("tab", tab.apiValue)
            filter.college?.let { parameter("college", it) }
            filter.departmentId?.let { parameter("department_id", it) }
            filter.grade?.let { parameter("grade", it) }
            parameter("record_history", recordHistory)
            parameter("limit", limit)
            parameter("offset", offset)
        }
        return parseOrThrow(res)
    }

    private suspend inline fun <reified T> parseOrThrow(res: HttpResponse): T {
        if (res.status.isSuccess()) return res.body()
        val errMsg = runCatching { res.body<ErrorResponse>().error }.getOrNull()
            ?: "HTTP ${res.status.value}"
        throw ApiException(res.status.value, errMsg)
    }
}
