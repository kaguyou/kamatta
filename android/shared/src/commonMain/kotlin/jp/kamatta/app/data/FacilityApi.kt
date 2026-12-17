package jp.kamatta.app.data

import io.ktor.client.HttpClient
import io.ktor.client.call.body
import io.ktor.client.request.get
import io.ktor.client.request.header
import io.ktor.client.request.post
import io.ktor.client.request.put
import io.ktor.client.request.setBody
import io.ktor.client.statement.HttpResponse
import io.ktor.http.ContentType
import io.ktor.http.HttpHeaders
import io.ktor.http.contentType
import io.ktor.http.isSuccess

/** sd13・sd14 が呼ぶ施設 API クライアント。Presenter の単体テストで偽物に差し替える。 */
interface FacilityApi {
    suspend fun listBuildings(token: String): BuildingsResponse
    suspend fun getBuildingInfo(token: String, buildingId: Long): BuildingInfoResponse
    suspend fun listFloors(token: String, buildingId: Long): FloorsResponse
    suspend fun listFloorFacilities(token: String, buildingId: Long, floorNumber: Int): FacilitiesResponse
    suspend fun listOutdoorFacilities(token: String): FacilitiesResponse
    suspend fun getFloorSchedules(
        token: String,
        buildingId: Long,
        floorNumber: Int,
    ): FloorScheduleResponse
    suspend fun getOutdoorSchedules(token: String): FloorScheduleResponse
    suspend fun selectCongestion(
        token: String,
        facilityId: Long,
        level: Int,
    ): CongestionSummaryDto
    suspend fun createUsePlan(
        token: String,
        request: CreateFacilityUsePlanRequest,
    ): FacilityUsePlanItemDto
}

class HttpFacilityApi(
    private val baseUrl: String,
    private val client: HttpClient = HttpAccountApi.defaultClient(),
) : FacilityApi {
    private val root = baseUrl.trimEnd('/')

    override suspend fun listBuildings(token: String): BuildingsResponse {
        val response = client.get("$root/facilities/buildings") {
            header(HttpHeaders.Authorization, "Bearer $token")
        }
        return parseOrThrow(response)
    }

    override suspend fun getBuildingInfo(token: String, buildingId: Long): BuildingInfoResponse {
        val response = client.get("$root/facilities/buildings/$buildingId") {
            header(HttpHeaders.Authorization, "Bearer $token")
        }
        return parseOrThrow(response)
    }

    override suspend fun listFloors(token: String, buildingId: Long): FloorsResponse {
        val response = client.get("$root/facilities/buildings/$buildingId/floors") {
            header(HttpHeaders.Authorization, "Bearer $token")
        }
        return parseOrThrow(response)
    }

    override suspend fun listFloorFacilities(
        token: String,
        buildingId: Long,
        floorNumber: Int,
    ): FacilitiesResponse {
        val response = client.get("$root/facilities/buildings/$buildingId/floors/$floorNumber/facilities") {
            header(HttpHeaders.Authorization, "Bearer $token")
        }
        return parseOrThrow(response)
    }

    override suspend fun listOutdoorFacilities(token: String): FacilitiesResponse {
        val response = client.get("$root/facilities/outdoor") {
            header(HttpHeaders.Authorization, "Bearer $token")
        }
        return parseOrThrow(response)
    }

    override suspend fun getFloorSchedules(
        token: String,
        buildingId: Long,
        floorNumber: Int,
    ): FloorScheduleResponse {
        val response = client.get("$root/facilities/buildings/$buildingId/floors/$floorNumber/schedules") {
            header(HttpHeaders.Authorization, "Bearer $token")
        }
        return parseOrThrow(response)
    }

    override suspend fun getOutdoorSchedules(token: String): FloorScheduleResponse {
        val response = client.get("$root/facilities/outdoor/schedules") {
            header(HttpHeaders.Authorization, "Bearer $token")
        }
        return parseOrThrow(response)
    }

    override suspend fun selectCongestion(
        token: String,
        facilityId: Long,
        level: Int,
    ): CongestionSummaryDto {
        val response = client.put("$root/facilities/$facilityId/congestion") {
            header(HttpHeaders.Authorization, "Bearer $token")
            contentType(ContentType.Application.Json)
            setBody(SelectCongestionRequest(level = level))
        }
        return parseOrThrow(response)
    }

    override suspend fun createUsePlan(
        token: String,
        request: CreateFacilityUsePlanRequest,
    ): FacilityUsePlanItemDto {
        val response = client.post("$root/facilities/use-plans") {
            header(HttpHeaders.Authorization, "Bearer $token")
            contentType(ContentType.Application.Json)
            setBody(request)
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
