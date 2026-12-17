package jp.kamatta.app.ui

import jp.kamatta.app.data.ApiException
import jp.kamatta.app.data.EventApi
import jp.kamatta.app.data.EventListItemDto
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
    val events: List<EventListItemDto> = emptyList(),
    val eventsLoaded: Boolean = false,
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
    private val eventApi: EventApi,
    private val tokenStorage: TokenStorage,
    initialTab: UserProfileTab = UserProfileTab.POSTS,
) {
    private val _state = MutableStateFlow(
        UserProfileUiState(targetUserId = targetUserId, selectedTab = initialTab),
    )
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
                if (_state.value.selectedTab == UserProfileTab.EVENTS) {
                    loadEvents()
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

    /** sd22-20〜25: タブを切り替える(イベントタブ選択時に公開範囲内のイベント一覧を取得する)。 */
    suspend fun selectTab(tab: UserProfileTab) {
        _state.update { it.copy(selectedTab = tab, infoMessage = null, errorMessage = null) }
        if (tab == UserProfileTab.EVENTS) {
            loadEvents()
        }
    }

    /** sd22-21〜25: そのユーザーの公開範囲内イベント一覧を取得する。 */
    suspend fun loadEvents() {
        val token = tokenStorage.load() ?: return expireSession()
        _state.update { it.copy(isLoading = true, errorMessage = null) }
        runCatching { eventApi.listUserEvents(token, targetUserId) }.fold(
            onSuccess = { res ->
                _state.update {
                    it.copy(
                        isLoading = false,
                        events = res.events,
                        eventsLoaded = true,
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

    /** sd22: イベントタブのいいね切り替え。 */
    suspend fun toggleEventLike(eventId: Long) {
        val token = tokenStorage.load() ?: return expireSession()
        runCatching { eventApi.toggleLike(token, eventId) }.fold(
            onSuccess = { res ->
                _state.update { s ->
                    s.copy(
                        events = s.events.map {
                            if (it.eventId == res.eventId) {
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

    /** sd22: イベントタブの共有切り替え。 */
    suspend fun toggleEventShare(eventId: Long) {
        val token = tokenStorage.load() ?: return expireSession()
        runCatching { eventApi.toggleShare(token, eventId) }.fold(
            onSuccess = { res ->
                _state.update { s ->
                    s.copy(
                        events = s.events.map {
                            if (it.eventId == res.eventId) {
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

    /** sd22: 相手が参加している自分のイベントをその場から削除する(sd40)。成功時 true。 */
    suspend fun deleteEvent(eventId: Long): Boolean {
        val token = tokenStorage.load()
        if (token.isNullOrBlank()) {
            expireSession()
            return false
        }
        return runCatching { eventApi.deleteEvent(token, eventId) }.fold(
            onSuccess = {
                _state.update { s ->
                    s.copy(
                        events = s.events.filterNot { it.eventId == eventId },
                        infoMessage = "イベントを削除しました",
                    )
                }
                true
            },
            onFailure = {
                handleFailure(it)
                false
            },
        )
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

    /** sd22-54〜55: 「DMを送る」を押したら対象ユーザーとの DM トーク画面(sd18)へ移る。 */
    fun openDm(onOpenDm: (Long) -> Unit) {
        if (!_state.value.isSelf) {
            onOpenDm(targetUserId)
        }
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
