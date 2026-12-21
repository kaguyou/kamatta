package jp.kamatta.app.ui

// sd05 投稿詳細画面(本文・編集済み表示・コメント一覧・コメント送信・リアクション・削除)。fragment_post_detail.xml。
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import jp.kamatta.app.generated.resources.Res
import jp.kamatta.app.generated.resources.ic_shape_18539
import kotlinx.coroutines.launch

@Composable
fun PostDetailScreen(
    presenter: PostDetailPresenter,
    onBack: () -> Unit,
    onPostDeleted: () -> Unit,
    onSessionExpired: () -> Unit,
    // sd22-1: 投稿者を押したらユーザープロフィール画面へ
    onOpenUserProfile: ((Long) -> Unit)? = null,
    // sd06-1: 投稿・コメントの通報ボタン(投稿ID を渡す)
    onReportPost: ((Long) -> Unit)? = null,
) {
    val ui by presenter.state.collectAsState()
    val scope = rememberCoroutineScope()

    LaunchedEffect(presenter) {
        presenter.load()
    }
    LaunchedEffect(ui.postDeleted) {
        if (ui.postDeleted) onPostDeleted()
    }
    LaunchedEffect(ui.sessionExpired) {
        if (ui.sessionExpired) onSessionExpired()
    }

    Scaffold(
        containerColor = KamattaColors.Background,
        topBar = {
            // fragment_post_detail.xml: primary_container の四角に戻る+「投稿」+通知ベル
            BackTopBar(title = "投稿", onBack = onBack, showBell = true)
        },
        bottomBar = {
            if (ui.post != null) {
                // 下のコメント欄(bg_white_edge_t_2: 入力欄 44dp・送信は primary_container の四角)
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .background(KamattaColors.White)
                        .topBorder(KamattaColors.Border),
                ) {
                    if (ui.validationError != null) {
                        FieldError(
                            text = ui.validationError.orEmpty(),
                            modifier = Modifier.padding(start = 16.dp, top = 8.dp, end = 16.dp),
                        )
                    }
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(start = 16.dp, top = 9.dp, end = 16.dp, bottom = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        KamattaTextField(
                            value = ui.commentInput,
                            onValueChange = { presenter.updateCommentInput(it) },
                            placeholder = "コメントを書く",
                            isError = ui.validationError != null,
                            minHeight = 44.dp,
                            contentDescription = "コメント",
                            modifier = Modifier.weight(1f),
                        )
                        TopBarIconButton(
                            icon = Res.drawable.ic_shape_18539,
                            contentDescription = "送信",
                            onClick = {
                                if (!ui.isSubmittingComment) scope.launch { presenter.submitComment() }
                            },
                        )
                    }
                }
            }
        },
    ) { innerPadding ->
        when {
            ui.isLoading -> {
                LoadingBox(Modifier.padding(innerPadding))
            }
            ui.notFound -> {
                // sd05-10: 公開範囲外・削除済みの場合
                EmptyStateBox(
                    text = "投稿を表示できません\n削除されたか、閲覧できる公開範囲外の投稿です。",
                    modifier = Modifier.padding(innerPadding).padding(16.dp),
                )
            }
            ui.post != null -> {
                val mainPost = ui.post!!
                // fragment_post_detail.xml: 投稿のカード → 「コメント N件」(上 12) → コメントの小さいカード(最初は上 12、以降は 6)
                LazyColumn(
                    modifier = Modifier.fillMaxSize().padding(innerPadding),
                    contentPadding = PaddingValues(horizontal = 16.dp, vertical = 12.dp),
                ) {
                    if (ui.errorMessage != null) {
                        item { ErrorBanner(message = ui.errorMessage.orEmpty(), modifier = Modifier.padding(bottom = 10.dp)) }
                    }

                    item {
                        PostCard(
                            post = mainPost,
                            onToggleLike = { scope.launch { presenter.toggleLike(mainPost.postId) } },
                            onToggleShare = { scope.launch { presenter.toggleShare(mainPost.postId) } },
                            onVotePoll = { so -> scope.launch { presenter.votePoll(so) } },
                            onDeleteConfirmed = { scope.launch { presenter.deletePost(mainPost.postId) } },
                            onClickAuthor = onOpenUserProfile,
                            onReport = onReportPost?.let { report -> { report(mainPost.postId) } },
                        )
                    }

                    item {
                        Text(
                            text = "コメント ${ui.comments.size}件",
                            fontSize = KamattaTextSize.T13,
                            fontWeight = FontWeight.Bold,
                            color = KamattaColors.TextPrimary,
                            modifier = Modifier.padding(start = 2.dp, top = 14.dp, end = 2.dp),
                        )
                    }

                    if (ui.comments.isEmpty()) {
                        item {
                            EmptyStateBox(text = "まだコメントはありません。", modifier = Modifier.padding(top = 12.dp))
                        }
                    } else {
                        itemsIndexed(ui.comments, key = { _, c -> c.postId }) { index, comment ->
                            CommentCard(
                                post = comment,
                                onToggleLike = { scope.launch { presenter.toggleLike(comment.postId) } },
                                onToggleShare = { scope.launch { presenter.toggleShare(comment.postId) } },
                                onDeleteConfirmed = {
                                    scope.launch { presenter.deletePost(comment.postId) }
                                },
                                onClickAuthor = onOpenUserProfile,
                                onReport = onReportPost?.let { report -> { report(comment.postId) } },
                                modifier = Modifier.padding(top = if (index == 0) 12.dp else 6.dp),
                            )
                        }
                    }
                }
            }
        }
    }
}
