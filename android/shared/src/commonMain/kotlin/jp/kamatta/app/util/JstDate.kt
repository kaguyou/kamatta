package jp.kamatta.app.util

import kotlin.time.Clock
import kotlin.time.ExperimentalTime
import kotlin.time.Instant

private const val JST_OFFSET_SECONDS = 9 * 3600L
private const val SECONDS_PER_DAY = 86_400L
private const val MILLIS_PER_DAY = 86_400_000L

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

/** ISO-8601(UTC) を日本時間の `yyyy-MM-dd HH:mm` にする。 */
fun formatJstDateTime(iso: String): String {
    // formatJstTime(カレンダーと共用)は読めないとき iso を返すので、日付の空で読めないことを見る
    val date = formatJstDate(iso)
    return if (date.isEmpty()) iso else "$date ${formatJstTime(iso)}"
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

/** 日本時間(JST)の暦日。Android / iOS 共通で使うため純 Kotlin で実装する。 */
data class JstDate(val year: Int, val month: Int, val day: Int) : Comparable<JstDate> {
    override fun compareTo(other: JstDate): Int {
        if (year != other.year) return year.compareTo(other.year)
        if (month != other.month) return month.compareTo(other.month)
        return day.compareTo(other.day)
    }

    fun toIsoDate(): String =
        "${year.toString().padStart(4, '0')}-${month.toString().padStart(2, '0')}-${day.toString().padStart(2, '0')}"

    fun toEpochDay(): Long = daysFromCivil(year, month, day)

    /** 曜日番号(0=日, 1=月, 2=火, 3=水, 4=木, 5=金, 6=土)。 */
    fun dayOfWeek(): Int = ((toEpochDay() + 4L).mod(7L)).toInt()

    fun dayOfWeekLabel(): String = DAY_OF_WEEK_LABELS[dayOfWeek()]

    fun plusDays(delta: Int): JstDate {
        val (y, m, d) = civilFromDays(toEpochDay() + delta.toLong())
        return JstDate(y.toInt(), m.toInt(), d.toInt())
    }

    fun plusMonths(delta: Int): JstDate {
        val totalMonths = year * 12 + (month - 1) + delta
        val targetYear = totalMonths.floorDiv(12)
        val targetMonth = totalMonths.mod(12) + 1
        val maxDay = daysInMonth(targetYear, targetMonth)
        return JstDate(targetYear, targetMonth, day.coerceAtMost(maxDay))
    }

    /** この日を含む週の日曜日(週の開始日)を返す。 */
    fun startOfWeekSunday(): JstDate = plusDays(-dayOfWeek())

    companion object {
        private val DAY_OF_WEEK_LABELS = listOf("日", "月", "火", "水", "木", "金", "土")

        fun isLeapYear(year: Int): Boolean =
            (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)

        fun daysInMonth(year: Int, month: Int): Int = when (month) {
            1, 3, 5, 7, 8, 10, 12 -> 31
            4, 6, 9, 11 -> 30
            2 -> if (isLeapYear(year)) 29 else 28
            else -> 30
        }

        fun parse(text: String): JstDate? {
            val parts = text.trim().split("-")
            if (parts.size != 3) return null
            val y = parts[0].toIntOrNull() ?: return null
            val m = parts[1].toIntOrNull() ?: return null
            val d = parts[2].toIntOrNull() ?: return null
            if (y !in 1970..2100 || m !in 1..12) return null
            if (d !in 1..daysInMonth(y, m)) return null
            return JstDate(y, m, d)
        }
    }
}

/** 日本時間(JST)の日時。 */
data class JstDateTime(
    val date: JstDate,
    val hour: Int,
    val minute: Int,
) {
    fun timeText(): String =
        "${hour.toString().padStart(2, '0')}:${minute.toString().padStart(2, '0')}"
}

/** 日本時間(UTC+9)の今日を `JstDate` で返す。テストでは `epochSeconds` を渡す。 */
@OptIn(ExperimentalTime::class)
fun todayJstDate(epochSeconds: Long = Clock.System.now().epochSeconds): JstDate {
    val days = (epochSeconds + JST_OFFSET_SECONDS).floorDiv(SECONDS_PER_DAY)
    val (y, m, d) = civilFromDays(days)
    return JstDate(y.toInt(), m.toInt(), d.toInt())
}

/** 指定年月の JST 月境界 `[YYYY-MM-01 00:00 JST, 翌月1日 00:00 JST)` を UTC ISO-8601(`Z`) で返す。 */
fun monthBoundsUtcIso(year: Int, month: Int): Pair<String, String> {
    val start = JstDate(year, month, 1)
    val nextMonth = start.plusMonths(1)
    val fromUtc = start.toEpochDay() * SECONDS_PER_DAY - JST_OFFSET_SECONDS
    val toUtc = nextMonth.toEpochDay() * SECONDS_PER_DAY - JST_OFFSET_SECONDS
    return formatUtcIso(fromUtc) to formatUtcIso(toUtc)
}

/** 指定日を含む週(日〜土)の JST 境界 `[日曜 00:00 JST, 翌日曜 00:00 JST)` を UTC ISO-8601(`Z`) で返す。 */
fun weekBoundsUtcIso(anchor: JstDate): Pair<String, String> {
    val sunday = anchor.startOfWeekSunday()
    val nextSunday = sunday.plusDays(7)
    val fromUtc = sunday.toEpochDay() * SECONDS_PER_DAY - JST_OFFSET_SECONDS
    val toUtc = nextSunday.toEpochDay() * SECONDS_PER_DAY - JST_OFFSET_SECONDS
    return formatUtcIso(fromUtc) to formatUtcIso(toUtc)
}

/** ISO-8601 時刻文字列を日本時間の `JstDateTime` に変換する。読めなければ null。 */
@OptIn(ExperimentalTime::class)
fun parseIsoToJstDateTime(iso: String): JstDateTime? {
    val instant = runCatching { Instant.parse(iso) }.getOrNull() ?: return null
    val jstSeconds = instant.epochSeconds + JST_OFFSET_SECONDS
    val (y, m, d) = civilFromDays(jstSeconds.floorDiv(SECONDS_PER_DAY))
    val secOfDay = jstSeconds.mod(SECONDS_PER_DAY)
    val hour = (secOfDay / 3600).toInt()
    val minute = (secOfDay % 3600 / 60).toInt()
    return JstDateTime(JstDate(y.toInt(), m.toInt(), d.toInt()), hour, minute)
}

/** ISO-8601 時刻を日本時間の `HH:mm` に変換する。読めなければそのまま返す。 */
fun formatJstTime(iso: String): String = parseIsoToJstDateTime(iso)?.timeText() ?: iso

/** 予定・イベントの開始〜終了を日本時間で見やすく整形する。 */
fun formatJstScheduleRange(startsAtIso: String, endsAtIso: String, allDay: Boolean): String {
    val s = parseIsoToJstDateTime(startsAtIso) ?: return "$startsAtIso 〜 $endsAtIso"
    val e = parseIsoToJstDateTime(endsAtIso) ?: return "$startsAtIso 〜 $endsAtIso"
    return if (allDay) {
        if (s.date == e.date) {
            "${s.date.month}月${s.date.day}日（${s.date.dayOfWeekLabel()}）終日"
        } else {
            "${s.date.month}月${s.date.day}日（${s.date.dayOfWeekLabel()}）〜 ${e.date.month}月${e.date.day}日（${e.date.dayOfWeekLabel()}）終日"
        }
    } else if (s.date == e.date) {
        "${s.date.month}月${s.date.day}日（${s.date.dayOfWeekLabel()}）${s.timeText()}〜${e.timeText()}"
    } else {
        "${s.date.month}/${s.date.day} ${s.timeText()} 〜 ${e.date.month}/${e.date.day} ${e.timeText()}"
    }
}

/**
 * 予定またはイベントが指定の日本時間の日(`target`)に表示されるべきか判定する。
 * - 終日予定: `開始日 <= target <= 終了日`
 * - 時刻あり: 予定区間 `[startsAt, endsAt)` が `[target 00:00 JST, 翌日 00:00 JST)` と重なる
 */
@OptIn(ExperimentalTime::class)
fun doesItemOccurOnJstDate(
    startsAtIso: String,
    endsAtIso: String,
    allDay: Boolean,
    target: JstDate,
): Boolean {
    if (allDay) {
        val s = parseIsoToJstDateTime(startsAtIso)?.date ?: return false
        val e = parseIsoToJstDateTime(endsAtIso)?.date ?: return false
        return target >= s && target <= e
    }
    val startInstant = runCatching { Instant.parse(startsAtIso) }.getOrNull() ?: return false
    val endInstant = runCatching { Instant.parse(endsAtIso) }.getOrNull() ?: return false
    val dayStartUtc = target.toEpochDay() * SECONDS_PER_DAY - JST_OFFSET_SECONDS
    val dayEndUtc = dayStartUtc + SECONDS_PER_DAY
    return startInstant.epochSeconds < dayEndUtc && endInstant.epochSeconds > dayStartUtc
}

/** 日本時間の日付(`YYYY-MM-DD`)と時刻(`HH:MM`)を UTC ISO-8601(`Z`) に変換する。不正なら null。 */
fun jstDateAndTimeToUtcIso(dateText: String, timeText: String): String? {
    val date = JstDate.parse(dateText) ?: return null
    val timeParts = timeText.trim().split(":")
    if (timeParts.size != 2) return null
    val hour = timeParts[0].toIntOrNull() ?: return null
    val minute = timeParts[1].toIntOrNull() ?: return null
    if (hour !in 0..23 || minute !in 0..59) return null
    val utcSec = date.toEpochDay() * SECONDS_PER_DAY + hour * 3600L + minute * 60L - JST_OFFSET_SECONDS
    return formatUtcIso(utcSec)
}

/** 日本時間の日付(`YYYY-MM-DD`)の 00:00 JST(終日予定用)を UTC ISO-8601(`Z`) に変換する。不正なら null。 */
fun jstAllDayDateToUtcIso(dateText: String): String? {
    val date = JstDate.parse(dateText) ?: return null
    val utcSec = date.toEpochDay() * SECONDS_PER_DAY - JST_OFFSET_SECONDS
    return formatUtcIso(utcSec)
}

/** 暦の (年, 月, 日) を 1970-01-01 からの日数にする(Howard Hinnant の days_from_civil)。 */
internal fun daysFromCivil(year: Int, month: Int, day: Int): Long {
    val y = year.toLong() - if (month <= 2) 1L else 0L
    val era = y.floorDiv(400L)
    val yoe = y - era * 400L
    val mp = month.toLong() + if (month > 2) -3L else 9L
    val doy = (153L * mp + 2L) / 5L + day.toLong() - 1L
    val doe = yoe * 365L + yoe / 4L - yoe / 100L + doy
    return era * 146_097L + doe - 719_468L
}

private fun formatUtcIso(epochSeconds: Long): String {
    val days = epochSeconds.floorDiv(SECONDS_PER_DAY)
    val secOfDay = epochSeconds.mod(SECONDS_PER_DAY)
    val (y, m, d) = civilFromDays(days)
    val h = secOfDay / 3600
    val min = secOfDay % 3600 / 60
    val sec = secOfDay % 60
    return "${y.toString().padStart(4, '0')}-${m.toString().padStart(2, '0')}-${d.toString().padStart(2, '0')}T" +
        "${h.toString().padStart(2, '0')}:${min.toString().padStart(2, '0')}:${sec.toString().padStart(2, '0')}Z"
}

/** この日(JST)の 00:00 を UTC の epoch 秒で返す。 */
fun JstDate.startEpochSecondsUtc(): Long = toEpochDay() * SECONDS_PER_DAY - JST_OFFSET_SECONDS

/** ISO-8601 時刻を epoch 秒にする。読めなければ null。 */
@OptIn(ExperimentalTime::class)
fun isoToEpochSeconds(iso: String): Long? = runCatching { Instant.parse(iso) }.getOrNull()?.epochSeconds

/** 日本時間の今の時刻を、その日の 0:00 からの分で返す(週表示の現在時刻の線)。テストでは `epochSeconds` を渡す。 */
@OptIn(ExperimentalTime::class)
fun nowJstMinuteOfDay(epochSeconds: Long = Clock.System.now().epochSeconds): Int =
    ((epochSeconds + JST_OFFSET_SECONDS).mod(SECONDS_PER_DAY) / 60).toInt()

/** Material3 `DatePicker` が扱う UTC 00:00 のエポックミリ秒へ変換する。 */
fun JstDate.toUtcMidnightMillis(): Long = toEpochDay() * MILLIS_PER_DAY

/** Material3 `DatePicker` の `selectedDateMillis`(UTC 00:00)を `JstDate` へ変換する。 */
fun jstDateFromUtcMidnightMillis(utcMidnightMillis: Long): JstDate {
    val (y, m, d) = civilFromDays(utcMidnightMillis.floorDiv(MILLIS_PER_DAY))
    return JstDate(y.toInt(), m.toInt(), d.toInt())
}

/** Material3 `TimePicker` の時・分を `HH:mm` に整形する。 */
fun formatHourMinute(hour: Int, minute: Int): String {
    require(hour in 0..23 && minute in 0..59) { "不正な時刻: $hour:$minute" }
    return "${hour.toString().padStart(2, '0')}:${minute.toString().padStart(2, '0')}"
}

/** `HH:mm` を `(hour, minute)` へ解釈する。不正なら null。 */
fun parseHourMinute(text: String): Pair<Int, Int>? {
    val parts = text.trim().split(":")
    if (parts.size != 2) return null
    val h = parts[0].toIntOrNull() ?: return null
    val m = parts[1].toIntOrNull() ?: return null
    if (h !in 0..23 || m !in 0..59) return null
    return h to m
}

/** `yyyy-MM-dd HH:mm` または `yyyy-MM-ddTHH:mm` を `(日付, 時刻)` に分ける。不正なら null。 */
fun splitJstDateTime(raw: String): Pair<String, String>? {
    val normalized = raw.trim().replace('T', ' ')
    val parts = normalized.split(' ').filter { it.isNotEmpty() }
    if (parts.size != 2) return null
    if (JstDate.parse(parts[0]) == null || parseHourMinute(parts[1]) == null) return null
    return parts[0] to parts[1]
}

/**
 * 投稿・通知・DM などの相対時刻(デザインの「10分前」「1時間前」「3日前」)。
 * 1 分未満は「たった今」、1 時間未満は「N分前」、24 時間未満は「N時間前」、7 日未満は「N日前」、
 * それより前は日本時間の日付(今年なら `M/d`、違う年なら `yyyy/M/d`)。
 * [yesterdayLabel] が true の画面(DM 一覧の「昨日」)は、24 時間以上前の日付を日本時間の暦日の差で数える:
 * 前日なら「昨日」、2〜6 日前なら「N日前」、7 日以上前なら日付。経過時間で数えると、前日の 0:30 が「昨日」なのに
 * 前々日の 23:30 が「1日前」になり、古いほうが新しく見えるため(並びの順と表示の順を揃える)。
 * 未来の時刻(端末の時計のずれ)は「たった今」。読めない文字列はそのまま返す。テストでは [nowEpochSeconds] を渡す。
 */
@OptIn(ExperimentalTime::class)
fun formatRelativeTime(
    iso: String,
    nowEpochSeconds: Long = Clock.System.now().epochSeconds,
    yesterdayLabel: Boolean = false,
): String {
    val then = isoToEpochSeconds(iso) ?: return iso
    val diff = nowEpochSeconds - then
    return when {
        diff < 60 -> "たった今"
        diff < 3600 -> "${diff / 60}分前"
        diff < SECONDS_PER_DAY -> "${diff / 3600}時間前"
        yesterdayLabel -> {
            val calendarDays = todayJstDate(nowEpochSeconds).toEpochDay() - todayJstDate(then).toEpochDay()
            when {
                calendarDays <= 1L -> "昨日"
                calendarDays < 7L -> "${calendarDays}日前"
                else -> formatJstShortDate(then, nowEpochSeconds)
            }
        }
        diff < 7 * SECONDS_PER_DAY -> "${diff / SECONDS_PER_DAY}日前"
        else -> formatJstShortDate(then, nowEpochSeconds)
    }
}

/** 相対時刻の古いほう: 日本時間の日付(今年なら `M/d`、違う年なら `yyyy/M/d`)。 */
private fun formatJstShortDate(epochSeconds: Long, nowEpochSeconds: Long): String {
    val date = todayJstDate(epochSeconds)
    return if (date.year == todayJstDate(nowEpochSeconds).year) {
        "${date.month}/${date.day}"
    } else {
        "${date.year}/${date.month}/${date.day}"
    }
}

/** イベントの日時を日本時間の `M/d (曜) HH:mm` にする(fragment_events.xml の「11/14 (金) 17:00」)。読めなければそのまま返す。 */
fun formatJstEventDateTime(iso: String): String {
    val dt = parseIsoToJstDateTime(iso) ?: return iso
    return "${dt.date.month}/${dt.date.day} (${dt.date.dayOfWeekLabel()}) ${dt.timeText()}"
}
