package jp.kamatta.app.util

import kotlin.test.Test
import kotlin.test.assertEquals

class JstDateTest {
    @Test
    fun 日本時間の日付を返す() {
        assertEquals("1970-01-01", todayJst(0))
        // 2026-12-17T14:59:59Z = 日本時間 23:59:59 → 17 日
        assertEquals("2026-12-17", todayJst(1_797_519_599))
        // 2026-12-17T15:00:00Z = 日本時間 0:00 → 18 日
        assertEquals("2026-12-18", todayJst(1_797_519_600))
        // うるう日
        assertEquals("2028-02-29", todayJst(1_835_362_800))
    }

    @Test
    fun UTCの時刻を日本時間の月日と時分にする() {
        // backend は DateTime<Utc> を Z 付きで返す
        assertEquals("12/17 11:00", formatJstMonthDayTime("2026-12-17T02:00:00Z"))
        // 日本時間で日付が変わる
        assertEquals("12/18 00:30", formatJstMonthDayTime("2026-12-17T15:30:00Z"))
        // 年をまたぐ・1 桁の月日
        assertEquals("1/1 08:05", formatJstMonthDayTime("2026-12-31T23:05:00Z"))
        // 小数秒が付いても読める
        assertEquals("12/17 11:00", formatJstMonthDayTime("2026-12-17T02:00:00.123456Z"))
        // オフセット付きも同じ時刻になる
        assertEquals("12/17 11:00", formatJstMonthDayTime("2026-12-17T11:00:00+09:00"))
        // 読めないものはそのまま
        assertEquals("not-a-time", formatJstMonthDayTime("not-a-time"))
    }

    @Test
    fun 日本時間の日付と時刻の入力をUTCのISO形式へ相互変換できる() {
        assertEquals("2026-12-18", formatJstDate("2026-12-17T15:30:00Z"))
        assertEquals("00:30", formatJstTime("2026-12-17T15:30:00Z"))
        assertEquals("2026-12-18 00:30", formatJstDateTime("2026-12-17T15:30:00Z"))
        assertEquals("2026-12-17T15:30:00Z", parseJstDateTimeToUtcIso("2026-12-18", "00:30"))
        assertEquals("2026-12-18T08:00:00Z", parseJstDateTimeStringToUtcIso("2026-12-18 17:00"))
        assertEquals(null, parseJstDateTimeToUtcIso("2026-02-30", "10:00"))
        assertEquals(null, parseJstDateTimeToUtcIso("2026-12-18", "25:00"))
    }
}
