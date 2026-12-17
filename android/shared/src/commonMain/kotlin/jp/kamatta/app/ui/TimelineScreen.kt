package jp.kamatta.app.ui

// sd03 タイムライン画面(全体 / フォロー中・絞り込み・投稿作成・投稿詳細・リアクション・削除)。
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.FloatingActionButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import jp.kamatta.app.data.PostFilter
import kotlinx.coroutines.launch

@Composable
fun TimelineScreen(
    presenter: TimelinePresenter,
    refreshSignal: Int,
    onOpenFilter: (TimelineTab, PostFilter) -> Unit,
    onOpenComposer: () -> Unit,
    onOpenPostDetail: (Long) -> Unit,
    onUnreadDmChanged: (Boolean) -> Unit,
    onSessionExpired: () -> Unit,
    // sd22-1: 投稿者を押したらユーザープロフィール画面へ
    onOpenUserProfile: ((Long) -> Unit)? = null,
    // sd06-1: 他人の投稿の通報
    onReportPost: ((Long) -> Unit)? = null,
) {
    val ui by presenter.state.collectAsState()
    val scope = rememberCoroutineScope()

    LaunchedEffect(presenter, refreshSignal) {
        presenter.load()
    }
    LaunchedEffect(ui.hasUnreadDm) {
        onUnreadDmChanged(ui.hasUnreadDm)
    }
    LaunchedEffect(ui.sessionExpired) {
        if (ui.sessionExpired) onSessionExpired()
    }

    Box(modifier = Modifier.fillMaxSize().background(KamattaColors.Background)) {
        Column(modifier = Modifier.fillMaxSize()) {
            // 全体 / フォロー中 タブ + 絞り込みボタン(fragment_timeline.xml)
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp, vertical = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Row(
                    modifier = Modifier
                        .weight(1f)
                        .clip(RoundedCornerShape(12.dp))
                        .background(KamattaColors.SurfaceVariant)
                        .padding(3.dp),
                ) {
                    TimelineTab.entries.forEach { tab ->
                        val selected = ui.selectedTab == tab
                        Box(
                            modifier = Modifier
                                .weight(1f)
                                .clip(RoundedCornerShape(10.dp))
                                .background(
                                    if (selected) KamattaColors.Surface else KamattaColors.SurfaceVariant,
                                )
                                .clickable { scope.launch { presenter.selectTab(tab) } }
                                .padding(vertical = 8.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(
                                text = tab.label,
                                fontSize = 13.sp,
                                fontWeight = FontWeight.Bold,
                                color = if (selected) KamattaColors.TextPrimary else KamattaColors.TextSecondary,
                            )
                        }
                    }
                }
                Surface(
                    shape = RoundedCornerShape(12.dp),
                    color = if (ui.filter.isActive) KamattaColors.PrimaryContainer else KamattaColors.Surface,
                    modifier = Modifier.clickable { onOpenFilter(ui.selectedTab, ui.filter) },
                ) {
                    Text(
                        text = if (ui.filter.isActive) "絞り込み中" else "絞り込み",
                        fontSize = 12.sp,
                        fontWeight = FontWeight.Bold,
                        color = KamattaColors.OnPrimaryContainer,
                        modifier = Modifier.padding(horizontal = 12.dp, vertical = 10.dp),
                    )
                }
            }

            if (ui.filter.isActive) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 16.dp)
                        .clip(RoundedCornerShape(10.dp))
                        .background(KamattaColors.PrimaryContainer)
                        .padding(horizontal = 12.dp, vertical = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text(
                        text = "絞り込み: ${ui.filter.summaryLabel()}",
                        fontSize = 12.sp,
                        color = KamattaColors.OnPrimaryContainer,
                        fontWeight = FontWeight.Bold,
                        modifier = Modifier.weight(1f),
                    )
                    TextButton(onClick = { scope.launch { presenter.clearFilter() } }) {
                        Text("解除", fontSize = 12.sp, color = KamattaColors.OnPrimaryContainer)
                    }
                }
                Spacer(modifier = Modifier.height(6.dp))
            }

            if (ui.errorMessage != null) {
                Surface(
                    modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 4.dp),
                    shape = RoundedCornerShape(10.dp),
                    color = KamattaColors.ErrorContainer,
                ) {
                    Row(
                        modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.SpaceBetween,
                    ) {
                        Text(
                            text = ui.errorMessage.orEmpty(),
                            fontSize = 12.sp,
                            color = KamattaColors.ErrorDark,
                            modifier = Modifier.weight(1f),
                        )
                        TextButton(onClick = { scope.launch { presenter.load() } }) {
                            Text("再読込", fontSize = 12.sp, color = KamattaColors.ErrorDark)
                        }
                    }
                }
            }

            if (ui.infoMessage != null) {
                Surface(
                    modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 4.dp),
                    shape = RoundedCornerShape(10.dp),
                    color = KamattaColors.PrimaryContainer,
                ) {
                    Text(
                        text = ui.infoMessage.orEmpty(),
                        fontSize = 12.sp,
                        color = KamattaColors.OnPrimaryContainer,
                        modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp),
                    )
                }
            }

            when {
                ui.isLoading && ui.posts.isEmpty() -> {
                    Box(
                        modifier = Modifier.fillMaxSize(),
                        contentAlignment = Alignment.Center,
                    ) {
                        CircularProgressIndicator()
                    }
                }
                ui.posts.isEmpty() -> {
                    // sd03-11: 表示する投稿がないことを表示する
                    Box(
                        modifier = Modifier.fillMaxSize().padding(24.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        Column(horizontalAlignment = Alignment.CenterHorizontally) {
                            Text(
                                text = "表示する投稿がありません",
                                fontSize = 15.sp,
                                fontWeight = FontWeight.Bold,
                                color = KamattaColors.TextSecondary,
                            )
                            Spacer(modifier = Modifier.height(8.dp))
                            TextButton(onClick = { scope.launch { presenter.load() } }) {
                                Text("更新する", color = KamattaColors.OnPrimaryContainer)
                            }
                        }
                    }
                }
                else -> {
                    LazyColumn(
                        modifier = Modifier.fillMaxSize(),
                        contentPadding = PaddingValues(
                            start = 16.dp,
                            end = 16.dp,
                            top = 4.dp,
                            bottom = 84.dp,
                        ),
                        verticalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        items(ui.posts, key = { it.postId }) { post ->
                            PostCard(
                                post = post,
                                onClick = { onOpenPostDetail(post.postId) },
                                onToggleLike = { scope.launch { presenter.toggleLike(post.postId) } },
                                onToggleShare = { scope.launch { presenter.toggleShare(post.postId) } },
                                onClickComment = { onOpenPostDetail(post.postId) },
                                onVotePoll = { sortOrder ->
                                    scope.launch { presenter.votePoll(post.postId, sortOrder) }
                                },
                                onClickAuthor = onOpenUserProfile,
                                onReport = onReportPost?.let { report -> { report(post.postId) } },
                                onDeleteConfirmed = {
                                    scope.launch { presenter.deletePost(post.postId) }
                                },
                                maxBodyLines = 6,
                            )
                        }
                    }
                }
            }
        }

        // sd03-25〜26: 投稿作成ボタン
        FloatingActionButton(
            onClick = onOpenComposer,
            containerColor = KamattaColors.Primary,
            contentColor = KamattaColors.TextPrimary,
            modifier = Modifier.align(Alignment.BottomEnd).padding(16.dp),
        ) {
            Text(
                text = "＋ 投稿",
                fontWeight = FontWeight.Bold,
                fontSize = 13.sp,
                modifier = Modifier.padding(horizontal = 14.dp),
            )
        }
    }
}
