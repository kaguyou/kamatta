package jp.kamatta.app.data

import io.ktor.client.HttpClient
import io.ktor.client.call.body
import io.ktor.client.plugins.contentnegotiation.ContentNegotiation
import io.ktor.client.request.delete
import io.ktor.client.request.get
import io.ktor.client.request.header
import io.ktor.client.request.patch
import io.ktor.client.request.post
import io.ktor.client.request.put
import io.ktor.client.request.setBody
import io.ktor.client.statement.HttpResponse
import io.ktor.http.ContentType
import io.ktor.http.HttpHeaders
import io.ktor.http.contentType
import io.ktor.http.isSuccess
import io.ktor.serialization.kotlinx.json.json
import kotlinx.serialization.json.Json

class ApiException(val statusCode: Int, override val message: String) : Exception(message)

/** sd01・sd02・sd23 が呼ぶ API クライアント。Presenter の単体テストで偽物に差し替える。 */
interface AccountApi {
    suspend fun checkSession(token: String?): SessionCheckResponse
    suspend fun login(idToken: String): LoginResponse
    suspend fun checkRegistration(idToken: String): RegisterCheckResponse
    suspend fun register(idToken: String): RegisterResponse
    suspend fun registerWithChoice(idToken: String, choice: String): RegisterResponse
    suspend fun getSettings(token: String): UserSettingsResponse
    suspend fun updateGlobalNotifications(token: String, notifyOn: Boolean): UpdateNotifyOnResponse
    suspend fun updateNotificationKind(
        token: String,
        kind: Int,
        enabled: Boolean,
    ): UpdateNotificationKindResponse
    suspend fun logout(token: String): StatusResponse
    suspend fun deleteAccount(token: String): StatusResponse
}

class HttpAccountApi(
    private val baseUrl: String,
    private val client: HttpClient = defaultClient(),
) : AccountApi {
    private val root = baseUrl.trimEnd('/')

    override suspend fun checkSession(token: String?): SessionCheckResponse {
        val response = client.get("$root/auth/session") {
            if (!token.isNullOrBlank()) {
                header(HttpHeaders.Authorization, "Bearer $token")
            }
        }
        return parseOrThrow(response)
    }

    override suspend fun login(idToken: String): LoginResponse {
        val response = client.post("$root/auth/login") {
            contentType(ContentType.Application.Json)
            setBody(IdTokenRequest(idToken))
        }
        return parseOrThrow(response)
    }

    override suspend fun checkRegistration(idToken: String): RegisterCheckResponse {
        val response = client.post("$root/auth/register/check") {
            contentType(ContentType.Application.Json)
            setBody(IdTokenRequest(idToken))
        }
        return parseOrThrow(response)
    }

    override suspend fun register(idToken: String): RegisterResponse {
        val response = client.post("$root/auth/register") {
            contentType(ContentType.Application.Json)
            setBody(IdTokenRequest(idToken))
        }
        return parseOrThrow(response)
    }

    override suspend fun registerWithChoice(idToken: String, choice: String): RegisterResponse {
        val response = client.post("$root/auth/register/choice") {
            contentType(ContentType.Application.Json)
            setBody(RegisterChoiceRequest(idToken = idToken, choice = choice))
        }
        return parseOrThrow(response)
    }

    override suspend fun getSettings(token: String): UserSettingsResponse {
        val response = client.get("$root/settings") {
            header(HttpHeaders.Authorization, "Bearer $token")
        }
        return parseOrThrow(response)
    }

    override suspend fun updateGlobalNotifications(
        token: String,
        notifyOn: Boolean,
    ): UpdateNotifyOnResponse {
        val response = client.patch("$root/settings/notifications") {
            header(HttpHeaders.Authorization, "Bearer $token")
            contentType(ContentType.Application.Json)
            setBody(UpdateNotifyOnRequest(notifyOn))
        }
        return parseOrThrow(response)
    }

    override suspend fun updateNotificationKind(
        token: String,
        kind: Int,
        enabled: Boolean,
    ): UpdateNotificationKindResponse {
        val response = client.put("$root/settings/notifications/kinds/$kind") {
            header(HttpHeaders.Authorization, "Bearer $token")
            contentType(ContentType.Application.Json)
            setBody(UpdateNotificationKindRequest(enabled))
        }
        return parseOrThrow(response)
    }

    override suspend fun logout(token: String): StatusResponse {
        val response = client.post("$root/auth/logout") {
            header(HttpHeaders.Authorization, "Bearer $token")
        }
        return parseOrThrow(response)
    }

    override suspend fun deleteAccount(token: String): StatusResponse {
        val response = client.delete("$root/account") {
            header(HttpHeaders.Authorization, "Bearer $token")
        }
        return parseOrThrow(response)
    }

    private suspend inline fun <reified T> parseOrThrow(response: HttpResponse): T {
        if (response.status.isSuccess()) {
            return response.body()
        }
        val errMsg = runCatching { response.body<ErrorResponse>().error }.getOrNull()
            ?: "HTTP ${response.status.value}"
        throw ApiException(response.status.value, errMsg)
    }

    companion object {
        val defaultJson: Json = Json {
            ignoreUnknownKeys = true
            encodeDefaults = true
        }

        fun defaultClient(): HttpClient = HttpClient(httpClientEngineFactory()) {
            install(ContentNegotiation) { json(defaultJson) }
        }
    }
}
