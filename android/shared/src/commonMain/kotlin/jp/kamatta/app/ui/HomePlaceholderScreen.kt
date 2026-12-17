package jp.kamatta.app.ui

// ログイン後の仮ホーム画面(sd03・sd07・sd13・sd15・sd17 は後続スライスで埋める)。設定(sd23)への入口を持つ。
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
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

/** 下部タブ一覧(docs/references/android-layout/.../menu/menu_bottom_nav.xml に一致)。 */
enum class HomeTab(val label: String, val shortMark: String) {
    TIMELINE("タイムライン", "T"),
    EVENTS("イベント", "E"),
    MAP("マップ", "M"),
    SEARCH("検索", "S"),
    DM("DM", "D"),
}

@Composable
fun HomePlaceholderScreen(
    onOpenSettings: () -> Unit,
    initialTab: HomeTab = HomeTab.TIMELINE,
    mapTabContent: (@Composable () -> Unit)? = null,
) {
    var selectedTab by remember(initialTab) { mutableStateOf(initialTab) }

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
                    Text(
                        text = selectedTab.label,
                        fontSize = 18.sp,
                        fontWeight = FontWeight.Bold,
                        color = KamattaColors.TextPrimary,
                    )
                    TextButton(onClick = onOpenSettings) {
                        Text(
                            text = "設定",
                            fontSize = 14.sp,
                            fontWeight = FontWeight.Bold,
                            color = KamattaColors.OnPrimaryContainer,
                        )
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
                            Text(
                                text = tab.shortMark,
                                fontWeight = FontWeight.Bold,
                                fontSize = 14.sp,
                            )
                        },
                        label = { Text(tab.label, fontSize = 11.sp, maxLines = 1) },
                    )
                }
            }
        },
    ) { innerPadding ->
        if (selectedTab == HomeTab.MAP && mapTabContent != null) {
            Box(modifier = Modifier.fillMaxSize().padding(innerPadding)) {
                mapTabContent()
            }
        } else {
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(innerPadding)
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
