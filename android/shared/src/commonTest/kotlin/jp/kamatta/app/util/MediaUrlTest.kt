package jp.kamatta.app.util

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

class MediaUrlTest {
    @Test
    fun nullまたは空白のみはnullを返す() {
        assertNull(resolveMediaUrl("http://10.0.2.2:8080", null))
        assertNull(resolveMediaUrl("http://10.0.2.2:8080", ""))
        assertNull(resolveMediaUrl("http://10.0.2.2:8080", "   "))
    }

    @Test
    fun 絶対urlはそのまま返す() {
        val supabase = "https://proj.supabase.co/storage/v1/object/sign/media/posts/1/a.jpg?token=abc"
        assertEquals(supabase, resolveMediaUrl("http://10.0.2.2:8080", supabase))
        assertEquals(
            "http://example.com/img.png",
            resolveMediaUrl("http://10.0.2.2:8080", "  http://example.com/img.png  "),
        )
        assertEquals(
            "HTTPS://example.com/upper.png",
            resolveMediaUrl("http://10.0.2.2:8080", "HTTPS://example.com/upper.png"),
        )
    }

    @Test
    fun ローカルストレージの相対パスをapiベースurlと結合する() {
        assertEquals(
            "http://10.0.2.2:8080/dev/media/files/tok123",
            resolveMediaUrl("http://10.0.2.2:8080", "/dev/media/files/tok123"),
        )
        // apiBaseUrl 末尾のスラッシュ有無によらず二重スラッシュにしない
        assertEquals(
            "http://10.0.2.2:8080/dev/media/files/tok123",
            resolveMediaUrl("http://10.0.2.2:8080/", "/dev/media/files/tok123"),
        )
        assertEquals(
            "http://localhost:8080/dev/media/files/tok123?v=1",
            resolveMediaUrl("http://localhost:8080", "/dev/media/files/tok123?v=1"),
        )
    }

    @Test
    fun 先頭スラッシュ無しの相対パスにもスラッシュを補って結合する() {
        assertEquals(
            "http://10.0.2.2:8080/dev/media/files/tok123",
            resolveMediaUrl("http://10.0.2.2:8080", "dev/media/files/tok123"),
        )
    }

    @Test
    fun apiベースurlが空なら相対パスをそのまま返す() {
        assertEquals("/dev/media/files/tok123", resolveMediaUrl("", "/dev/media/files/tok123"))
    }

    @Test
    fun httpとhttps以外のスキームやプロトコル相対urlは拒否する() {
        assertNull(resolveMediaUrl("http://10.0.2.2:8080", "javascript:alert(1)"))
        assertNull(resolveMediaUrl("http://10.0.2.2:8080", "file:///etc/passwd"))
        assertNull(resolveMediaUrl("http://10.0.2.2:8080", "data:image/png;base64,AAAA"))
        assertNull(resolveMediaUrl("http://10.0.2.2:8080", "//evil.example/icon.png"))
    }

    @Test
    fun 絶対署名urlのメモリキャッシュキーはクエリを外して同じ画像で一致させる() {
        val signed1 = "https://proj.supabase.co/storage/v1/object/sign/media/posts/1/a.jpg?token=aaa"
        val signed2 = "https://proj.supabase.co/storage/v1/object/sign/media/posts/1/a.jpg?token=bbb&download=1"
        val expected = "https://proj.supabase.co/storage/v1/object/sign/media/posts/1/a.jpg"

        assertEquals(expected, mediaMemoryCacheKey("http://10.0.2.2:8080", signed1))
        assertEquals(expected, mediaMemoryCacheKey("http://10.0.2.2:8080", signed2))
        assertEquals(
            "https://example.com/icon.png",
            mediaMemoryCacheKey("http://10.0.2.2:8080", "https://example.com/icon.png#frag"),
        )
        assertEquals(
            "http://example.com/plain.png",
            mediaMemoryCacheKey("http://10.0.2.2:8080", "http://example.com/plain.png"),
        )
    }

    @Test
    fun 相対の開発用urlのメモリキャッシュキーは解決後のurlをそのまま保つ() {
        assertEquals(
            "http://10.0.2.2:8080/dev/media/files/tok123",
            mediaMemoryCacheKey("http://10.0.2.2:8080", "/dev/media/files/tok123"),
        )
        assertEquals(
            "http://localhost:8080/dev/media/files/tok123?v=1",
            mediaMemoryCacheKey("http://localhost:8080", "/dev/media/files/tok123?v=1"),
        )
    }

    @Test
    fun 無効または空urlのメモリキャッシュキーはnullを返す() {
        assertNull(mediaMemoryCacheKey("http://10.0.2.2:8080", null))
        assertNull(mediaMemoryCacheKey("http://10.0.2.2:8080", "  "))
        assertNull(mediaMemoryCacheKey("http://10.0.2.2:8080", "javascript:alert(1)"))
        assertNull(mediaMemoryCacheKey("http://10.0.2.2:8080", "//evil.example/a.png"))
    }
}
