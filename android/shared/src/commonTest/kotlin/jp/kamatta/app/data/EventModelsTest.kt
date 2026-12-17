package jp.kamatta.app.data

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

class EventModelsTest {
    private val json = HttpAccountApi.defaultJson

    @Test
    fun イベント一覧はbackendの形のJSONを読める() {
        // backend の EventListItem をそのまま返したときの形(日時は UTC の Z)
        val raw = """
            {
              "events": [
                {
                  "event_id": 5, "organizer_id": 7, "organizer_display_name": "ITカレッジ 学生会",
                  "title": "新歓交流会", "cover_image_url": null,
                  "starts_at": "2026-12-24T08:00:00Z", "ends_at": "2026-12-24T10:00:00Z",
                  "doors_open_at": "2026-12-24T07:30:00Z",
                  "venue_type": "on_campus", "facility_id": 11, "facility_name": "305",
                  "building_id": 1, "building_name": "3号館", "floor_number": 3, "place": null,
                  "visibility": "selected_departments", "visibility_department_ids": [1, 2],
                  "has_capacity": true, "capacity": 60, "entry_deadline": "2026-12-23T14:59:00Z",
                  "description": "軽食あり", "event_status": "scheduled",
                  "cancel_reason": null, "canceled_at": null,
                  "like_count": 48, "share_count": 17, "liked_by_me": true, "shared_by_me": false,
                  "participant_count": 56, "remaining_capacity": 4,
                  "my_participation_status": "participating",
                  "is_organizer": false, "is_entry_closed": false,
                  "posted_at": "2026-12-17T01:00:00Z"
                },
                {
                  "event_id": 6, "organizer_id": 8, "organizer_display_name": "写真サークル",
                  "title": "撮影会", "cover_image_url": null,
                  "starts_at": "2026-12-20T07:30:00Z", "ends_at": "2026-12-20T09:00:00Z",
                  "doors_open_at": null, "venue_type": "online", "facility_id": null,
                  "facility_name": null, "building_id": null, "building_name": null,
                  "floor_number": null, "place": "https://meet.example/abc",
                  "visibility": "whole_campus", "visibility_department_ids": [],
                  "has_capacity": false, "capacity": null, "entry_deadline": null,
                  "description": null, "event_status": "canceled",
                  "cancel_reason": "雨のため", "canceled_at": "2026-12-18T00:00:00Z",
                  "like_count": 0, "share_count": 0, "liked_by_me": false, "shared_by_me": false,
                  "participant_count": 0, "remaining_capacity": null,
                  "my_participation_status": null, "is_organizer": true, "is_entry_closed": false,
                  "posted_at": "2026-12-16T01:00:00Z"
                }
              ]
            }
        """.trimIndent()
        val res = json.decodeFromString<EventListResponse>(raw)
        assertEquals(2, res.events.size)
        val first = res.events[0]
        assertEquals("3号館 3F 305", first.venueSummary())
        assertEquals(4L, first.remainingCapacity)
        assertFalse(first.isCanceled)
        val second = res.events[1]
        assertTrue(second.isCanceled)
        assertEquals("https://meet.example/abc", second.venueSummary())
    }

