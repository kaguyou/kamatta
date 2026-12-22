package jp.kamatta.app.ui

import jp.kamatta.app.data.CalendarEventItemDto
import jp.kamatta.app.data.ScheduleCategoryOption
import jp.kamatta.app.data.UserScheduleItemDto
import jp.kamatta.app.util.JstDate
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

// 第 2 段 C: カレンダー・予定の追加・編集・学内マップの表示の関数(CalendarParts.kt)
class CalendarPartsTest {
    private val today = JstDate(2026, 11, 12)

    private fun schedule(
        category: Int = ScheduleCategoryOption.CLASS.code,
        place: String? = "3号館 201",
        allDay: Boolean = false,
        // backend は UTC(Z)で返す。13:00〜14:30 JST
        startsAt: String = "2026-11-12T04:00:00Z",
        endsAt: String = "2026-11-12T05:30:00Z",
    ) = CalendarDayEntry.Schedule(
        UserScheduleItemDto(
            scheduleId = 1,
            userId = 10,
            title = "経済学入門 休講",
            category = category,
            categoryLabel = ScheduleCategoryOption.fromCode(category).label,
            startsAt = startsAt,
            endsAt = endsAt,
            allDay = allDay,
            place = place,
            memo = null,
        ),
    )

    private fun event(
        eventStatus: Int = 1,
        isParticipating: Boolean = true,
        place: String = "中央図書館 3F 305",
    ) = CalendarDayEntry.Event(
        CalendarEventItemDto(
            eventId = 5,
            eventTitle = "おすすめの本トーク会",
            organizerId = 99,
            organizerDisplayName = "読書サークル",
            startsAt = "2026-11-12T04:00:00Z",
            endsAt = "2026-11-12T05:00:00Z",
            venueType = 1,
            facilityId = 3,
            place = place,
            eventStatus = eventStatus,
            cancelReason = null,
            isParticipating = isParticipating,
            isMine = false,
        ),
    )

    @Test
    fun カテゴリの色の組はXMLの札の色() {
        val cls = scheduleCategoryColors(ScheduleCategoryOption.CLASS.code)
        assertEquals(KamattaColors.CategoryClass, cls.main)
        assertEquals(KamattaColors.CE3F0FA, cls.container)
        assertEquals(KamattaColors.C0B4F85, cls.onContainer)
        assertEquals(KamattaColors.CFBE9E0, scheduleCategoryColors(ScheduleCategoryOption.ASSIGNMENT.code).container)
        assertEquals(KamattaColors.C6B4800, scheduleCategoryColors(ScheduleCategoryOption.EVENT.code).onContainer)
        assertEquals(KamattaColors.C7D3567, scheduleCategoryColors(ScheduleCategoryOption.PRIVATE.code).onContainer)
        assertEquals(KamattaColors.Success, scheduleCategoryColors(ScheduleCategoryOption.PART_TIME.code).onContainer)
        // 知らない番号は「その他」と同じ
        assertEquals(scheduleCategoryColors(ScheduleCategoryOption.OTHER.code), scheduleCategoryColors(99))
        assertEquals(KamattaColors.CategoryOther, scheduleCategoryColor(99))
    }

    @Test
    fun 週表示の札はイベントとバイトをXMLの色にし中止は赤() {
        val ev = weekBlockColors(event())
        assertEquals(KamattaColors.Primary, ev.main)
        assertEquals(KamattaColors.CFFF0B8, ev.container)
        assertEquals(KamattaColors.C6B4600, ev.onContainer)
        // 自分の予定でもカテゴリが「イベント」なら同じ色
        assertEquals(ev, weekBlockColors(schedule(category = ScheduleCategoryOption.EVENT.code)))
        val partTime = weekBlockColors(schedule(category = ScheduleCategoryOption.PART_TIME.code))
        assertEquals(KamattaColors.C2F9E5B, partTime.main)
        assertEquals(KamattaColors.SuccessContainer, partTime.container)
        assertEquals(scheduleCategoryColors(ScheduleCategoryOption.CLASS.code), weekBlockColors(schedule()))
        val canceled = weekBlockColors(event(eventStatus = 2))
        assertEquals(KamattaColors.Error, canceled.main)
        assertEquals(KamattaColors.ErrorContainer, canceled.container)
        assertEquals(KamattaColors.ErrorDark, canceled.onContainer)
    }

