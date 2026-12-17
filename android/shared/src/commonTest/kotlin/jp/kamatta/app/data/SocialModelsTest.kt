package jp.kamatta.app.data

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class SocialModelsTest {
    private val json = HttpAccountApi.defaultJson

    @Test
    fun ownProfileAndNotificationAndReportDeserializeFromBackendUtcJson() {
        val profileRaw = """
            {
              "profile": {
                "user_id": 1,
                "display_name": "田中 太郎",
                "user_type": "student",
                "college": "ITカレッジ",
                "department_name": "AIシステム科",
                "grade": 2,
                "bio": "写真サークル所属",
                "icon_url": "/dev/media/files/tok1",
                "header_url": null,
                "post_count": 3,
                "following_count": 10,
                "follower_count": 20
              },
              "posts": []
            }
        """.trimIndent()
        val profileRes = json.decodeFromString<OwnProfileResponse>(profileRaw)
        assertEquals("田中 太郎", profileRes.profile.displayName)
        assertEquals("ITカレッジ・AIシステム科 2年", profileRes.profile.affiliationLabel())
        assertEquals(3L, profileRes.profile.postCount)
        assertFalse(profileRes.profile.isStaff)

        val notifRaw = """
            {
              "notifications": [
                {
                  "notification_id": 9,
                  "notification_kind": 3,
                  "detail": "コメント: 行きます！",
                  "was_read": false,
                  "created_at": "2026-12-17T03:00:00Z",
                  "actor": {
                    "user_id": 2,
                    "display_name": "山田 花子",
                    "user_type": "student",
                    "icon_url": null
                  },
                  "post_id": 55,
                  "target_post_id": 50,
                  "target_post_preview": "中庭の紅葉がきれいです",
                  "reply_body": "行きます！",
                  "event_id": null,
                  "event_title": null
                }
              ],
              "marked_read_count": 1
            }
        """.trimIndent()
        val notifRes = json.decodeFromString<NotificationListResponse>(notifRaw)
        assertEquals(1L, notifRes.markedReadCount)
        assertEquals(1, notifRes.notifications.size)
        val n = notifRes.notifications.first()
        assertEquals(50L, n.targetPostId)
        assertEquals("中庭の紅葉がきれいです", n.targetPostPreview)
        assertEquals("行きます！", n.replyBody)
        assertFalse(n.wasRead)

        val reportRaw = """
            {
              "target_type": "post",
              "target_id": 50,
              "display_name": "田中 太郎",
              "user_type": "student",
              "summary": "本文プレビュー",
              "occurred_at": "2026-12-17T02:00:00Z",
              "already_reported": true
            }
        """.trimIndent()
        val preview = json.decodeFromString<ReportTargetPreview>(reportRaw)
        assertTrue(preview.alreadyReported)
        assertEquals("post", preview.targetType)
        assertEquals(50L, preview.targetId)
    }

    @Test
    fun reportReasonOptionsMatchProductSpecCodes() {
        assertEquals(7, ReportReasonOption.entries.size)
        assertEquals(1, ReportReasonOption.HARASSMENT.code)
        assertEquals(7, ReportReasonOption.OTHER.code)
        assertTrue(ReportReasonOption.OTHER.requiresDetail)
        assertFalse(ReportReasonOption.SPAM.requiresDetail)
    }
}
