package jp.kamatta.app.data

import io.ktor.client.HttpClient
import io.ktor.client.call.body
import io.ktor.client.engine.okhttp.OkHttp
import io.ktor.client.plugins.contentnegotiation.ContentNegotiation
import io.ktor.client.request.get
import io.ktor.serialization.kotlinx.json.json
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

/** backend の GET /health に対応する(backend/src/domain/health.rs と型を合わせる)。 */
@Serializable
data class Health(val status: String, val service: String)

class HealthApi(private val baseUrl: String, private val client: HttpClient = defaultClient()) {
    suspend fun fetch(): Health = client.get("${baseUrl.trimEnd('/')}/health").body()

    companion object {
        fun defaultClient(): HttpClient = HttpClient(OkHttp) {
            install(ContentNegotiation) { json(Json { ignoreUnknownKeys = true }) }
        }
    }
}
