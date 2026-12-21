package jp.kamatta.app.ui

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertSame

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

    @Test
    fun 押す先が無い投稿詳細ではコメントは押せない数だけの表示にする() {
        // 投稿詳細の本体とコメントは onClickComment も onClick も渡さない。
        // 以前は空の処理 {} を付けて、押しても何も起きないボタンを TalkBack が押せると読んでいた
        assertNull(commentActionClick(onClickComment = null, onClick = null))
    }

    @Test
    fun コメントの押す先はコメント用を先にしカードの押す先で補う() {
        val openComments: () -> Unit = {}
        val openPost: () -> Unit = {}
        // タイムライン・検索: コメント用を渡している
        assertSame(openComments, commentActionClick(onClickComment = openComments, onClick = openPost))
        // プロフィール: カードの押す先(投稿詳細)だけ
        assertSame(openPost, commentActionClick(onClickComment = null, onClick = openPost))
    }
}
