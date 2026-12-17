package jp.kamatta.app.ui

// ホーム画面(下部タブのタイムラインタブに sd03 タイムライン画面、イベントタブに sd07 イベント一覧画面を組み込み、DM タブに未読目印を表示する)。
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import jp.kamatta.app.data.PostFilter

/** 下部タブ一覧(docs/references/android-layout/.../menu/menu_bottom_nav.xml に一致)。 */
enum class HomeTab(val label: String, val shortMark: String) {
    TIMELINE("タイムライン", "T"),
    EVENTS("イベント", "E"),
    MAP("マップ", "M"),
    SEARCH("検索", "S"),
    DM("DM", "D"),
    // 仮の入口(sd11)。レイアウトでは下部タブに無く、イベント一覧(sd07)の上部から開く。sd07 ができたら移す(#152)
    CALENDAR("カレンダー", "C"),
}

@Composable
fun HomePlaceholderScreen(
    timelinePresenter: TimelinePresenter,
    timelineRefreshSignal: Int,
    onOpenSettings: () -> Unit,
    onOpenFilter: (TimelineTab, PostFilter) -> Unit,
    onOpenComposer: () -> Unit,
    onOpenPostDetail: (Long) -> Unit,
    onSessionExpired: () -> Unit,
    initialTab: HomeTab = HomeTab.TIMELINE,
    mapTabContent: (@Composable () -> Unit)? = null,
    // sd19-1: 左上のプロフィール(fragment_timeline.xml btn1)。null なら出さない
    onOpenProfile: (() -> Unit)? = null,
    // sd16-1: 右上の通知ベル(fragment_timeline.xml btn2)。null なら出さない
    onOpenNotifications: (() -> Unit)? = null,
    onOpenUserProfile: ((Long) -> Unit)? = null,
    onReportPost: ((Long) -> Unit)? = null,
    eventsTabContent: (@Composable () -> Unit)? = null,
    searchTabContent: (@Composable () -> Unit)? = null,
    dmTabContent: (@Composable (onUnreadDmChanged: (Boolean) -> Unit) -> Unit)? = null,
    calendarTabContent: (@Composable () -> Unit)? = null,
) {
    var selectedTab by remember(initialTab) { mutableStateOf(initialTab) }
    var hasUnreadDm by remember { mutableStateOf(false) }

    Scaffold(
        containerColor = KamattaColors.Background,
        topBar = {
            Column(modifier = Modifier.background(KamattaColors.Surface)) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 16.dp, vertical = 12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        if (onOpenProfile != null) {
                            TextButton(onClick = onOpenProfile) {
                                Text(
                                    text = "プロフィール",
                                    fontSize = 14.sp,
                                    fontWeight = FontWeight.Bold,
                                    color = KamattaColors.OnPrimaryContainer,
                                )
                            }
                        }
                        Text(
                            text = selectedTab.label,
                            fontSize = 18.sp,
                            fontWeight = FontWeight.Bold,
                            color = KamattaColors.TextPrimary,
                        )
                    }
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        if (onOpenNotifications != null) {
                            TextButton(onClick = onOpenNotifications) {
                                Text(
                                    text = "通知",
                                    fontSize = 14.sp,
                                    fontWeight = FontWeight.Bold,
                                    color = KamattaColors.OnPrimaryContainer,
                                )
                            }
                        }
                        TextButton(onClick = onOpenSettings) {
                            Text(
                                text = "設定",
                                fontSize = 14.sp,
                                fontWeight = FontWeight.Bold,
                                color = KamattaColors.OnPrimaryContainer,
                            )
                        }
                    }
                }
                HorizontalDivider(color = KamattaColors.Border)
            }
        },
        bottomBar = {
            NavigationBar(containerColor = KamattaColors.Surface) {
                HomeTab.entries.forEach { tab ->
                    NavigationBarItem(
                        selected = selectedTab == tab,
                        onClick = { selectedTab = tab },
                        icon = {
                            Box {
                                Text(
                                    text = tab.shortMark,
                                    fontWeight = FontWeight.Bold,
                                    fontSize = 14.sp,
                                )
                                // sd03-9: 未読のダイレクトメッセージがある場合は DM タブに目印を付ける
                                if (tab == HomeTab.DM && hasUnreadDm) {
                                    Box(
                                        modifier = Modifier
                                            .size(8.dp)
                                            .clip(CircleShape)
                                            .background(KamattaColors.Error)
                                            .align(Alignment.TopEnd),
                                    )
                                }
                            }
                        },
                        label = { Text(tab.label, fontSize = 11.sp, maxLines = 1) },
                    )
                }
            }
        },
    ) { innerPadding ->
        Box(modifier = Modifier.fillMaxSize().padding(innerPadding)) {
            if (selectedTab == HomeTab.MAP && mapTabContent != null) {
                mapTabContent()
            } else if (selectedTab == HomeTab.EVENTS && eventsTabContent != null) {
                // sd07 イベント一覧画面
                eventsTabContent()
            } else if (selectedTab == HomeTab.SEARCH && searchTabContent != null) {
                searchTabContent()
            } else if (selectedTab == HomeTab.DM && dmTabContent != null) {
                dmTabContent { hasUnreadDm = it }
            } else if (selectedTab == HomeTab.CALENDAR && calendarTabContent != null) {
                calendarTabContent()
            } else if (selectedTab == HomeTab.TIMELINE) {
                TimelineScreen(
                    presenter = timelinePresenter,
                    refreshSignal = timelineRefreshSignal,
                    onOpenFilter = onOpenFilter,
                    onOpenComposer = onOpenComposer,
                    onOpenPostDetail = onOpenPostDetail,
                    onUnreadDmChanged = { hasUnreadDm = it },
                    onSessionExpired = onSessionExpired,
                    onOpenUserProfile = onOpenUserProfile,
                    onReportPost = onReportPost,
                )
            } else {
                Column(
                    modifier = Modifier
                        .fillMaxSize()
                        .padding(24.dp),
                    verticalArrangement = Arrangement.Center,
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    Text(
                        text = "${selectedTab.label}（準備中）",
                        fontSize = 18.sp,
                        fontWeight = FontWeight.Bold,
                        color = KamattaColors.TextPrimary,
                    )
                    Spacer(modifier = Modifier.height(8.dp))
                    Text(
                        text = "右上の「設定」から通知設定・ログアウト・アカウント削除を開けます。",
                        fontSize = 13.sp,
                        color = KamattaColors.TextSecondary,
                    )
                }
            }
        }
    }
}
