package jp.kamatta.app.ui

import jp.kamatta.app.data.ApiException
import jp.kamatta.app.data.EventApi
import jp.kamatta.app.data.EventListItemDto
import jp.kamatta.app.data.PostApi
import jp.kamatta.app.data.PostItem
import jp.kamatta.app.data.SocialApi
import jp.kamatta.app.data.UserProfileDetail
import jp.kamatta.app.platform.TokenStorage
import jp.kamatta.app.util.codePointLength
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update

enum class ProfileTab(val label: String) {
    POSTS("投稿"),
    EVENTS("イベント"),
    SHARES("共有"),
}

data class ProfileUiState(
    val profile: UserProfileDetail? = null,
    val selectedTab: ProfileTab = ProfileTab.POSTS,
    val posts: List<PostItem> = emptyList(),
    val events: List<EventListItemDto> = emptyList(),
    val eventsLoaded: Boolean = false,
    val sharedPosts: List<PostItem> = emptyList(),
    val sharesLoaded: Boolean = false,
    val isLoading: Boolean = true,
    val editingPostId: Long? = null,
    val editingBody: String = "",
    val editValidationError: String? = null,
    val isSavingEdit: Boolean = false,
    val infoMessage: String? = null,
    val errorMessage: String? = null,
    val sessionExpired: Boolean = false,
)

