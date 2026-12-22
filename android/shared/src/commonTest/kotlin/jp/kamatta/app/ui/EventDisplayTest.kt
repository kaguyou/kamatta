package jp.kamatta.app.ui

import jp.kamatta.app.data.EventDetailDto
import jp.kamatta.app.data.PostFilter
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** 第 2 段 B(イベントの画面をレイアウト XML に合わせる)で足した表示の決まり(EventParts.kt)。 */
class EventDisplayTest {
    private fun ev(
        isOrganizer: Boolean = false,
        status: String = "scheduled",
        participation: String? = null,
        entryClosed: Boolean = false,
        hasCapacity: Boolean = true,
        capacity: Int? = 60,
        remaining: Long? = 4,
        participants: Long = 56,
        deadline: String? = "2026-11-13T14:59:00Z",
        doorsOpen: String? = "2026-11-14T07:30:00Z",
        canceledAt: String? = null,
    ) = EventDetailDto(
        eventId = 5,
        organizerId = 7,
        organizerDisplayName = "ITカレッジ 学生会",
        title = "新歓交流会",
        // 2026-11-14 (土) 17:00〜19:00 JST
        startsAt = "2026-11-14T08:00:00Z",
        endsAt = "2026-11-14T10:00:00Z",
        doorsOpenAt = doorsOpen,
        venueType = "off_campus",
        place = "第2体育館",
        visibility = "whole_campus",
        hasCapacity = hasCapacity,
        capacity = capacity,
        entryDeadline = deadline,
        eventStatus = status,
        cancelReason = if (status == "canceled") "講師の都合" else null,
        canceledAt = canceledAt,
        participantCount = participants,
        remainingCapacity = remaining,
        myParticipationStatus = participation,
        isOrganizer = isOrganizer,
        isEntryClosed = entryClosed,
    )

    // ---- sd07 イベント一覧の絞り込みのチップ ----

    @Test
    fun 絞り込みはカレッジ_学科_学年の順のチップになり_何もなければ空() {
        val filter = PostFilter(college = "ITカレッジ", departmentId = 3, departmentName = "情報", grade = 2)
        assertEquals(
            listOf(
                EventFilterChip("ITカレッジ", EventFilterPart.COLLEGE),
                EventFilterChip("情報", EventFilterPart.DEPARTMENT),
                EventFilterChip("2年", EventFilterPart.GRADE),
            ),
            eventFilterChips(filter),
        )
        assertTrue(eventFilterChips(PostFilter()).isEmpty())
    }

    @Test
    fun カレッジを外すと学科も外れ_学科や学年は自分だけ外れる() {
        val filter = PostFilter(college = "ITカレッジ", departmentId = 3, departmentName = "情報", grade = 2)
        assertEquals(PostFilter(grade = 2), filter.withoutPart(EventFilterPart.COLLEGE))
        assertEquals(PostFilter(college = "ITカレッジ", grade = 2), filter.withoutPart(EventFilterPart.DEPARTMENT))
        assertEquals(
            PostFilter(college = "ITカレッジ", departmentId = 3, departmentName = "情報"),
            filter.withoutPart(EventFilterPart.GRADE),
        )
    }

    // ---- sd08 情報の行 ----

    @Test
    fun 参加者の画面は主催と申込締切を出し_見出しは52dp() {
        val info = eventInfoRows(ev())
        assertEquals(listOf("日時", "場所", "主催", "定員", "申込締切"), info.rows.map { it.label })
        assertEquals("11/14 (土) 17:00〜19:00（16:30 開場）", info.rows[0].value)
        assertEquals("ITカレッジ 学生会", info.rows[2].value)
        assertEquals("60名（残り4名）", info.rows[3].value)
        assertEquals("11/13 (金) 23:59", info.rows[4].value)
        assertEquals(null, info.rows[4].badge)
        assertEquals(52, info.labelWidthDp)
    }

    @Test
    fun 主催者の画面は主催を出さず_締切が無ければ見出しは36dp() {
        val info = eventInfoRows(ev(isOrganizer = true, deadline = null))
        assertEquals(listOf("日時", "場所", "定員"), info.rows.map { it.label })
        assertEquals(36, info.labelWidthDp)
        // 主催者でも締切を入れていれば出す
        assertEquals("申込締切", eventInfoRows(ev(isOrganizer = true)).rows.last().label)
    }

    @Test
    fun 人数制限なしは制限なし_締切なしは開始日時まで_受付終了は締切済みの札() {
        val open = eventInfoRows(ev(hasCapacity = false, capacity = null, remaining = null, deadline = null, doorsOpen = null))
        assertEquals("11/14 (土) 17:00〜19:00", open.rows[0].value)
        assertEquals("制限なし", open.rows.first { it.label == "定員" }.value)
        assertEquals("開始日時まで", open.rows.first { it.label == "申込締切" }.value)

        val closed = eventInfoRows(ev(entryClosed = true))
        assertEquals("締切済み", closed.rows.first { it.label == "申込締切" }.badge)
    }

