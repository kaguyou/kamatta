package jp.kamatta.app.ui

// sd03 タイムライン画面(全体 / フォロー中・絞り込み・投稿作成・投稿詳細・リアクション・削除)。
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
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
            // 全体 / フォロー中 タブ(fragment_timeline.xml btn3・btn4)
            Row(
                modifier = Modifier.fillMaxWidth().padding(start = 16.dp, top = 12.dp, end = 16.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                SegmentedTabs(
                    labels = TimelineTab.entries.map { it.label },
                    selectedIndex = TimelineTab.entries.indexOf(ui.selectedTab),
                    onSelect = { index -> scope.launch { presenter.selectTab(TimelineTab.entries[index]) } },
                    modifier = Modifier.weight(1f),
                )
                // sd03 絞り込み(sd10)。タイムラインのレイアウトに置き場所が無いので、タブの右に小さく置く(#151)
                Spacer(Modifier.width(6.dp))
                FilterIconButton(
                    active = ui.filter.isActive,
                    onClick = { onOpenFilter(ui.selectedTab, ui.filter) },
                    contentDescription = "カレッジ・学科・学年で絞り込む",
                )
            }

            if (ui.filter.isActive) {
                Row(modifier = Modifier.fillMaxWidth().padding(start = 16.dp, top = 8.dp, end = 16.dp)) {
                    RemovableChip(
                        label = ui.filter.summaryLabel(),
                        onRemove = { scope.launch { presenter.clearFilter() } },
                    )
                }
            }

            ui.errorMessage?.let { message ->
                ErrorBanner(
                    message = message,
                    onRetry = { scope.launch { presenter.load() } },
                    modifier = Modifier.padding(start = 16.dp, top = 8.dp, end = 16.dp),
                )
            }
            ui.infoMessage?.let { message ->
                InfoBanner(message = message, modifier = Modifier.padding(start = 16.dp, top = 8.dp, end = 16.dp))
            }

            when {
                ui.isLoading && ui.posts.isEmpty() -> LoadingBox()
                ui.posts.isEmpty() -> {
                    // sd03-11: 表示する投稿がないことを表示する
                    EmptyStateBox(
                        text = "表示する投稿がありません",
                        modifier = Modifier.padding(16.dp),
                        action = { KamattaTextButton("更新する", onClick = { scope.launch { presenter.load() } }) },
                    )
                }
                else -> {
                    LazyColumn(
                        modifier = Modifier.fillMaxSize(),
                        contentPadding = PaddingValues(
                            start = 16.dp,
                            end = 16.dp,
                            top = 12.dp,
                            bottom = FabBottomPadding,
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
                                maxBodyLines = 3,
                            )
                        }
                    }
                }
            }
        }

        // sd03-25〜26: 投稿作成ボタン(丸い ＋。fragment_timeline.xml btn33)
        KamattaFab(
            onClick = onOpenComposer,
            contentDescription = "投稿を作成",
            modifier = Modifier.align(Alignment.BottomEnd),
        )
    }
}
