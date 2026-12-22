package jp.kamatta.app.ui

import jp.kamatta.app.data.DmMessageItem
import jp.kamatta.app.data.FollowUserItem
import jp.kamatta.app.data.NextScheduleItem
import jp.kamatta.app.data.PostFilter
import jp.kamatta.app.data.UserProfileDetail
import jp.kamatta.app.util.isoToEpochSeconds
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** 第 2 段 D(プロフィール・検索・DM)で画面から出した表示の決まり。 */
class ProfileSearchDmLayoutTest {
    // 2026-12-21(月) 12:00 JST
    private val now = isoToEpochSeconds("2026-12-21T03:00:00Z")!!

    // --- プロフィール(fragment_profile.xml・fragment_profile_other_staff.xml) ---

    @Test
    fun profileSubtitle_student_shows_affiliation() {
        val p = UserProfileDetail(1, "田中 太郎", "student", college = "ITカレッジ", departmentName = "AIシステム科", grade = 2)
        assertEquals("ITカレッジ・AIシステム科 2年", profileSubtitle(p))
    }

    @Test
    fun profileSubtitle_staff_shows_college_only() {
        val p = UserProfileDetail(2, "佐々木 誠", "staff", college = "ITカレッジ")
        assertEquals("ITカレッジ", profileSubtitle(p))
    }

    @Test
    fun profileSubtitle_staff_without_college_is_null() {
        assertNull(profileSubtitle(UserProfileDetail(2, "佐々木 誠", "staff")))
        assertNull(profileSubtitle(UserProfileDetail(2, "佐々木 誠", "staff", college = " ")))
    }

    // --- プロフィール編集(fragment_profile_edit.xml) ---

    @Test
    fun gradeLabel_shows_unset_or_grade() {
        assertEquals("未設定", gradeLabel(null))
        assertEquals("2年", gradeLabel(2))
    }

    @Test
    fun profileEditHasHeader_uses_uploaded_or_saved_url() {
        assertFalse(profileEditHasHeader(null, hasUploaded = false))
        assertFalse(profileEditHasHeader("", hasUploaded = false))
        assertTrue(profileEditHasHeader("https://example.invalid/h.jpg", hasUploaded = false))
        assertTrue(profileEditHasHeader(null, hasUploaded = true))
    }

    // --- フォロー一覧(fragment_follow.xml) ---

    private fun user(id: Long, following: Boolean = false, mutual: Boolean = false, self: Boolean = false) =
        FollowUserItem(
            userId = id,
            displayName = "u$id",
            userType = "student",
            isSelf = self,
            isFollowing = following,
            isFollowedBy = true,
            isMutual = mutual,
        )

    @Test
    fun followListGroups_followers_split_into_not_following_mutual_other() {
        val ui = FollowListUiState(
            targetUserId = 1,
            selectedTab = FollowListTab.FOLLOWERS,
            users = listOf(
                user(2),
                user(3, following = true, mutual = true),
                user(4, following = true),
                user(5, self = true),
            ),
        )
        val groups = followListGroups(ui)
        assertEquals(listOf("まだフォローしていない人", "相互フォロー", "その他"), groups.map { it.title })
        assertEquals(listOf(listOf(2L), listOf(3L), listOf(4L, 5L)), groups.map { g -> g.users.map { it.userId } })
        assertEquals(listOf(true, false, false), groups.map { it.highlighted })
    }

    @Test
    fun followListGroups_followers_skip_empty_groups() {
        val ui = FollowListUiState(
            targetUserId = 1,
            selectedTab = FollowListTab.FOLLOWERS,
            users = listOf(user(3, following = true, mutual = true)),
        )
        assertEquals(listOf("相互フォロー"), followListGroups(ui).map { it.title })
    }

    @Test
    fun followListGroups_following_is_one_untitled_group() {
        val ui = FollowListUiState(
            targetUserId = 1,
            selectedTab = FollowListTab.FOLLOWING,
            users = listOf(user(2, following = true), user(3, following = true, mutual = true)),
        )
        val groups = followListGroups(ui)
        assertEquals(1, groups.size)
        assertNull(groups[0].title)
        assertEquals(listOf(2L, 3L), groups[0].users.map { it.userId })
        assertTrue(followListGroups(ui.copy(users = emptyList())).isEmpty())
    }

    @Test
    fun followRowPosition_shapes_card_by_row_position() {
        assertEquals(FollowRowPosition.SINGLE, followRowPosition(0, 1))
        assertEquals(
            listOf(FollowRowPosition.FIRST, FollowRowPosition.MIDDLE, FollowRowPosition.LAST),
            (0..2).map { followRowPosition(it, 3) },
        )
        assertEquals(listOf(FollowRowPosition.FIRST, FollowRowPosition.LAST), (0..1).map { followRowPosition(it, 2) })
        // 角丸は先頭の上・末尾の下だけ。線は末尾(1 人だけを含む)の下には引かない
        assertEquals(listOf(true, false, false, true), FollowRowPosition.entries.map { it.roundTop })
        assertEquals(listOf(false, false, true, true), FollowRowPosition.entries.map { it.roundBottom })
        assertEquals(listOf(true, true, false, false), FollowRowPosition.entries.map { it.showDivider })
    }

