package jp.kamatta.app.ui

import jp.kamatta.app.data.ApiException
import jp.kamatta.app.data.PostApi
import jp.kamatta.app.data.PostItem
import jp.kamatta.app.platform.TokenStorage
import jp.kamatta.app.util.codePointLength
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update

data class PostDetailUiState(
    val post: PostItem? = null,
    val comments: List<PostItem> = emptyList(),
    val commentInput: String = "",
    val isLoading: Boolean = true,
    val isSubmittingComment: Boolean = false,
    val notFound: Boolean = false,
    val postDeleted: Boolean = false,
    val validationError: String? = null,
    val errorMessage: String? = null,
    val sessionExpired: Boolean = false,
)

/** sd05 投稿詳細画面(コメント・リアクション・削除)の Presenter。 */
class PostDetailPresenter(
    private val postId: Long,
    private val api: PostApi,
    private val tokenStorage: TokenStorage,
) {
    private val _state = MutableStateFlow(PostDetailUiState())
    val state: StateFlow<PostDetailUiState> = _state.asStateFlow()

    /** sd05-1〜10: 投稿詳細とコメント一覧を取得する。範囲外・削除済みは notFound = true。 */
    suspend fun load() {
        val token = tokenStorage.load()
        if (token.isNullOrBlank()) {
            expireSession()
            return
        }
        _state.update { it.copy(isLoading = true, notFound = false, errorMessage = null) }
        runCatching { api.getPostDetail(token, postId) }.fold(
            onSuccess = { res ->
                _state.update {
                    it.copy(
                        isLoading = false,
                        post = res.post,
                        comments = res.comments,
                        notFound = false,
                        errorMessage = null,
                    )
                }
            },
            onFailure = { e ->
                if (e is ApiException && e.statusCode == 404) {
                    _state.update { it.copy(isLoading = false, post = null, notFound = true) }
                } else {
                    handleFailure(e)
                }
            },
        )
    }

    fun updateCommentInput(value: String) {
        _state.update { it.copy(commentInput = value, validationError = null) }
    }

    /** sd05-11〜23: コメントを送信する(空は送信不可)。 */
    suspend fun submitComment(): Boolean {
        val token = tokenStorage.load()
        if (token.isNullOrBlank()) {
            expireSession()
            return false
        }
        val text = _state.value.commentInput.trim()
        if (text.isEmpty()) {
            _state.update { it.copy(validationError = "コメントを入力してください") }
            return false
        }
        if (text.codePointLength() > 300) {
            _state.update { it.copy(validationError = "コメントは 300 文字以内で入力してください") }
            return false
        }
        _state.update { it.copy(isSubmittingComment = true, validationError = null, errorMessage = null) }
        return runCatching { api.createComment(token, postId, text) }.fold(
            onSuccess = { created ->
                _state.update { s ->
                    s.copy(
                        isSubmittingComment = false,
                        commentInput = "",
                        comments = s.comments + created,
                        post = s.post?.copy(commentCount = s.post.commentCount + 1),
                    )
                }
                true
            },
            onFailure = { e ->
                handleFailure(e)
                false
            },
        )
    }

    /** sd39-1〜17: 投稿またはコメントのいいねを切り替える。 */
    suspend fun toggleLike(targetPostId: Long) {
        val token = tokenStorage.load() ?: return expireSession()
        runCatching { api.toggleLike(token, targetPostId) }.fold(
            onSuccess = { res ->
                _state.update { s ->
                    s.copy(
                        post = s.post?.let { p ->
                            if (p.postId == res.postId) {
                                p.copy(likedByMe = res.liked, likeCount = res.likeCount)
                            } else {
                                p
                            }
                        },
                        comments = s.comments.map { c ->
                            if (c.postId == res.postId) {
                                c.copy(likedByMe = res.liked, likeCount = res.likeCount)
                            } else {
                                c
                            }
                        },
                    )
                }
            },
            onFailure = { handleFailure(it) },
        )
    }

    /** sd39-18〜34: 投稿またはコメントの共有を切り替える。 */
    suspend fun toggleShare(targetPostId: Long) {
        val token = tokenStorage.load() ?: return expireSession()
        runCatching { api.toggleShare(token, targetPostId) }.fold(
            onSuccess = { res ->
                _state.update { s ->
                    s.copy(
                        post = s.post?.let { p ->
                            if (p.postId == res.postId) {
                                p.copy(sharedByMe = res.shared, shareCount = res.shareCount)
                            } else {
                                p
                            }
                        },
                        comments = s.comments.map { c ->
                            if (c.postId == res.postId) {
                                c.copy(sharedByMe = res.shared, shareCount = res.shareCount)
                            } else {
                                c
                            }
                        },
                    )
                }
            },
            onFailure = { handleFailure(it) },
        )
    }

    /** sd39-35〜46: アンケートに投票する。 */
    suspend fun votePoll(sortOrder: Int) {
        val token = tokenStorage.load() ?: return expireSession()
        runCatching { api.votePoll(token, postId, sortOrder) }.fold(
            onSuccess = { res ->
                _state.update { s ->
                    s.copy(post = s.post?.copy(poll = res.poll))
                }
            },
            onFailure = { handleFailure(it) },
        )
    }

    /** sd41-1〜27: 投稿または自分のコメントを削除する。 */
    suspend fun deletePost(targetPostId: Long) {
        val token = tokenStorage.load() ?: return expireSession()
        runCatching { api.deletePost(token, targetPostId) }.fold(
            onSuccess = {
                if (targetPostId == postId) {
                    _state.update { it.copy(postDeleted = true) }
                } else {
                    _state.update { s ->
                        s.copy(
                            comments = s.comments.filterNot { it.postId == targetPostId },
                            post = s.post?.copy(
                                commentCount = (s.post.commentCount - 1).coerceAtLeast(0),
                            ),
                        )
                    }
                }
            },
            onFailure = { handleFailure(it) },
        )
    }

    private fun expireSession() {
        tokenStorage.clear()
        _state.update {
            it.copy(isLoading = false, isSubmittingComment = false, sessionExpired = true)
        }
    }

    private fun handleFailure(e: Throwable) {
        if (e is ApiException && e.statusCode == 401) {
            expireSession()
        } else {
            _state.update {
                it.copy(
                    isLoading = false,
                    isSubmittingComment = false,
                    errorMessage = "通信エラーが発生しました: ${e.message ?: "不明なエラー"}",
                )
            }
        }
    }
}
