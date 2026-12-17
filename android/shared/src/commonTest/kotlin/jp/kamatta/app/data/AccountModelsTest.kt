package jp.kamatta.app.data

import kotlin.test.Test
import kotlin.test.assertEquals

class AccountModelsTest {
    private val json = HttpAccountApi.defaultJson

    @Test
    fun セッション確認とログインと登録のJSONをbackendの形どおりに読める() {
        val session = json.decodeFromString<SessionCheckResponse>(
            """{"status":"logged_in","user_id":42}"""
        )
        assertEquals("logged_in", session.status)
        assertEquals(42L, session.userId)

        val login = json.decodeFromString<LoginResponse>(
            """{"status":"success","user_id":7,"token":"abc","expires_at":"2027-01-16T10:00:00Z"}"""
        )
        assertEquals("success", login.status)
        assertEquals("abc", login.token)

        val check = json.decodeFromString<RegisterCheckResponse>(
            """{"status":"deleted_within_30_days","deleted_at":"2026-12-10T00:00:00Z","restore_deadline":"2027-01-09T00:00:00Z"}"""
        )
        assertEquals("deleted_within_30_days", check.status)
        assertEquals("2027-01-09T00:00:00Z", check.restoreDeadline)

        val settings = json.decodeFromString<UserSettingsResponse>(
            """{"user_id":1,"display_name":"田中 太郎","user_type":"student","college":null,"department_name":null,"grade":2,"email":"a024c0001@g.neec.ac.jp","notify_on":true,"disabled_notification_kinds":[1,9]}"""
        )
        assertEquals("田中 太郎", settings.displayName)
        assertEquals(listOf(1, 9), settings.disabledNotificationKinds)
    }

    @Test
    fun 開発用IDトークンを仕様どおりに組み立てられる() {
        assertEquals(
            "dev:u1:a024c0001@g.neec.ac.jp",
            buildDevIdToken(" u1 ", " a024c0001@g.neec.ac.jp "),
        )
    }

    @Test
    fun 通知種別は1から9の9件が揃っている() {
        assertEquals((1..9).toList(), NotificationKind.entries.map { it.code })
    }
}