    @Test
    fun followGroupCountLabel_puts_filter_before_count() {
        assertEquals("22人", followGroupCountLabel(null, 22))
        assertEquals("ITカレッジ · 2人", followGroupCountLabel(PostFilter(college = "ITカレッジ").summaryLabel(), 2))
    }

    @Test
    fun followUserSubtitle_staff_shows_college() {
        val staff = FollowUserItem(9, "佐々木 誠", "staff", college = "ITカレッジ")
        val student = FollowUserItem(8, "伊藤 蓮", "student", college = "ITカレッジ", departmentName = "AIシステム科", grade = 1)
        assertEquals("ITカレッジ", followUserSubtitle(staff))
        assertEquals("ITカレッジ・AIシステム科 1年", followUserSubtitle(student))
    }

    // --- 検索(fragment_search_discover.xml・fragment_search_results.xml) ---

    @Test
    fun trendingUpdatedLabel_shows_jst_time_or_fallback() {
        assertEquals("11:20 更新", trendingUpdatedLabel(isoToEpochSeconds("2026-12-21T02:20:00Z")))
        assertEquals("09:05 更新", trendingUpdatedLabel(isoToEpochSeconds("2026-12-21T00:05:59Z")))
        assertEquals("更新", trendingUpdatedLabel(null))
    }

    @Test
    fun nextScheduleSubtitle_joins_time_and_place() {
        val base = NextScheduleItem(
            kind = "user_schedule",
            id = 1,
            title = "4限 情報処理演習",
            startsAt = "2026-12-17T05:40:00Z",
            endsAt = "2026-12-17T07:10:00Z",
        )
        assertEquals("12/17 14:40", nextScheduleSubtitle(base))
        assertEquals("12/17 14:40 · 3号館 301", nextScheduleSubtitle(base.copy(place = "3号館 301")))
        assertEquals("終日 · 学生ホール", nextScheduleSubtitle(base.copy(allDay = true, place = "学生ホール")))
        assertEquals("終日", nextScheduleSubtitle(base.copy(allDay = true, place = " ")))
    }

    @Test
    fun congestionBarFilled_follows_level() {
        assertEquals(0, congestionBarFilled(null))
        assertEquals(1, congestionBarFilled(1))
        assertEquals(3, congestionBarFilled(3))
        assertEquals(3, congestionBarFilled(9))
        assertEquals(0, congestionBarFilled(-1))
    }

    // --- DM トーク(fragment_dm_chat.xml) ---

    private fun msg(id: Long, sentAt: String) = DmMessageItem(messageId = id, roomId = 1, senderId = 2, body = "b", sentAt = sentAt)

    @Test
    fun dmDayLabel_uses_jst_calendar_days() {
        assertEquals("今日", dmDayLabel("2026-12-20T15:00:00Z", now)) // 12/21 0:00 JST
        assertEquals("昨日", dmDayLabel("2026-12-20T14:59:00Z", now)) // 12/20 23:59 JST
        assertEquals("12/18 (金)", dmDayLabel("2026-12-18T03:00:00Z", now))
        assertEquals("2025/12/30 (火)", dmDayLabel("2025-12-30T03:00:00Z", now))
        assertNull(dmDayLabel("not-a-time", now))
    }

    @Test
    fun dmDayBreakBelow_marks_only_day_changes() {
        val messages = listOf(
            msg(1, "2026-12-20T01:00:00Z"), // 12/20 10:00
            msg(2, "2026-12-20T14:59:00Z"), // 12/20 23:59
            msg(3, "2026-12-20T15:00:00Z"), // 12/21 0:00
            msg(4, "2026-12-21T02:00:00Z"), // 12/21 11:00
        )
        assertNull(dmDayBreakBelow(messages, 0, now))
        assertEquals("今日", dmDayBreakBelow(messages, 1, now))
        assertNull(dmDayBreakBelow(messages, 2, now))
        assertNull(dmDayBreakBelow(messages, 3, now)) // 最後の行の下には出さない
        assertNull(dmDayBreakBelow(messages, 9, now))
    }

    @Test
    fun dmTopDayLabel_is_first_message_day() {
        assertEquals("昨日", dmTopDayLabel(listOf(msg(1, "2026-12-20T01:00:00Z"), msg(2, "2026-12-21T01:00:00Z")), now))
        assertNull(dmTopDayLabel(emptyList(), now))
    }

    @Test
    fun dmDayBreak_keeps_anchor_row_unchanged_when_older_messages_are_prepended() {
        // ADR-0100: 過去を先頭へ足しても、目印(元の先頭)の行の下の区切りは変わらない(区切りは前の日の行に付く)
        val page = listOf(msg(10, "2026-12-21T01:00:00Z"), msg(11, "2026-12-21T02:00:00Z"))
        val older = listOf(msg(8, "2026-12-20T01:00:00Z"), msg(9, "2026-12-20T02:00:00Z"))
        val merged = older + page
        assertEquals(dmDayBreakBelow(page, 0, now), dmDayBreakBelow(merged, 2, now))
        assertEquals("今日", dmDayBreakBelow(merged, 1, now))
    }
}
