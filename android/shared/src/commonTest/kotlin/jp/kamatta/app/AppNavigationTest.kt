package jp.kamatta.app

import jp.kamatta.app.ui.HomeTab
import jp.kamatta.app.ui.ProfileTab
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertSame
import kotlin.test.assertTrue

/** App.kt の画面遷移の戻る先・下部ナビの読み直し・通知ベルで預ける Presenter(レビュー対応)。 */
class AppNavigationTest {
    private val dmChat = AppScreen.DmChat(roomId = 7L, returnTo = AppScreen.Home(HomeTab.DM))

    @Test
    fun 通知はベルを押した画面へ戻る() {
        val notifications = notificationsFrom(dmChat)
        assertEquals(AppScreen.Notifications(returnTo = dmChat), notifications)
        assertEquals(dmChat, notifications.returnTarget())

        // 通知画面の上でもう一度押しても積み重ねない
        assertSame(notifications, notificationsFrom(notifications))

        // 通知から開いた投稿詳細の戻る先は通知、その先はベルを押した画面
        val detail = AppScreen.PostDetail(postId = 1L, returnTo = notifications)
        assertTrue(returnChainContains(detail, dmChat))
        assertFalse(returnChainContains(AppScreen.Home(HomeTab.TIMELINE), dmChat))
    }

    @Test
    fun 設定は開いたプロフィールへ戻る() {
        val profile = AppScreen.Profile(ProfileTab.EVENTS)
        assertEquals(profile, AppScreen.Settings(returnTo = profile).returnTarget())
        // 下部ナビはどのタブも選ばない(今までどおり)
        assertEquals(BottomNavVisibility(true, null), bottomNavFor(AppScreen.Settings(profile)))
        assertEquals(BottomNavVisibility(true, null), bottomNavFor(AppScreen.Notifications(dmChat)))
    }

    @Test
    fun 下部ナビは戻るボタンと同じ後始末をする() {
        // イベント詳細からマップへ: イベント一覧の印 + マップの予定の読み直し(backFromDetail と同じ)
        val eventDetail = AppScreen.EventDetail(eventId = 3L, returnTo = AppScreen.Home(HomeTab.EVENTS))
        assertEquals(
            setOf(LeaveRefresh.EVENT_LIST, LeaveRefresh.MAP_SCHEDULES),
            bottomNavRefreshes(eventDetail, HomeTab.MAP),
        )
        assertEquals(
            leaveRefreshes(eventDetail, AppScreen.Home(HomeTab.MAP)),
            bottomNavRefreshes(eventDetail, HomeTab.MAP),
        )
        // 投稿詳細から検索へ: タイムラインの印 + 検索の発見
        assertEquals(
            setOf(LeaveRefresh.TIMELINE, LeaveRefresh.SEARCH_DISCOVER),
            bottomNavRefreshes(AppScreen.PostDetail(1L, AppScreen.Home(HomeTab.SEARCH)), HomeTab.SEARCH),
        )
        // DM トークからタイムラインへ: DM 一覧の印
        assertEquals(setOf(LeaveRefresh.DM_LIST), bottomNavRefreshes(dmChat, HomeTab.TIMELINE))
        // イベント詳細の戻る先がカレンダーならカレンダーを読み直す
        val fromCalendar = AppScreen.EventDetail(eventId = 3L, returnTo = AppScreen.Calendar())
        assertEquals(
            setOf(LeaveRefresh.EVENT_LIST, LeaveRefresh.CALENDAR),
            leaveRefreshes(fromCalendar, fromCalendar.returnTo),
        )
        // ホームのタブどうしは今までどおり何もしない
        assertEquals(emptySet<LeaveRefresh>(), bottomNavRefreshes(AppScreen.Home(HomeTab.TIMELINE), HomeTab.MAP))
    }

    @Test
    fun 通知ベルで預けたPresenterは同じ画面へ戻ったときだけ使い直す() {
        val parked = ParkedPresenters()
        val presenter = Any()
        parked.setActive(dmChat, presenter)
        parked.park(dmChat)

        val notifications = notificationsFrom(dmChat)
        parked.discardUnreachable(notifications)
        // 別の画面・別の型では取り出せない
        assertNull(parked.take(AppScreen.DmChat(roomId = 8L), Any::class))
        assertNull(parked.take(dmChat, String::class))
        // 戻ったら同じものが出て、預かりは空になる
        assertSame(presenter, parked.take(dmChat, Any::class))
        assertNull(parked.take(dmChat, Any::class))
    }

    @Test
    fun 預けた画面へ戻れなくなったら捨てる() {
        val parked = ParkedPresenters()
        parked.setActive(dmChat, Any())
        parked.park(dmChat)
        // 通知画面から下部ナビでホームへ移ると、戻る先に DM トークが無い
        parked.discardUnreachable(AppScreen.Home(HomeTab.TIMELINE))
        assertNull(parked.take(dmChat, Any::class))

        // 表示中と違う画面を預けようとしても何も預けない
        parked.setActive(dmChat, Any())
        parked.park(AppScreen.Home(HomeTab.DM))
        assertNull(parked.take(dmChat, Any::class))
    }
}
