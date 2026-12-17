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

/** sd11・sd12 が呼ぶカレンダー・予定 API クライアント。Presenter の単体テストで偽物に差し替える。 */
interface CalendarApi {
    suspend fun getPersonalCalendar(
        token: String,
        from: String,
        to: String,
    ): PersonalCalendarResponse

    suspend fun getAllCalendar(
        token: String,
        from: String,
        to: String,
    ): AllCalendarResponse

    suspend fun getSchedule(token: String, scheduleId: Long): UserScheduleItemDto

    suspend fun createSchedule(
        token: String,
        request: UpsertScheduleRequest,
    ): UserScheduleItemDto

    suspend fun updateSchedule(
        token: String,
        scheduleId: Long,
        request: UpsertScheduleRequest,
    ): UserScheduleItemDto

    suspend fun deleteSchedule(token: String, scheduleId: Long): DeleteScheduleOutcomeDto
}

class HttpCalendarApi(
    private val baseUrl: String,
    private val client: HttpClient = HttpAccountApi.defaultClient(),
) : CalendarApi {
    private val root = baseUrl.trimEnd('/')

    override suspend fun getPersonalCalendar(
        token: String,
        from: String,
        to: String,
    ): PersonalCalendarResponse {
        val response = client.get("$root/calendar/personal") {
            header(HttpHeaders.Authorization, "Bearer $token")
            parameter("from", from)
            parameter("to", to)
        }
        return parseOrThrow(response)
    }

    override suspend fun getAllCalendar(
        token: String,
        from: String,
        to: String,
    ): AllCalendarResponse {
        val response = client.get("$root/calendar/all") {
            header(HttpHeaders.Authorization, "Bearer $token")
            parameter("from", from)
            parameter("to", to)
        }
        return parseOrThrow(response)
    }

    override suspend fun getSchedule(token: String, scheduleId: Long): UserScheduleItemDto {
        val response = client.get("$root/calendar/schedules/$scheduleId") {
            header(HttpHeaders.Authorization, "Bearer $token")
        }
        return parseOrThrow(response)
    }

    override suspend fun createSchedule(
        token: String,
        request: UpsertScheduleRequest,
    ): UserScheduleItemDto {
        val response = client.post("$root/calendar/schedules") {
            header(HttpHeaders.Authorization, "Bearer $token")
            contentType(ContentType.Application.Json)
            setBody(request)
        }
        return parseOrThrow(response)
    }

    override suspend fun updateSchedule(
        token: String,
        scheduleId: Long,
        request: UpsertScheduleRequest,
    ): UserScheduleItemDto {
        val response = client.put("$root/calendar/schedules/$scheduleId") {
            header(HttpHeaders.Authorization, "Bearer $token")
            contentType(ContentType.Application.Json)
            setBody(request)
        }
        return parseOrThrow(response)
    }

    override suspend fun deleteSchedule(
        token: String,
        scheduleId: Long,
    ): DeleteScheduleOutcomeDto {
        val response = client.delete("$root/calendar/schedules/$scheduleId") {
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
}