    @Test
    fun 中止のイベントだけをisCanceledEventとみなす() {
        assertTrue(event(eventStatus = 2).isCanceledEvent())
        assertFalse(event(eventStatus = 1).isCanceledEvent())
        assertFalse(schedule().isCanceledEvent())
    }

    @Test
    fun 予定の行の時刻はJSTの開始と終了で終日は終日だけ() {
        assertEquals("13:00" to "〜14:30", dayEntryTimeLabels(schedule()))
        assertEquals("終日" to null, dayEntryTimeLabels(schedule(allDay = true)))
    }

    @Test
    fun 予定の行の題名の下は場所と状態() {
        assertEquals("3号館 201 · 自分で追加", dayEntrySubtitle(schedule()))
        assertEquals("自分で追加", dayEntrySubtitle(schedule(place = " ")))
        assertEquals("自分で追加", dayEntrySubtitle(schedule(place = null)))
        assertEquals("中央図書館 3F 305 · 参加中", dayEntrySubtitle(event()))
        assertEquals("中央図書館 3F 305 · 読書サークル", dayEntrySubtitle(event(isParticipating = false)))
        assertEquals("中庭 · 主催者が中止しました", dayEntrySubtitle(event(eventStatus = 2, place = "中庭")))
    }

    @Test
    fun 予定の行の札はカテゴリ名でイベントはイベント() {
        assertEquals("課題・試験", dayEntryCategoryLabel(schedule(category = ScheduleCategoryOption.ASSIGNMENT.code)))
        assertEquals("イベント", dayEntryCategoryLabel(event()))
    }

    @Test
    fun 予定一覧の見出しは今日だけ今日を付ける() {
        assertEquals("今日 11月12日（木）", daySectionTitle(today, today))
        assertEquals("11月13日（金）", daySectionTitle(today.plusDays(1), today))
    }

    @Test
    fun 予定一覧の件数は絞り込み中ならカテゴリ名を足す() {
        assertEquals("予定 5件", daySectionCount(5, null))
        assertEquals("予定 1件 · 課題・試験のみ", daySectionCount(1, ScheduleCategoryOption.ASSIGNMENT.code))
    }

    @Test
    fun 期間の題名は年を分けて月をまたぐ週は終わりにも月を付ける() {
        assertEquals(PeriodTitle("2026年", "11月"), monthPeriodTitle(2026, 11))
        assertEquals(PeriodTitle("2026年", "11月8日〜14日"), weekPeriodTitle(JstDate(2026, 11, 8)))
        assertEquals(PeriodTitle("2026年", "11月29日〜12月5日"), weekPeriodTitle(JstDate(2026, 11, 29)))
        assertEquals(PeriodTitle("2026年", "12月27日〜1月2日"), weekPeriodTitle(JstDate(2026, 12, 27)))
    }

    @Test
    fun ピッカーの日付は月と日と曜日で不正ならnull() {
        assertEquals("11/12 (木)", formatPickerDate("2026-11-12"))
        assertEquals("1/1 (金)", formatPickerDate("2027-01-01"))
        assertNull(formatPickerDate("2026-13-01"))
        assertNull(formatPickerDate(""))
    }

    @Test
    fun マップの時刻は今日なら時刻だけでほかの日は日付も付ける() {
        // 2026-11-12 13:00 JST
        assertEquals("13:00", mapEntryTimeLabel("2026-11-12T04:00:00Z", today))
        // 2026-11-13 00:30 JST(UTC では 12 日)
        assertEquals("11/13 00:30", mapEntryTimeLabel("2026-11-12T15:30:00Z", today))
        // 読めない文字列はそのまま
        assertEquals("不明", mapEntryTimeLabel("不明", today))
    }

    @Test
    fun 混雑の札は段階の名前でまだ無ければ未集計() {
        assertEquals("やや混雑", congestionBadgeLabel("やや混雑"))
        assertEquals("未集計", congestionBadgeLabel(null))
    }

    @Test
    fun マップの端末の戻るはメニューを先に閉じ次にシートを閉じる() {
        assertEquals(MapBackAction.CloseMenu, mapBackAction(menuOpen = true, selection = MapSelection.Building(1)))
        assertEquals(MapBackAction.CloseSheet, mapBackAction(menuOpen = false, selection = MapSelection.Building(1)))
        assertEquals(MapBackAction.CloseSheet, mapBackAction(menuOpen = false, selection = MapSelection.Outdoor))
        // 何も開いていなければ受けない(アプリの既定の戻る)
        assertEquals(MapBackAction.None, mapBackAction(menuOpen = false, selection = MapSelection.None))
    }
}
