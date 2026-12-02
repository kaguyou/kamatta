package jp.kamatta.app.data

import kotlinx.serialization.json.Json
import org.junit.Assert.assertEquals
import org.junit.Test

class HealthTest {
    @Test
    fun `backend の JSON を読める`() {
        val h = Json.decodeFromString<Health>("""{"status":"ok","service":"kamatta-backend"}""")
        assertEquals("ok", h.status)
        assertEquals("kamatta-backend", h.service)
    }
}
