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
}