/** sd19 プロフィール画面の Presenter。 */
class ProfilePresenter(
    private val socialApi: SocialApi,
    private val postApi: PostApi,
    private val eventApi: EventApi,
    private val tokenStorage: TokenStorage,
    initialTab: ProfileTab = ProfileTab.POSTS,
) {
    private val _state = MutableStateFlow(ProfileUiState(selectedTab = initialTab))
    val state: StateFlow<ProfileUiState> = _state.asStateFlow()

    fun reset() {
        _state.value = ProfileUiState()
    }

    /** sd19-1〜9: 自分のプロフィールと投稿一覧を取得する(イベント/共有タブ表示中なら一覧も更新する)。 */
    suspend fun load() {
        val token = tokenStorage.load()
        if (token.isNullOrBlank()) {
            expireSession()
            return
        }
        _state.update { it.copy(isLoading = true, errorMessage = null) }
        runCatching { socialApi.getOwnProfile(token) }.fold(
            onSuccess = { res ->
                _state.update {
                    it.copy(
                        isLoading = false,
                        profile = res.profile,
                        posts = res.posts,
                        errorMessage = null,
                    )
                }
                when (_state.value.selectedTab) {
                    ProfileTab.EVENTS -> loadEvents()
                    ProfileTab.SHARES -> loadSharedPosts()
                    ProfileTab.POSTS -> Unit
                }
            },
            onFailure = { handleFailure(it) },
        )
    }

    /** sd19-10・19: タブを切り替える(イベント・共有タブ選択時に一覧を読み込む)。 */
    suspend fun selectTab(tab: ProfileTab) {
        _state.update { it.copy(selectedTab = tab, errorMessage = null, infoMessage = null) }
        when (tab) {
            ProfileTab.EVENTS -> loadEvents()
            ProfileTab.SHARES -> loadSharedPosts()
            ProfileTab.POSTS -> Unit
        }
    }

    /** sd19-11〜18: 自分が主催または参加するイベント一覧を取得する。 */
    suspend fun loadEvents() {
        val token = tokenStorage.load() ?: return expireSession()
        _state.update { it.copy(isLoading = true, errorMessage = null) }
        runCatching { eventApi.listOwnEvents(token) }.fold(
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
            onFailure = { handleFailure(it) },
        )
    }

    /** sd19: イベントタブのいいね切り替え。 */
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

    /** sd19: イベントタブの共有切り替え。 */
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

    /** sd19 ref イベントの削除(sd40): 自分のイベントを削除する。成功時 true。 */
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

    /** sd19-20〜24: 自分が共有した投稿一覧を取得する。 */
    suspend fun loadSharedPosts() {
        val token = tokenStorage.load() ?: return expireSession()
        _state.update { it.copy(isLoading = true, errorMessage = null) }
        runCatching { socialApi.getOwnSharedPosts(token) }.fold(
            onSuccess = { res ->
                _state.update {
                    it.copy(
                        isLoading = false,
                        sharedPosts = res.posts,
                        sharesLoaded = true,
                        errorMessage = null,
                    )
                }
            },
            onFailure = { handleFailure(it) },
        )
    }

    /** sd19-25〜26: 投稿の本文編集を開始する。 */
    fun startEditPost(post: PostItem) {
        _state.update {
            it.copy(
                editingPostId = post.postId,
                editingBody = post.body,
                editValidationError = null,
                infoMessage = null,
            )
        }
    }

    fun updateEditingBody(value: String) {
        _state.update { it.copy(editingBody = value, editValidationError = null) }
    }

    fun cancelEditPost() {
        _state.update {
            it.copy(
                editingPostId = null,
                editingBody = "",
                editValidationError = null,
                isSavingEdit = false,
            )
        }
    }

    /** sd19-27〜35: 投稿本文を更新する。 */
    suspend fun submitEditPost(): Boolean {
        val token = tokenStorage.load()
        if (token.isNullOrBlank()) {
            expireSession()
            return false
        }
        val postId = _state.value.editingPostId ?: return false
        val body = _state.value.editingBody.trim()
        if (body.isEmpty()) {
            _state.update { it.copy(editValidationError = "本文を入力してください") }
            return false
        }
        if (body.codePointLength() > 300) {
            _state.update { it.copy(editValidationError = "本文は 300 文字以内で入力してください") }
            return false
        }
        _state.update { it.copy(isSavingEdit = true, editValidationError = null, errorMessage = null) }
        return runCatching { socialApi.editPost(token, postId, body) }.fold(
            onSuccess = { updated ->
                _state.update { s ->
                    s.copy(
                        isSavingEdit = false,
                        editingPostId = null,
                        editingBody = "",
                        posts = s.posts.map { if (it.postId == updated.postId) updated else it },
                        sharedPosts = s.sharedPosts.map {
                            if (it.postId == updated.postId) updated else it
                        },
                        infoMessage = "投稿を更新しました",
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

    /** sd19-36〜41: 自分の投稿の固定状態を切り替える。 */
    suspend fun togglePinPost(postId: Long) {
        val token = tokenStorage.load() ?: return expireSession()
        runCatching { socialApi.togglePinPost(token, postId) }.fold(
            onSuccess = { res ->
                _state.update { s ->
                    val updated = s.posts
                        .map { if (it.postId == res.postId) it.copy(isPinned = res.isPinned) else it }
                        .sortedWith(compareByDescending<PostItem> { it.isPinned }.thenByDescending { it.postedAt })
                    s.copy(
                        posts = updated,
                        infoMessage = if (res.isPinned) "投稿を固定しました" else "固定を解除しました",
                    )
                }
            },
            onFailure = { handleFailure(it) },
        )
    }

    suspend fun toggleLike(postId: Long) {
        val token = tokenStorage.load() ?: return expireSession()
        runCatching { postApi.toggleLike(token, postId) }.fold(
            onSuccess = { res ->
                updatePostEverywhere(res.postId) {
                    it.copy(likedByMe = res.liked, likeCount = res.likeCount)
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
                    val nextPosts = s.posts.map {
                        if (it.postId == res.postId) {
                            it.copy(sharedByMe = res.shared, shareCount = res.shareCount)
                        } else {
                            it
                        }
                    }
                    val nextShares = if (res.shared) {
                        s.sharedPosts.map {
                            if (it.postId == res.postId) {
                                it.copy(sharedByMe = true, shareCount = res.shareCount)
                            } else {
                                it
                            }
                        }
                    } else {
                        s.sharedPosts.filterNot { it.postId == res.postId }
                    }
                    s.copy(posts = nextPosts, sharedPosts = nextShares)
                }
            },
            onFailure = { handleFailure(it) },
        )
    }

    suspend fun votePoll(postId: Long, sortOrder: Int) {
        val token = tokenStorage.load() ?: return expireSession()
        runCatching { postApi.votePoll(token, postId, sortOrder) }.fold(
            onSuccess = { res ->
                updatePostEverywhere(res.postId) { it.copy(poll = res.poll) }
            },
            onFailure = { handleFailure(it) },
        )
    }

    suspend fun deletePost(postId: Long) {
        val token = tokenStorage.load() ?: return expireSession()
        runCatching { postApi.deletePost(token, postId) }.fold(
            onSuccess = {
                _state.update { s ->
                    val wasOwn = s.posts.any { it.postId == postId }
                    s.copy(
                        posts = s.posts.filterNot { it.postId == postId },
                        sharedPosts = s.sharedPosts.filterNot { it.postId == postId },
                        profile = s.profile?.let { pr ->
                            if (wasOwn) {
                                pr.copy(postCount = (pr.postCount - 1).coerceAtLeast(0))
                            } else {
                                pr
                            }
                        },
                        infoMessage = "投稿を削除しました",
                    )
                }
            },
            onFailure = { handleFailure(it) },
        )
    }

    fun showShareProfileNotice() {
        val name = _state.value.profile?.displayName ?: "プロフィール"
        _state.update { it.copy(infoMessage = "「$name」のプロフィール共有機能は今後のアップデートで対応予定です") }
    }

    private fun updatePostEverywhere(postId: Long, transform: (PostItem) -> PostItem) {
        _state.update { s ->
            s.copy(
                posts = s.posts.map { if (it.postId == postId) transform(it) else it },
                sharedPosts = s.sharedPosts.map { if (it.postId == postId) transform(it) else it },
            )
        }
    }

    private fun expireSession() {
        tokenStorage.clear()
        _state.update { it.copy(isLoading = false, isSavingEdit = false, sessionExpired = true) }
    }

    private fun handleFailure(e: Throwable) {
        if (e is ApiException && e.statusCode == 401) {
            expireSession()
        } else {
            _state.update {
                it.copy(
                    isLoading = false,
                    isSavingEdit = false,
                    errorMessage = e.message ?: "通信エラーが発生しました",
                )
            }
        }
    }
}