    @Test
    fun 中止したら定員の残りと締切済みの札を出さない() {
        val info = eventInfoRows(ev(status = "canceled", entryClosed = true))
        assertEquals("60名", info.rows.first { it.label == "定員" }.value)
        assertEquals(null, info.rows.first { it.label == "申込締切" }.badge)
    }

    // ---- sd08 参加の欄 ----

    private fun section(detail: EventDetailDto) = joinSection(EventDetailUiState(event = detail, isLoading = false))

    @Test
    fun 参加の欄はレイアウトの状態ごとに出し分ける() {
        // fragment_event_detail.xml: 参加希望だけ
        assertEquals(JoinSection(JoinPrimary.JOIN, showCancelLink = false, showNoCapacityNote = false), section(ev()))
        // fragment_event_detail_open.xml: 人数制限なしは注記
        assertEquals(
            JoinSection(JoinPrimary.JOIN, showCancelLink = false, showNoCapacityNote = true),
            section(ev(hasCapacity = false, capacity = null, remaining = null)),
        )
        // fragment_event_detail_joined.xml: 参加中 + 取り消す
        assertEquals(
            JoinSection(JoinPrimary.JOINED, showCancelLink = true, showNoCapacityNote = false),
            section(ev(participation = "participating")),
        )
        // fragment_event_detail_closed.xml: 受付終了でも参加中なら取り消せる
        assertEquals(
            JoinSection(JoinPrimary.CLOSED, showCancelLink = true, showNoCapacityNote = false),
            section(ev(participation = "participating", entryClosed = true)),
        )
        assertEquals(
            JoinSection(JoinPrimary.CLOSED, showCancelLink = false, showNoCapacityNote = false),
            section(ev(entryClosed = true)),
        )
        // 中止・読み込み前は出さない
        assertEquals(JoinPrimary.NONE, section(ev(status = "canceled", participation = "participating")).primary)
        assertEquals(JoinPrimary.NONE, joinSection(EventDetailUiState()).primary)
    }

    // ---- sd08 参加者の行・中止の注記・入力の帯 ----

    @Test
    fun 参加者の行は中止_誰もいない_それ以外で文言を変える() {
        assertEquals("56人が参加していました", eventParticipantText(ev(status = "canceled")))
        assertEquals("まだ参加者はいません", eventParticipantText(ev(participants = 0)))
        assertEquals("56 / 60人が参加", eventParticipantText(ev()))
        assertEquals("56人が参加", eventParticipantText(ev(hasCapacity = false, capacity = null)))
    }

    @Test
    fun 中止の注記は主催者だけに通知した人数と日時を出す() {
        val host = ev(isOrganizer = true, status = "canceled", canceledAt = "2026-12-03T02:50:00Z")
        assertEquals(
            listOf("参加していた56人に通知しました · 12/3 11:50", "片付ける場合は、イベント情報の … から削除できます"),
            eventCanceledNotes(host),
        )
        assertEquals("参加していた56人に通知しました", eventCanceledNotes(host.copy(canceledAt = null)).first())
        assertTrue(eventCanceledNotes(ev(status = "canceled")).isEmpty())
        assertTrue(eventCanceledNotes(ev(isOrganizer = true)).isEmpty())
    }

    @Test
    fun 中止の確認には参加中の人数を入れる() {
        assertEquals(
            "参加中の56人に、中止のお知らせが届きます。イベントは「中止」と表示されて残り、参加の受付は止まります。中止は取り消せません。",
            cancelEventDialogMessage(56),
        )
    }

    @Test
    fun 入力の帯の題と薄い文字() {
        assertEquals("伊藤 蓮さんの質問に返信" to "返信を入力", eventComposerTexts(EventComposerTarget.Reply(9, "伊藤 蓮")))
        assertEquals("お知らせを入力", eventComposerTexts(EventComposerTarget.Announcement).second)
        assertEquals("質問を入力", eventComposerTexts(EventComposerTarget.Question).second)
    }

    // ---- sd09 日付の表示 ----

    @Test
    fun 投稿画面の日付と申込締切は曜日つきで出す() {
        assertEquals("11/18 (水)", formatEventEditorDate("2026-11-18"))
        assertEquals("abc", formatEventEditorDate("abc"))
        assertEquals("11/17 (火) 23:59", formatEventEditorDeadline("2026-11-17 23:59"))
        assertEquals("", formatEventEditorDeadline(""))
    }
}
