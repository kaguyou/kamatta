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

    @Test
    fun JSTの月境界と週境界をUTCのISO8601で計算する() {
        // 2026年12月(JST): 12/1 00:00 JST = 11/30 15:00Z, 1/1 00:00 JST = 12/31 15:00Z
        val (decFrom, decTo) = monthBoundsUtcIso(2026, 12)
        assertEquals("2026-11-30T15:00:00Z", decFrom)
        assertEquals("2026-12-31T15:00:00Z", decTo)

        // うるう年2028年2月
        val (febFrom, febTo) = monthBoundsUtcIso(2028, 2)
        assertEquals("2028-01-31T15:00:00Z", febFrom)
        assertEquals("2028-02-29T15:00:00Z", febTo)

        // 2026-12-17 は木曜(4) → 週の日曜は 12/13、翌日曜は 12/20
        val thu = JstDate(2026, 12, 17)
        assertEquals(4, thu.dayOfWeek())
        assertEquals("木", thu.dayOfWeekLabel())
        assertEquals(JstDate(2026, 12, 13), thu.startOfWeekSunday())
        val (wFrom, wTo) = weekBoundsUtcIso(thu)
        assertEquals("2026-12-12T15:00:00Z", wFrom)
        assertEquals("2026-12-19T15:00:00Z", wTo)
    }

    @Test
    fun 予定のJST日付一致判定と範囲整形が日付またぎと終日を正しく扱う() {
        // 1日終日予定: 2026-12-01 (2026-11-30T15:00:00Z)
        val dec1Utc = jstAllDayDateToUtcIso("2026-12-01")
        assertEquals("2026-11-30T15:00:00Z", dec1Utc)
        assertEquals(true, doesItemOccurOnJstDate(dec1Utc!!, dec1Utc, true, JstDate(2026, 12, 1)))
        assertEquals(false, doesItemOccurOnJstDate(dec1Utc, dec1Utc, true, JstDate(2026, 11, 30)))
        assertEquals(false, doesItemOccurOnJstDate(dec1Utc, dec1Utc, true, JstDate(2026, 12, 2)))
        assertEquals("12月1日（火）終日", formatJstScheduleRange(dec1Utc, dec1Utc, true))

        // 日付またぎ時刻付き予定: 12/17 22:00 JST 〜 12/18 01:00 JST
        val sUtc = jstDateAndTimeToUtcIso("2026-12-17", "22:00")!!
        val eUtc = jstDateAndTimeToUtcIso("2026-12-18", "01:00")!!
        assertEquals("2026-12-17T13:00:00Z", sUtc)
        assertEquals("2026-12-17T16:00:00Z", eUtc)
        assertEquals(true, doesItemOccurOnJstDate(sUtc, eUtc, false, JstDate(2026, 12, 17)))
        assertEquals(true, doesItemOccurOnJstDate(sUtc, eUtc, false, JstDate(2026, 12, 18)))
        assertEquals(false, doesItemOccurOnJstDate(sUtc, eUtc, false, JstDate(2026, 12, 19)))

        // 00:00 ちょうど終了の予定は翌日には含めない
        val midnightUtc = jstDateAndTimeToUtcIso("2026-12-18", "00:00")!!
        assertEquals(true, doesItemOccurOnJstDate(sUtc, midnightUtc, false, JstDate(2026, 12, 17)))
        assertEquals(false, doesItemOccurOnJstDate(sUtc, midnightUtc, false, JstDate(2026, 12, 18)))

        // 存在しない日付(2/30)は null
        assertEquals(null, JstDate.parse("2026-02-30"))
        assertEquals(null, jstDateAndTimeToUtcIso("2026-12-17", "25:00"))
    }

    @Test
    fun DatePickerとTimePicker用の日時変換がうるう日や0埋めを正しく扱う() {
        val dec24 = JstDate(2026, 12, 24)
        assertEquals(dec24, jstDateFromUtcMidnightMillis(dec24.toUtcMidnightMillis()))

        val leapDay = JstDate(2028, 2, 29)
        assertEquals(leapDay, jstDateFromUtcMidnightMillis(leapDay.toUtcMidnightMillis()))

        val epoch = JstDate(1970, 1, 1)
        assertEquals(0L, epoch.toUtcMidnightMillis())
        assertEquals(epoch, jstDateFromUtcMidnightMillis(0L))

        assertEquals("09:05", formatHourMinute(9, 5))
        assertEquals("00:00", formatHourMinute(0, 0))
        assertEquals("23:59", formatHourMinute(23, 59))
        assertEquals(9 to 5, parseHourMinute("09:05"))
        assertEquals(null, parseHourMinute("24:00"))
        assertEquals(null, parseHourMinute("invalid"))
        assertEquals("2026-12-23" to "23:59", splitJstDateTime("2026-12-23 23:59"))
        assertEquals("2026-12-23" to "23:59", splitJstDateTime("2026-12-23T23:59"))
        assertEquals(null, splitJstDateTime("2026-12-23"))
    }
}
