package jp.kamatta.app.ui

// 下部ナビゲーションの項目と状態(menu_bottom_nav.xml)。見た目は KamattaComponents.kt の KamattaBottomNav。
import jp.kamatta.app.generated.resources.Res
import jp.kamatta.app.generated.resources.ic_nav_calendar
import jp.kamatta.app.generated.resources.ic_nav_dm
import jp.kamatta.app.generated.resources.ic_nav_home
import jp.kamatta.app.generated.resources.ic_nav_map
import jp.kamatta.app.generated.resources.ic_nav_search
import org.jetbrains.compose.resources.DrawableResource

/** 下部タブ一覧(menu_bottom_nav.xml の順・文言・アイコン)。 */
enum class HomeTab(val label: String, val icon: DrawableResource) {
    TIMELINE("タイムライン", Res.drawable.ic_nav_home),
    EVENTS("イベント", Res.drawable.ic_nav_calendar),
    MAP("マップ", Res.drawable.ic_nav_map),
    SEARCH("検索", Res.drawable.ic_nav_search),
    DM("DM", Res.drawable.ic_nav_dm),
}

/** 下部ナビの 1 項目の状態。 */
data class BottomNavItemState(
    val tab: HomeTab,
    val selected: Boolean,
    /** 赤い丸(未読の DM の目印。sd03-9)を出すか。 */
    val showBadge: Boolean,
)

/**
 * 下部ナビの各項目の状態を作る。
 * [selected] が null の画面(プロフィール・設定・通知・フォロー一覧など。レイアウトの「選択中のタブ: なし」)はどれも選択しない。
 * 未読の目印は DM の項目にだけ付け、DM を選択中でも未読が残っていれば付けたままにする(読んだかどうかは DM 一覧・タイムラインの取得結果で決まる)。
 */
fun bottomNavItems(selected: HomeTab?, hasUnreadDm: Boolean): List<BottomNavItemState> =
    HomeTab.entries.map { tab ->
        BottomNavItemState(
            tab = tab,
            selected = tab == selected,
            showBadge = tab == HomeTab.DM && hasUnreadDm,
        )
    }
