package jp.kamatta.app.ui

// ホーム画面(下部タブの中身とタブごとのトップバー)。
// タイムラインタブに sd03 タイムライン画面、イベントタブに sd07 イベント一覧画面、マップタブに sd13、検索タブに sd15、DM タブに sd17 を組み込む。
// 下部ナビ(menu_bottom_nav.xml)は App.kt がホーム以外の画面と共通で出す(KamattaBottomNav)。
// トップバーの丸いプロフィールボタン(sd19-1)と通知ベル(sd16-1)は LocalOpenProfile / LocalOpenNotifications から開く。
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import jp.kamatta.app.data.PostFilter
import jp.kamatta.app.generated.resources.Res
import jp.kamatta.app.generated.resources.ic_calendar

/** タブごとのトップバーの題名(fragment_timeline.xml・fragment_events.xml・fragment_map_default.xml・fragment_search_discover.xml・fragment_dm.xml)。 */
fun HomeTab.topBarTitle(): String = when (this) {
    HomeTab.TIMELINE -> "タイムライン"
    HomeTab.EVENTS -> "イベント一覧"
    HomeTab.MAP -> "学内マップ"
    HomeTab.SEARCH -> "検索"
    HomeTab.DM -> "DM"
}

@Composable
fun HomePlaceholderScreen(
    selectedTab: HomeTab,
    timelinePresenter: TimelinePresenter,
    timelineRefreshSignal: Int,
    onOpenFilter: (TimelineTab, PostFilter) -> Unit,
    onOpenComposer: () -> Unit,
    onOpenPostDetail: (Long) -> Unit,
    onSessionExpired: () -> Unit,
    onUnreadDmChanged: (Boolean) -> Unit,
    mapTabContent: (@Composable () -> Unit)? = null,
    onOpenUserProfile: ((Long) -> Unit)? = null,
    onReportPost: ((Long) -> Unit)? = null,
    eventsTabContent: (@Composable () -> Unit)? = null,
    // sd11: イベント一覧のトップバーのカレンダー(fragment_events.xml btn2)
    onOpenCalendar: (() -> Unit)? = null,
    // 検索タブは結果表示のときにトップバーが検索欄に変わるので、SearchScreen が自分で出す
    searchTabContent: (@Composable () -> Unit)? = null,
    dmTabContent: (@Composable (onUnreadDmChanged: (Boolean) -> Unit) -> Unit)? = null,
) {
    Column(modifier = Modifier.fillMaxSize().background(KamattaColors.Background)) {
        if (selectedTab != HomeTab.SEARCH || searchTabContent == null) {
            MainTopBar(
                title = selectedTab.topBarTitle(),
                actions = {
                    if (selectedTab == HomeTab.EVENTS && onOpenCalendar != null) {
                        TopBarIconButton(Res.drawable.ic_calendar, "カレンダー", onOpenCalendar)
                    }
                    NotificationBellButton()
                },
            )
        }
        Box(modifier = Modifier.fillMaxWidth().weight(1f)) {
            when {
                selectedTab == HomeTab.MAP && mapTabContent != null -> mapTabContent()
                // sd07 イベント一覧画面
                selectedTab == HomeTab.EVENTS && eventsTabContent != null -> eventsTabContent()
                selectedTab == HomeTab.SEARCH && searchTabContent != null -> searchTabContent()
                selectedTab == HomeTab.DM && dmTabContent != null -> dmTabContent(onUnreadDmChanged)
                else -> TimelineScreen(
                    presenter = timelinePresenter,
                    refreshSignal = timelineRefreshSignal,
                    onOpenFilter = onOpenFilter,
                    onOpenComposer = onOpenComposer,
                    onOpenPostDetail = onOpenPostDetail,
                    onUnreadDmChanged = onUnreadDmChanged,
                    onSessionExpired = onSessionExpired,
                    onOpenUserProfile = onOpenUserProfile,
                    onReportPost = onReportPost,
                )
            }
        }
    }
}
