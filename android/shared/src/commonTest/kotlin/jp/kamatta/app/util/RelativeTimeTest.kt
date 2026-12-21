package jp.kamatta.app.util

import kotlin.test.Test
import kotlin.test.assertEquals

class RelativeTimeTest {
    // 2026-12-20T03:00:00Z = 日本時間 2026-12-20 12:00
    private val now = 1_797_735_600L

    @Test
    fun 一分未満はたった今() {
        assertEquals("たった今", formatRelativeTime("2026-12-20T03:00:00Z", now))
        assertEquals("たった今", formatRelativeTime("2026-12-20T02:59:01Z", now))
        // 端末の時計が遅れていて未来の時刻になっても「たった今」
        assertEquals("たった今", formatRelativeTime("2026-12-20T03:05:00Z", now))
    }

    @Test
    fun 一時間未満は分() {
        assertEquals("1分前", formatRelativeTime("2026-12-20T02:59:00Z", now))
        assertEquals("10分前", formatRelativeTime("2026-12-20T02:50:00Z", now))
        assertEquals("59分前", formatRelativeTime("2026-12-20T02:00:01Z", now))
    }

    @Test
    fun 一日未満は時間() {
        assertEquals("1時間前", formatRelativeTime("2026-12-20T02:00:00Z", now))
        assertEquals("1時間前", formatRelativeTime("2026-12-20T01:10:00Z", now))
        assertEquals("23時間前", formatRelativeTime("2026-12-19T03:00:01Z", now))
    }

    @Test
    fun 七日未満は日() {
        assertEquals("1日前", formatRelativeTime("2026-12-19T03:00:00Z", now))
        assertEquals("3日前", formatRelativeTime("2026-12-17T02:00:00Z", now))
        assertEquals("6日前", formatRelativeTime("2026-12-13T03:00:01Z", now))
    }

    @Test
    fun それより前は日本時間の日付() {
        assertEquals("12/13", formatRelativeTime("2026-12-13T03:00:00Z", now))
        // UTC では 11/30 でも日本時間では 12/1
        assertEquals("12/1", formatRelativeTime("2026-11-30T15:00:00Z", now))
        // 年が違えば年も付ける
        assertEquals("2025/12/31", formatRelativeTime("2025-12-31T01:00:00Z", now))
    }

    @Test
    fun DM一覧では日本時間の前日を昨日にする() {
        // 日本時間 12/19 08:00(28 時間前)
        assertEquals("昨日", formatRelativeTime("2026-12-18T23:00:00Z", now, yesterdayLabel = true))
        assertEquals("1日前", formatRelativeTime("2026-12-18T23:00:00Z", now))
        // 24 時間未満なら前日でも時間で出す
        assertEquals("13時間前", formatRelativeTime("2026-12-19T14:00:00Z", now, yesterdayLabel = true))
        // 前々日は日数
        assertEquals("2日前", formatRelativeTime("2026-12-18T03:00:00Z", now, yesterdayLabel = true))
    }

    @Test
    fun DM一覧の二日以上前は日本時間の暦日で数える() {
        // 2026-12-20T14:00:00Z = 日本時間 2026-12-20 23:00
        val lateNight = 1_797_775_200L
        // 日本時間 12/19 00:30(46.5 時間前)は前日なので「昨日」
        assertEquals("昨日", formatRelativeTime("2026-12-18T15:30:00Z", lateNight, yesterdayLabel = true))
        // それより古い 12/18 23:30(47.5 時間前)は「1日前」ではなく「2日前」
        assertEquals("2日前", formatRelativeTime("2026-12-18T14:30:00Z", lateNight, yesterdayLabel = true))
        // 日本時間 12/14 00:30 は暦日で 6 日前、12/13 23:30 は 7 日前なので日付
        assertEquals("6日前", formatRelativeTime("2026-12-13T15:30:00Z", lateNight, yesterdayLabel = true))
        assertEquals("12/13", formatRelativeTime("2026-12-13T14:30:00Z", lateNight, yesterdayLabel = true))
    }

    @Test
    fun 読めない文字列はそのまま() {
        assertEquals("not-a-time", formatRelativeTime("not-a-time", now))
    }

    @Test
    fun イベントの日時は日本時間の月日と曜日と時刻() {
        // 2025-11-14 は金曜日。UTC 08:00 = 日本時間 17:00
        assertEquals("11/14 (金) 17:00", formatJstEventDateTime("2025-11-14T08:00:00Z"))
        // 日本時間で日付と曜日が変わる
        assertEquals("11/15 (土) 00:30", formatJstEventDateTime("2025-11-14T15:30:00Z"))
        assertEquals("not-a-time", formatJstEventDateTime("not-a-time"))
    }
}
