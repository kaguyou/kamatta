package jp.kamatta.app.ui

import kotlin.test.Test
import kotlin.test.assertEquals

class PostCardTest {
    @Test
    fun 投稿日時はUTCを切り出さず日本時間で出す() {
        // 以前は文字列を切り出していたので "12/17 15:30" と UTC のまま出ていた
        assertEquals("12/18 00:30", formatPostedAt("2026-12-17T15:30:00Z"))
        assertEquals("12/17 11:00", formatPostedAt("2026-12-17T02:00:00Z"))
        // 年をまたぐ
        assertEquals("1/1 08:05", formatPostedAt("2026-12-31T23:05:00Z"))
        // 読めないものはそのまま
        assertEquals("不明", formatPostedAt("不明"))
    }
}
