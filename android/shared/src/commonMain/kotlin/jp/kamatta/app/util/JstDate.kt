package jp.kamatta.app.util

import kotlin.time.Clock
import kotlin.time.ExperimentalTime

/** 日本時間(UTC+9)の今日を `yyyy-MM-dd` で返す。テストでは `epochSeconds` を渡す。 */
@OptIn(ExperimentalTime::class)
fun todayJst(epochSeconds: Long = Clock.System.now().epochSeconds): String {
    val days = (epochSeconds + 9 * 3600).floorDiv(86_400L)
    return civilFromDays(days)
}

/** 1970-01-01 からの日数を暦の日付にする(Howard Hinnant の civil_from_days)。 */
private fun civilFromDays(daysSinceEpoch: Long): String {
    val z = daysSinceEpoch + 719_468
    val era = z.floorDiv(146_097L)
    val doe = z - era * 146_097
    val yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365
    val doy = doe - (365 * yoe + yoe / 4 - yoe / 100)
    val mp = (5 * doy + 2) / 153
    val d = doy - (153 * mp + 2) / 5 + 1
    val m = if (mp < 10) mp + 3 else mp - 9
    val y = yoe + era * 400 + if (m <= 2) 1 else 0
    return "${y.toString().padStart(4, '0')}-${m.toString().padStart(2, '0')}-${d.toString().padStart(2, '0')}"
}
