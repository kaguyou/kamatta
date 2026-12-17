package jp.kamatta.app.ui

import jp.kamatta.app.data.ApiException
import jp.kamatta.app.data.PostApi
import jp.kamatta.app.data.PostFilter
import jp.kamatta.app.data.PostItem
import jp.kamatta.app.platform.TokenStorage
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update

enum class TimelineTab(val apiValue: String, val label: String) {
    ALL("all", "タイムライン"),
    FOLLOWING("following", "フォロー中"),
}

data class TimelineUiState(
    val selectedTab: TimelineTab = TimelineTab.ALL,
    val filter: PostFilter = PostFilter(),
    val posts: List<PostItem> = emptyList(),
    val hasUnreadDm: Boolean = false,
    val isLoading: Boolean = true,
    val errorMessage: String? = null,
    val infoMessage: String? = null,
    val sessionExpired: Boolean = false,
)

/** sd03 タイムライン画面・sd39 リアクション・sd41 投稿削除の Presenter。 */
class TimelinePresenter(
    private val api: PostApi,
    private val tokenStorage: TokenStorage,
) {
    private val _state = MutableStateFlow(TimelineUiState())
    val state: StateFlow<TimelineUiState> = _state.asStateFlow()

    /**
     * ログイン・新規登録・ログアウトのときに初期状態へ戻す。App 直下で持つので、
     * 401 で立てた sessionExpired や前の人の投稿・絞り込みを次の人に持ち越さない(#148 の合わせ込み、#147 と同じ型)。
     */
    fun reset() {
        _state.value = TimelineUiState()
    }

    /** sd03-1〜11 / sd03-12〜20: 現在のタブと絞り込み条件で投稿一覧を取得する。 */
    suspend fun load() {
        val token = tokenStorage.load()
        if (token.isNullOrBlank()) {
            expireSession()
            return
        }
        val current = _state.value
        _state.update { it.copy(isLoading = true, errorMessage = null, infoMessage = null) }
        when (current.selectedTab) {
            TimelineTab.ALL -> {
                runCatching { api.getTimeline(token, current.filter) }.fold(
                    onSuccess = { res ->
                        _state.update {
                            it.copy(
                                isLoading = false,
                                posts = res.posts,
                                hasUnreadDm = res.hasUnreadDm,
                                errorMessage = null,
                            )
                        }
                    },
                    onFailure = { handleFailure(it) },
                )
            }
            TimelineTab.FOLLOWING -> {
                runCatching { api.getFollowingTimeline(token, current.filter) }.fold(
                    onSuccess = { res ->
                        _state.update {
                            it.copy(
                                isLoading = false,
                                posts = res.posts,
                                errorMessage = null,
                            )
                        }
                    },
                    onFailure = { handleFailure(it) },
                )
            }
        }
    }

    /** sd03-12: タブを切り替えて再取得する。 */
    suspend fun selectTab(tab: TimelineTab) {
        if (_state.value.selectedTab == tab && !_state.value.isLoading) return
        _state.update { it.copy(selectedTab = tab) }
        load()
    }

    /** sd10-22: 絞り込み条件を適用して再取得する。 */
    suspend fun applyFilter(filter: PostFilter) {
        _state.update { it.copy(filter = filter) }
        load()
    }

    /** 絞り込みを解除して再取得する。 */
    suspend fun clearFilter() {
        applyFilter(PostFilter())
    }

    /** sd39-1〜17: いいねを切り替える。 */
    suspend fun toggleLike(postId: Long) {
        val token = tokenStorage.load() ?: return expireSession()
        runCatching { api.toggleLike(token, postId) }.fold(
            onSuccess = { res ->
                _state.update { s ->
                    s.copy(
                        posts = s.posts.map { p ->
                            if (p.postId == res.postId) {
                                p.copy(likedByMe = res.liked, likeCount = res.likeCount)
                            } else {
                                p
                            }
                        },
                        errorMessage = null,
                    )
                }
            },
            onFailure = { handleFailure(it) },
        )
    }

    /** sd39-18〜34: 共有を切り替える。 */
    suspend fun toggleShare(postId: Long) {
        val token = tokenStorage.load() ?: return expireSession()
        runCatching { api.toggleShare(token, postId) }.fold(
            onSuccess = { res ->
                _state.update { s ->
                    s.copy(
                        posts = s.posts.map { p ->
                            if (p.postId == res.postId) {
                                p.copy(sharedByMe = res.shared, shareCount = res.shareCount)
                            } else {
                                p
                            }
                        },
                        errorMessage = null,
                    )
                }
            },
            onFailure = { handleFailure(it) },
        )
    }

    /** sd39-35〜46: アンケートに投票する。 */
    suspend fun votePoll(postId: Long, sortOrder: Int) {
        val token = tokenStorage.load() ?: return expireSession()
        runCatching { api.votePoll(token, postId, sortOrder) }.fold(
            onSuccess = { res ->
                _state.update { s ->
                    s.copy(
                        posts = s.posts.map { p ->
                            if (p.postId == res.postId) p.copy(poll = res.poll) else p
                        },
                        errorMessage = null,
                    )
                }
            },
            onFailure = { handleFailure(it) },
        )
    }

    /** sd41-1〜27: 自分の投稿を削除して一覧から消す。 */
    suspend fun deletePost(postId: Long) {
        val token = tokenStorage.load() ?: return expireSession()
        runCatching { api.deletePost(token, postId) }.fold(
            onSuccess = {
                _state.update { s ->
                    s.copy(
                        posts = s.posts.filterNot { it.postId == postId },
                        infoMessage = "投稿を削除しました",
                        errorMessage = null,
                    )
                }
            },
            onFailure = { e ->
                if (e is ApiException && e.statusCode == 401) {
                    expireSession()
                } else {
                    _state.update {
                        it.copy(errorMessage = "投稿を削除できませんでした: ${e.message ?: "通信エラー"}")
                    }
                }
            },
        )
    }

    private fun expireSession() {
        tokenStorage.clear()
        _state.update { it.copy(isLoading = false, sessionExpired = true) }
    }

    private fun handleFailure(e: Throwable) {
        if (e is ApiException && e.statusCode == 401) {
            expireSession()
        } else {
            _state.update {
                it.copy(
                    isLoading = false,
                    errorMessage = "通信エラーが発生しました: ${e.message ?: "不明なエラー"}",
                )
            }
        }
    }
}
