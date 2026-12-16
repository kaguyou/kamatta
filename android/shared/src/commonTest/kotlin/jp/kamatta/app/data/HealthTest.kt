package jp.kamatta.app.data

import kotlinx.serialization.json.Json
import kotlin.test.Test
import kotlin.test.assertEquals

class HealthTest {
    /** backend の JSON を読める */
    @Test
    fun decodeBackendHealthJson() {
        val h = Json.decodeFromString<Health>("""{"status":"ok","service":"kamatta-backend"}""")
        assertEquals("ok", h.status)
        assertEquals("kamatta-backend", h.service)
    }
}
