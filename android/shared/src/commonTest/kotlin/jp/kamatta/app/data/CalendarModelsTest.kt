package jp.kamatta.app.data

import kotlinx.serialization.json.Json
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class CalendarModelsTest {
    private val json = Json { ignoreUnknownKeys = true }

    @Test
    fun 個人カレンダー応答のJSONをZ付き時刻のまま読み込める() {
        val raw = """
            {
              "schedules": [
                {
                  "schedule_id": 10,
                  "user_id": 3,
                  "title": "レポート提出",
                  "category": 2,
                  "category_label": "課題・試験",
                  "starts_at": "2026-12-17T04:00:00Z",
                  "ends_at": "2026-12-17T05:30:00Z",
                  "all_day": false,
                  "place": "Teams",
                  "memo": "PDF提出"
                }
              ],
              "events": [
                {
                  "event_id": 200,
                  "event_title": "トーク会",
                  "organizer_id": 9,
                  "organizer_display_name": "図書委員",
                  "starts_at": "2026-12-17T05:00:00Z",
                  "ends_at": "2026-12-17T06:00:00Z",
                  "venue_type": 1,
                  "facility_id": 5,
                  "place": "3号館 3F 305",
                  "event_status": 1,
                  "cancel_reason": null,
                  "is_participating": true,
                  "is_mine": false
                }
              ]
            }
        """.trimIndent()
        val parsed = json.decodeFromString<PersonalCalendarResponse>(raw)
        assertEquals(1, parsed.schedules.size)
        assertEquals(10L, parsed.schedules[0].scheduleId)
        assertEquals("課題・試験", parsed.schedules[0].categoryLabel)
        assertEquals(1, parsed.events.size)
        assertEquals("3号館 3F 305", parsed.events[0].place)
        assertTrue(parsed.events[0].isParticipating)
    }

    @Test
    fun 予定作成リクエストのJSONがsnake_caseで書き出される() {
        val req = UpsertScheduleRequest(
            title = "バイト",
            category = 4,
            startsAt = "2026-12-17T08:00:00Z",
            endsAt = "2026-12-17T12:00:00Z",
            allDay = false,
            place = "蒲田駅",
            memo = null,
        )
        val encoded = json.encodeToString(UpsertScheduleRequest.serializer(), req)
        assertTrue(encoded.contains("\"starts_at\":\"2026-12-17T08:00:00Z\""))
        assertTrue(encoded.contains("\"all_day\":false"))
    }
}
