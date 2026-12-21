package jp.kamatta.app.ui

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class BottomNavTest {
    @Test
    fun 項目はレイアウトの順と文言() {
        val items = bottomNavItems(HomeTab.TIMELINE, hasUnreadDm = false)
        assertEquals(listOf("タイムライン", "イベント", "マップ", "検索", "DM"), items.map { it.tab.label })
    }

    @Test
    fun 選択中のタブだけが選択される() {
        val items = bottomNavItems(HomeTab.EVENTS, hasUnreadDm = false)
        assertEquals(listOf(HomeTab.EVENTS), items.filter { it.selected }.map { it.tab })
    }

    @Test
    fun 選択中のタブが無い画面ではどれも選択しない() {
        assertTrue(bottomNavItems(null, hasUnreadDm = true).none { it.selected })
    }

    @Test
    fun 未読のDMがあればDMの項目にだけ目印を付ける() {
        val items = bottomNavItems(HomeTab.TIMELINE, hasUnreadDm = true)
        assertEquals(listOf(HomeTab.DM), items.filter { it.showBadge }.map { it.tab })
        // DM を開いていても未読が残っていれば目印は消さない
        assertTrue(bottomNavItems(HomeTab.DM, hasUnreadDm = true).single { it.tab == HomeTab.DM }.showBadge)
    }

    @Test
    fun 未読が無ければ目印を付けない() {
        assertFalse(bottomNavItems(HomeTab.DM, hasUnreadDm = false).any { it.showBadge })
        assertFalse(bottomNavItems(null, hasUnreadDm = false).any { it.showBadge })
    }
}
