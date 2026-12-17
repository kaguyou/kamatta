package jp.kamatta.app.ui

// sd05 投稿詳細画面(本文・編集済み表示・コメント一覧・コメント送信・リアクション・削除)。
import androidx.compose.foundation.background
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
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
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
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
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
            Column(modifier = Modifier.background(KamattaColors.Surface)) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 12.dp, vertical = 10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    TextButton(onClick = onBack) {
                        Text("戻る", color = KamattaColors.OnPrimaryContainer, fontWeight = FontWeight.Bold)
                    }
                    Text(
                        text = "投稿",
                        fontSize = 18.sp,
                        fontWeight = FontWeight.Bold,
                        color = KamattaColors.TextPrimary,
                    )
                }
                HorizontalDivider(color = KamattaColors.Border)
            }
        },
        bottomBar = {
            if (ui.post != null) {
                Surface(color = KamattaColors.Surface) {
                    Column {
                        HorizontalDivider(color = KamattaColors.Border)
                        if (ui.validationError != null) {
                            Text(
                                text = ui.validationError.orEmpty(),
                                fontSize = 12.sp,
                                color = KamattaColors.Error,
                                modifier = Modifier.padding(horizontal = 16.dp, vertical = 4.dp),
                            )
                        }
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 12.dp, vertical = 8.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            OutlinedTextField(
                                value = ui.commentInput,
                                onValueChange = { presenter.updateCommentInput(it) },
                                modifier = Modifier.weight(1f),
                                placeholder = { Text("コメントを書く") },
                                singleLine = true,
                            )
                            Button(
                                onClick = { scope.launch { presenter.submitComment() } },
                                enabled = !ui.isSubmittingComment,
                                colors = ButtonDefaults.buttonColors(
                                    containerColor = KamattaColors.Primary,
                                    contentColor = KamattaColors.TextPrimary,
                                ),
                                shape = RoundedCornerShape(10.dp),
                            ) {
                                Text("送信", fontWeight = FontWeight.Bold)
                            }
                        }
                    }
                }
            }
        },
    ) { innerPadding ->
        when {
            ui.isLoading -> {
                Box(
                    modifier = Modifier.fillMaxSize().padding(innerPadding),
                    contentAlignment = Alignment.Center,
                ) {
                    CircularProgressIndicator()
                }
            }
            ui.notFound -> {
                // sd05-10: 公開範囲外・削除済みの場合
                Box(
                    modifier = Modifier.fillMaxSize().padding(innerPadding).padding(24.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    Column(horizontalAlignment = Alignment.CenterHorizontally) {
                        Text(
                            text = "投稿を表示できません",
                            fontSize = 16.sp,
                            fontWeight = FontWeight.Bold,
                            color = KamattaColors.TextPrimary,
                        )
                        Spacer(modifier = Modifier.height(6.dp))
                        Text(
                            text = "削除されたか、閲覧できる公開範囲外の投稿です。",
                            fontSize = 13.sp,
                            color = KamattaColors.TextSecondary,
                        )
                    }
                }
            }
            ui.post != null -> {
                val mainPost = ui.post!!
                LazyColumn(
                    modifier = Modifier.fillMaxSize().padding(innerPadding),
                    contentPadding = PaddingValues(16.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    if (ui.errorMessage != null) {
                        item {
                            Surface(
                                modifier = Modifier.fillMaxWidth(),
                                shape = RoundedCornerShape(10.dp),
                                color = KamattaColors.ErrorContainer,
                            ) {
                                Text(
                                    text = ui.errorMessage.orEmpty(),
                                    fontSize = 12.sp,
                                    color = KamattaColors.ErrorDark,
                                    modifier = Modifier.padding(10.dp),
                                )
                            }
                        }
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
                            fontSize = 13.sp,
                            fontWeight = FontWeight.Bold,
                            color = KamattaColors.TextPrimary,
                            modifier = Modifier.padding(top = 6.dp),
                        )
                    }

                    if (ui.comments.isEmpty()) {
                        item {
                            Text(
                                text = "まだコメントはありません。",
                                fontSize = 13.sp,
                                color = KamattaColors.TextSecondary,
                            )
                        }
                    } else {
                        items(ui.comments, key = { it.postId }) { comment ->
                            PostCard(
                                post = comment,
                                onToggleLike = { scope.launch { presenter.toggleLike(comment.postId) } },
                                onToggleShare = { scope.launch { presenter.toggleShare(comment.postId) } },
                                onDeleteConfirmed = {
                                    scope.launch { presenter.deletePost(comment.postId) }
                                },
                                onClickAuthor = onOpenUserProfile,
                                onReport = onReportPost?.let { report -> { report(comment.postId) } },
                            )
                        }
                    }
                }
            }
        }
    }
}
