package jp.kamatta.app.data

import kotlinx.serialization.json.Json
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class SearchDmModelsTest {
    private val json = Json { ignoreUnknownKeys = true }

    @Test
    fun 検索前情報のjsonを正しく読み込める() {
        val raw = """
            {
              "recent_keywords": ["図書館", "情報処理演習"],
              "trending": [{"keyword": "新歓交流会", "post_count": 5}],
              "next_schedule": {
                "kind": "event",
                "id": 200,
                "title": "放課後LT会",
                "starts_at": "2026-12-17T07:00:00Z",
                "ends_at": "2026-12-17T09:00:00Z",
                "all_day": false,
                "category": null,
                "place": "1号館"
              }
            }
        """.trimIndent()
        val parsed = json.decodeFromString<SearchDiscoverResponse>(raw)
        assertEquals(listOf("図書館", "情報処理演習"), parsed.recentKeywords)
        assertEquals("新歓交流会", parsed.trending.first().keyword)
        assertEquals(5L, parsed.trending.first().postCount)
        assertEquals("放課後LT会", parsed.nextSchedule?.title)
        assertEquals(false, parsed.nextSchedule?.allDay)
    }

    @Test
    fun 検索結果の施設とユーザーとイベントを読み込める() {
        val raw = """
            {
              "keyword": "図書館",
              "tab": "popular",
              "facilities": [
                {
                  "facility_id": 10,
                  "facility_name": "中央図書館",
                  "facility_kind": 2,
                  "building_id": 1,
                  "building_name": "1号館",
                  "floor_number": 3,
                  "congestion": {
                    "facility_id": 10,
                    "current_level": 1,
                    "current_level_label": "空いている",
                    "empty_count": 3,
                    "moderate_count": 0,
                    "crowded_count": 0,
                    "total_votes": 3
                  },
                  "today_event_count": 2
                }
              ],
              "posts": [],
              "users": [
                {
                  "user_id": 2,
                  "display_name": "教職員 一郎",
                  "user_type": "staff",
                  "bio": "図書館担当"
                }
              ],
              "events": [
                {
                  "event_id": 5,
                  "event_title": "図書館ツアー",
                  "organizer_id": 2,
                  "organizer_display_name": "教職員 一郎",
                  "starts_at": "2026-12-17T07:00:00Z",
                  "ends_at": "2026-12-17T08:00:00Z",
                  "venue_type": 1,
                  "facility_name": "中央図書館",
                  "event_status": 2,
                  "visibility": "whole_campus"
                }
              ]
            }
        """.trimIndent()
        val parsed = json.decodeFromString<SearchResponse>(raw)
        assertEquals("1号館 3F", parsed.facilities.first().locationLabel())
        assertEquals(2L, parsed.facilities.first().todayEventCount)
        assertTrue(parsed.users.first().isStaff)
        assertEquals("教職員", parsed.users.first().affiliationLabel())
        assertTrue(parsed.events.first().isCanceled)
        assertEquals("中央図書館", parsed.events.first().placeLabel())
        assertEquals(null, parsed.events.first().coverImageUrl)
    }

    @Test
    fun 検索結果のイベントカバー画像urlを読み込める() {
        val raw = """
            {
              "event_id": 6,
              "event_title": "カバーありイベント",
              "organizer_id": 2,
              "organizer_display_name": "学生会",
              "cover_image_url": "/dev/media/files/cover-tok",
              "starts_at": "2026-12-18T07:00:00Z",
              "ends_at": "2026-12-18T09:00:00Z",
              "venue_type": 2,
              "event_place": "講堂",
              "event_status": 1,
              "visibility": "whole_campus"
            }
        """.trimIndent()
        val parsed = json.decodeFromString<SearchEventItem>(raw)
        assertEquals("/dev/media/files/cover-tok", parsed.coverImageUrl)
        assertFalse(parsed.isCanceled)
    }

    @Test
    fun dm一覧とメッセージのjsonを正しく読み込める() {
        val roomsRaw = """
            {
              "rooms": [
                {
                  "room_id": 1,
                  "partner": {
                    "user_id": 2,
                    "display_name": "山田 花子",
                    "user_type": "student",
                    "is_deleted": false,
                    "can_send": true
                  },
                  "last_message_body": null,
                  "last_message_media_kind": "photo",
                  "last_message_at": "2026-12-17T04:00:00Z",
                  "last_message_sender_id": 2,
                  "unread_count": 2
                }
              ],
              "has_unread_dm": true
            }
        """.trimIndent()
        val rooms = json.decodeFromString<DmRoomListResponse>(roomsRaw)
        assertTrue(rooms.hasUnreadDm)
        assertEquals("写真を送信しました", rooms.rooms.first().previewText())
        assertTrue(rooms.rooms.first().partner.canSend)
        assertEquals(null, rooms.rooms.first().partner.inactiveStatusLabel())

        val msgsRaw = """
            {
              "room_id": 1,
              "partner": {
                "user_id": 2,
                "display_name": "山田 花子",
                "user_type": "student",
                "is_deleted": true,
                "can_send": false
              },
              "messages": [
                {
                  "message_id": 10,
                  "room_id": 1,
                  "sender_id": 1,
                  "is_mine": true,
                  "body": "こんにちは",
                  "sent_at": "2026-12-17T04:00:00Z",
                  "is_read": true,
                  "media": [
                    {"sort_order": 1, "file_kind": "photo", "url": "https://example.com/1.jpg"}
                  ]
                }
              ],
              "has_more": true
            }
        """.trimIndent()
        val msgs = json.decodeFromString<DmMessagesResponse>(msgsRaw)
        assertFalse(msgs.partner.canSend)
        assertEquals("退会済み", msgs.partner.inactiveStatusLabel())
        assertEquals(1, msgs.messages.first().media.size)
        assertTrue(msgs.messages.first().isMine)
        assertTrue(msgs.hasMore)
    }

    @Test
    fun 送れない相手は停止中とは出さず送信できない相手とだけ出す() {
        val raw = """
            {"user_id": 4, "display_name": "佐藤", "user_type": "student", "is_deleted": false, "can_send": false}
        """.trimIndent()
        val partner = json.decodeFromString<DmPartner>(raw)
        assertEquals("送信できない相手", partner.inactiveStatusLabel())
    }
}