    @Test
    fun イベント詳細は質問と回答とお知らせを読める() {
        val raw = """
            {
              "event_id": 5, "organizer_id": 7, "organizer_display_name": "学生会", "title": "新歓",
              "cover_image_url": null, "has_cover_image": true,
              "starts_at": "2026-12-24T08:00:00Z", "ends_at": "2026-12-24T10:00:00Z",
              "doors_open_at": null, "venue_type": "off_campus", "facility_id": null,
              "facility_name": null, "building_id": null, "building_name": null, "floor_number": null,
              "place": "蒲田駅前", "visibility": "whole_campus", "visibility_department_ids": [],
              "has_capacity": false, "capacity": null, "entry_deadline": null, "description": null,
              "event_status": "scheduled", "cancel_reason": null, "canceled_at": null,
              "like_count": 1, "share_count": 0, "liked_by_me": false, "shared_by_me": false,
              "participant_count": 3, "remaining_capacity": null, "my_participation_status": "canceled",
              "is_organizer": false, "is_entry_closed": true, "posted_at": "2026-12-17T01:00:00Z",
              "announcements": [
                { "announcement_id": 1, "event_id": 5, "author_id": 7, "author_display_name": "学生会",
                  "body": "雨天決行", "posted_at": "2026-12-17T02:00:00Z" }
              ],
              "questions": [
                { "question_id": 10, "event_id": 5, "author_id": 9, "author_display_name": "鈴木",
                  "body": "持ち物は？", "posted_at": "2026-12-17T03:00:00Z",
                  "can_delete": false, "can_reply": false,
                  "replies": [
                    { "question_id": 11, "event_id": 5, "reply_to_id": 10, "author_id": 7,
                      "author_display_name": "学生会", "is_organizer": true, "body": "不要です",
                      "posted_at": "2026-12-17T04:00:00Z", "can_delete": false }
                  ] }
              ],
              "unanswered_question_count": 0
            }
        """.trimIndent()
        val ev = json.decodeFromString<EventDetailDto>(raw)
        assertEquals("蒲田駅前", ev.venueSummary())
        assertFalse(ev.isParticipating)
        assertTrue(ev.isEntryClosed)
        assertTrue(ev.hasCoverImage)
        assertEquals("雨天決行", ev.announcements.single().body)
        assertTrue(ev.questions.single().replies.single().isOrganizer)
    }

    @Test
    fun イベント質問と回答のis_mineをJSONから読める() {
        val rawQuestion = """
            {
              "question_id": 10, "event_id": 5, "author_id": 9, "author_display_name": "鈴木",
              "is_mine": true, "body": "持ち物は？", "posted_at": "2026-12-17T03:00:00Z",
              "can_delete": true, "can_reply": true,
              "replies": [
                { "question_id": 11, "event_id": 5, "reply_to_id": 10, "author_id": 7,
                  "author_display_name": "学生会", "is_organizer": true, "is_mine": false,
                  "body": "不要です", "posted_at": "2026-12-17T04:00:00Z", "can_delete": false }
              ]
            }
        """.trimIndent()
        val q = json.decodeFromString<EventQuestionDto>(rawQuestion)
        assertTrue(q.isMine)
        assertFalse(q.replies.single().isMine)
    }

    @Test
    fun 投稿と編集の送信はbackendの項目名で書く() {
        val create = json.encodeToJsonElement(
            CreateEventRequest.serializer(),
            CreateEventRequest(
                title = "新歓",
                startsAt = "2026-12-24T08:00:00Z",
                endsAt = "2026-12-24T10:00:00Z",
                venueType = "on_campus",
                facilityId = 11,
                visibility = "whole_campus",
                hasCapacity = true,
                capacity = 60,
                entryDeadline = "2026-12-23T14:59:00Z",
            ),
        ).jsonObject
        assertEquals("2026-12-24T08:00:00Z", create["starts_at"]?.jsonPrimitive?.content)
        assertEquals("11", create["facility_id"]?.jsonPrimitive?.content)
        assertEquals("true", create["has_capacity"]?.jsonPrimitive?.content)
        assertEquals("2026-12-23T14:59:00Z", create["entry_deadline"]?.jsonPrimitive?.content)

        val update = json.encodeToJsonElement(
            UpdateEventRequest.serializer(),
            UpdateEventRequest(
                title = "新歓",
                clearCoverImage = true,
                startsAt = "2026-12-24T08:00:00Z",
                endsAt = "2026-12-24T10:00:00Z",
                venueType = "online",
                place = "Zoom",
                visibility = "selected_departments",
                departmentIds = listOf(1, 2),
            ),
        ).jsonObject
        assertEquals("true", update["clear_cover_image"]?.jsonPrimitive?.content)
        assertEquals("Zoom", update["place"]?.jsonPrimitive?.content)
        assertFalse(update.containsKey("has_capacity"))
    }
}
