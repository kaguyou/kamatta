package jp.kamatta.app.util

import kotlin.time.Clock
import kotlin.time.ExperimentalTime
import kotlin.time.Instant

private const val JST_OFFSET_SECONDS = 9 * 3600L
private const val SECONDS_PER_DAY = 86_400L

/** 日本時間(UTC+9)の今日を `yyyy-MM-dd` で返す。テストでは `epochSeconds` を渡す。 */
@OptIn(ExperimentalTime::class)
fun todayJst(epochSeconds: Long = Clock.System.now().epochSeconds): String {
    val days = (epochSeconds + JST_OFFSET_SECONDS).floorDiv(SECONDS_PER_DAY)
    val (y, m, d) = civilFromDays(days)
    return "${y.toString().padStart(4, '0')}-${m.toString().padStart(2, '0')}-${d.toString().padStart(2, '0')}"
}

/**
 * API が返す ISO-8601 の時刻(backend は `2026-12-17T02:00:00Z` の UTC で返す)を、
 * 日本時間の `M/d HH:mm` にする。読めない文字列はそのまま返す。
 */
@OptIn(ExperimentalTime::class)
fun formatJstMonthDayTime(iso: String): String {
    val instant = runCatching { Instant.parse(iso) }.getOrNull() ?: return iso
    val jstSeconds = instant.epochSeconds + JST_OFFSET_SECONDS
    val (_, m, d) = civilFromDays(jstSeconds.floorDiv(SECONDS_PER_DAY))
    val secondOfDay = jstSeconds.mod(SECONDS_PER_DAY)
    val hour = secondOfDay / 3600
    val minute = secondOfDay % 3600 / 60
    return "$m/$d ${hour.toString().padStart(2, '0')}:${minute.toString().padStart(2, '0')}"
}

/** 1970-01-01 からの日数を暦の (年, 月, 日) にする(Howard Hinnant の civil_from_days)。 */
private fun civilFromDays(daysSinceEpoch: Long): Triple<Long, Long, Long> {
    val z = daysSinceEpoch + 719_468
    val era = z.floorDiv(146_097L)
    val doe = z - era * 146_097
    val yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365
    val doy = doe - (365 * yoe + yoe / 4 - yoe / 100)
    val mp = (5 * doy + 2) / 153
    val d = doy - (153 * mp + 2) / 5 + 1
    val m = if (mp < 10) mp + 3 else mp - 9
    val y = yoe + era * 400 + if (m <= 2) 1 else 0
    return Triple(y, m, d)
}
