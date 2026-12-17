package jp.kamatta.app.ui

import jp.kamatta.app.data.ApiException
import jp.kamatta.app.data.PostApi
import jp.kamatta.app.data.PostItem
import jp.kamatta.app.data.SocialApi
import jp.kamatta.app.data.UserProfileDetail
import jp.kamatta.app.platform.TokenStorage
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update

enum class UserProfileTab(val label: String) {
    POSTS("投稿"),
    EVENTS("イベント"),
}

data class UserProfileUiState(
    val targetUserId: Long,
    val profile: UserProfileDetail? = null,
    val isSelf: Boolean = false,
    val isFollowing: Boolean = false,
    val isFollowedBy: Boolean = false,
    val notifyEnabled: Boolean = false,
    val selectedTab: UserProfileTab = UserProfileTab.POSTS,
    val posts: List<PostItem> = emptyList(),
    val isLoading: Boolean = true,
    val isTogglingFollow: Boolean = false,
    val isTogglingNotification: Boolean = false,
    val notFound: Boolean = false,
    val infoMessage: String? = null,
    val errorMessage: String? = null,
    val sessionExpired: Boolean = false,
)

/** sd22 ユーザープロフィール画面の Presenter。 */
class UserProfilePresenter(
    private val targetUserId: Long,
    private val socialApi: SocialApi,
    private val postApi: PostApi,
    private val tokenStorage: TokenStorage,
) {
    private val _state = MutableStateFlow(UserProfileUiState(targetUserId = targetUserId))
    val state: StateFlow<UserProfileUiState> = _state.asStateFlow()

    /** sd22-1〜19: 他ユーザーのプロフィール・フォロー状態・ベル設定・公開範囲内投稿を取得する。 */
    suspend fun load() {
        val token = tokenStorage.load()
        if (token.isNullOrBlank()) {
            expireSession()
            return
        }
        _state.update { it.copy(isLoading = true, notFound = false, errorMessage = null) }
        runCatching { socialApi.getUserProfile(token, targetUserId) }.fold(
            onSuccess = { res ->
                _state.update {
                    it.copy(
                        isLoading = false,
                        profile = res.profile,
                        isSelf = res.isSelf,
                        isFollowing = res.isFollowing,
                        isFollowedBy = res.isFollowedBy,
                        notifyEnabled = res.notifyEnabled,
                        posts = res.posts,
                        notFound = false,
                        errorMessage = null,
                    )
                }
            },
            onFailure = { e ->
                if (e is ApiException && e.statusCode == 404) {
                    _state.update { it.copy(isLoading = false, profile = null, notFound = true) }
                } else {
                    handleFailure(e)
                }
            },
        )
    }

    fun selectTab(tab: UserProfileTab) {
        _state.update { it.copy(selectedTab = tab, infoMessage = null) }
    }

    /** sd22-26〜42: フォロー状態を切り替え、フォロワー数を更新する。 */
    suspend fun toggleFollow() {
        val token = tokenStorage.load() ?: return expireSession()
        if (_state.value.isSelf || _state.value.isTogglingFollow) return
        _state.update { it.copy(isTogglingFollow = true, errorMessage = null) }
        runCatching { socialApi.toggleFollow(token, targetUserId) }.fold(
            onSuccess = { res ->
                _state.update { s ->
                    s.copy(
                        isTogglingFollow = false,
                        isFollowing = res.following,
                        profile = s.profile?.copy(followerCount = res.followerCount),
                    )
                }
            },
            onFailure = { handleFailure(it) },
        )
    }

    /** sd22-43〜53: 相手別通知(ベル)のオン・オフを切り替える。 */
    suspend fun toggleNotification() {
        val token = tokenStorage.load() ?: return expireSession()
        if (_state.value.isSelf || _state.value.isTogglingNotification) return
        _state.update { it.copy(isTogglingNotification = true, errorMessage = null) }
        runCatching { socialApi.toggleUserNotification(token, targetUserId) }.fold(
            onSuccess = { res ->
                _state.update {
                    it.copy(
                        isTogglingNotification = false,
                        notifyEnabled = res.notifyEnabled,
                        infoMessage = if (res.notifyEnabled) {
                            "このユーザーの新しい投稿を通知します"
                        } else {
                            "このユーザーの通知をオフにしました"
                        },
                    )
                }
            },
            onFailure = { handleFailure(it) },
        )
    }

    fun showDmNotReadyNotice() {
        _state.update { it.copy(infoMessage = "DM 機能は今後のスライスで追加されます") }
    }

    suspend fun toggleLike(postId: Long) {
        val token = tokenStorage.load() ?: return expireSession()
        runCatching { postApi.toggleLike(token, postId) }.fold(
            onSuccess = { res ->
                _state.update { s ->
                    s.copy(
                        posts = s.posts.map {
                            if (it.postId == res.postId) {
                                it.copy(likedByMe = res.liked, likeCount = res.likeCount)
                            } else {
                                it
                            }
                        },
                    )
                }
            },
            onFailure = { handleFailure(it) },
        )
    }

    suspend fun toggleShare(postId: Long) {
        val token = tokenStorage.load() ?: return expireSession()
        runCatching { postApi.toggleShare(token, postId) }.fold(
            onSuccess = { res ->
                _state.update { s ->
                    s.copy(
                        posts = s.posts.map {
                            if (it.postId == res.postId) {
                                it.copy(sharedByMe = res.shared, shareCount = res.shareCount)
                            } else {
                                it
                            }
                        },
                    )
                }
            },
            onFailure = { handleFailure(it) },
        )
    }

    suspend fun votePoll(postId: Long, sortOrder: Int) {
        val token = tokenStorage.load() ?: return expireSession()
        runCatching { postApi.votePoll(token, postId, sortOrder) }.fold(
            onSuccess = { res ->
                _state.update { s ->
                    s.copy(
                        posts = s.posts.map {
                            if (it.postId == res.postId) it.copy(poll = res.poll) else it
                        },
                    )
                }
            },
            onFailure = { handleFailure(it) },
        )
    }

    private fun expireSession() {
        tokenStorage.clear()
        _state.update {
            it.copy(
                isLoading = false,
                isTogglingFollow = false,
                isTogglingNotification = false,
                sessionExpired = true,
            )
        }
    }

    private fun handleFailure(e: Throwable) {
        if (e is ApiException && e.statusCode == 401) {
            expireSession()
        } else {
            _state.update {
                it.copy(
                    isLoading = false,
                    isTogglingFollow = false,
                    isTogglingNotification = false,
                    errorMessage = e.message ?: "通信エラーが発生しました",
                )
            }
        }
    }
}
