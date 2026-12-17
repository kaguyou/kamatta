package jp.kamatta.app.data

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class PostModelsTest {
    private val json = HttpAccountApi.defaultJson

    @Test
    fun timelineResponseAndEditedFlagDeserializeFromBackendJson() {
        val raw = """
            {
              "posts": [
                {
                  "post_id": 42,
                  "reply_to_id": null,
                  "author": {
                    "user_id": 7,
                    "display_name": "鈴木 先生",
                    "user_type": "staff",
                    "college": null,
                    "department_name": null,
                    "grade": null,
                    "icon_url": null
                  },
                  "body": "明日の講義は3号館です",
                  "place": "3号館",
                  "visibility": "selected_departments",
                  "visibility_department_ids": [1, 2],
                  "posted_at": "2026-12-17T10:30:00Z",
                  "updated_at": "2026-12-17T11:00:00Z",
                  "is_edited": true,
                  "is_pinned": false,
                  "like_count": 5,
                  "share_count": 2,
                  "comment_count": 1,
                  "liked_by_me": true,
                  "shared_by_me": false,
                  "can_delete": true,
                  "shared_by_display_name": null,
                  "media": [
                    { "sort_order": 1, "file_kind": "photo", "url": "/dev/media/files/tok" }
                  ],
                  "poll": {
                    "options": [
                      { "sort_order": 1, "option_text": "了解", "vote_count": 4 },
                      { "sort_order": 2, "option_text": "欠席", "vote_count": 1 }
                    ],
                    "total_votes": 5,
                    "my_vote": 1
                  }
                }
              ],
              "has_unread_dm": true
            }
        """.trimIndent()

        val decoded = json.decodeFromString<TimelineResponse>(raw)
        assertTrue(decoded.hasUnreadDm)
        assertEquals(1, decoded.posts.size)
        val p = decoded.posts.first()
        assertEquals(42L, p.postId)
        assertTrue(p.author.isStaff)
        assertEquals("教職員", p.author.affiliationSubtitle())
        assertTrue(p.isEdited)
        assertTrue(p.canDelete)
        assertEquals(listOf(1L, 2L), p.visibilityDepartmentIds)
        assertEquals(1, p.media.size)
        assertEquals(5L, p.poll?.totalVotes)
        assertEquals(1, p.poll?.myVote)
    }

    @Test
    fun postFilterSummaryFormatsSelectedFields() {
        assertFalse(PostFilter().isActive)
        val f = PostFilter(
            college = "ITカレッジ",
            departmentId = 1L,
            departmentName = "ITスペシャリスト科",
            grade = 2,
        )
        assertTrue(f.isActive)
        assertEquals("ITカレッジ / ITスペシャリスト科 / 2年", f.summaryLabel())
    }
}
