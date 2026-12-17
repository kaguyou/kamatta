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

/** ISO-8601(UTC) を日本時間の `yyyy-MM-dd` にする。 */
@OptIn(ExperimentalTime::class)
fun formatJstDate(iso: String): String {
    val instant = runCatching { Instant.parse(iso) }.getOrNull() ?: return ""
    val jstSeconds = instant.epochSeconds + JST_OFFSET_SECONDS
    val (y, m, d) = civilFromDays(jstSeconds.floorDiv(SECONDS_PER_DAY))
    return "${y.toString().padStart(4, '0')}-${m.toString().padStart(2, '0')}-${d.toString().padStart(2, '0')}"
}

/** ISO-8601(UTC) を日本時間の `HH:mm` にする。 */
@OptIn(ExperimentalTime::class)
fun formatJstTime(iso: String): String {
    val instant = runCatching { Instant.parse(iso) }.getOrNull() ?: return ""
    val jstSeconds = instant.epochSeconds + JST_OFFSET_SECONDS
    val secondOfDay = jstSeconds.mod(SECONDS_PER_DAY)
    val hour = secondOfDay / 3600
    val minute = secondOfDay % 3600 / 60
    return "${hour.toString().padStart(2, '0')}:${minute.toString().padStart(2, '0')}"
}

/** ISO-8601(UTC) を日本時間の `yyyy-MM-dd HH:mm` にする。 */
fun formatJstDateTime(iso: String): String {
    val date = formatJstDate(iso)
    val time = formatJstTime(iso)
    return if (date.isEmpty() || time.isEmpty()) iso else "$date $time"
}

/** 日本時間の `yyyy-MM-dd` と `HH:mm` を UTC の ISO-8601(`...Z`) に変換する。不正なら null。 */
fun parseJstDateTimeToUtcIso(dateYmd: String, timeHm: String): String? {
    val dParts = dateYmd.trim().split("-")
    val tParts = timeHm.trim().split(":")
    if (dParts.size != 3 || tParts.size != 2) return null
    val y = dParts[0].toLongOrNull() ?: return null
    val m = dParts[1].toLongOrNull() ?: return null
    val d = dParts[2].toLongOrNull() ?: return null
    val hour = tParts[0].toLongOrNull() ?: return null
    val minute = tParts[1].toLongOrNull() ?: return null
    if (y !in 1970..2100 || m !in 1..12 || d !in 1..31 || hour !in 0..23 || minute !in 0..59) {
        return null
    }
    val days = daysFromCivil(y, m, d)
    // 2/30 のような存在しない日付を弾く
    if (civilFromDays(days) != Triple(y, m, d)) return null
    val utcSeconds = days * SECONDS_PER_DAY + hour * 3600 + minute * 60 - JST_OFFSET_SECONDS
    val (uy, um, ud) = civilFromDays(utcSeconds.floorDiv(SECONDS_PER_DAY))
    val uSecOfDay = utcSeconds.mod(SECONDS_PER_DAY)
    val uh = uSecOfDay / 3600
    val umin = uSecOfDay % 3600 / 60
    return "${uy.toString().padStart(4, '0')}-${um.toString().padStart(2, '0')}-${ud.toString().padStart(2, '0')}T${uh.toString().padStart(2, '0')}:${umin.toString().padStart(2, '0')}:00Z"
}

/** 日本時間の `yyyy-MM-dd HH:mm` または `yyyy-MM-ddTHH:mm` を UTC ISO-8601(`...Z`) に変換する。 */
fun parseJstDateTimeStringToUtcIso(raw: String): String? {
    val normalized = raw.trim().replace('T', ' ')
    val parts = normalized.split(' ').filter { it.isNotEmpty() }
    if (parts.size != 2) return null
    return parseJstDateTimeToUtcIso(parts[0], parts[1])
}

/** 暦の (年, 月, 日) を 1970-01-01 からの日数にする(Howard Hinnant の days_from_civil)。 */
private fun daysFromCivil(year: Long, month: Long, day: Long): Long {
    val y = year - if (month <= 2) 1 else 0
    val era = y.floorDiv(400)
    val yoe = y - era * 400
    val doy = (153 * (month + if (month > 2) -3 else 9) + 2) / 5 + day - 1
    val doe = yoe * 365 + yoe / 4 - yoe / 100 + doy
    return era * 146_097 + doe - 719_468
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
