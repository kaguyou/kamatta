package jp.kamatta.app.ui

import jp.kamatta.app.data.ApiException
import jp.kamatta.app.data.DepartmentItem
import jp.kamatta.app.data.FollowUserItem
import jp.kamatta.app.data.PostApi
import jp.kamatta.app.data.PostFilter
import jp.kamatta.app.data.SocialApi
import jp.kamatta.app.platform.TokenStorage
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update

enum class FollowListTab(val apiValue: String, val label: String) {
    FOLLOWING("following", "フォロー中"),
    FOLLOWERS("followers", "フォロワー"),
}

data class FollowListUiState(
    val targetUserId: Long,
    val targetDisplayName: String = "",
    val followingCount: Int = 0,
    val followerCount: Int = 0,
    val selectedTab: FollowListTab = FollowListTab.FOLLOWERS,
    val searchQuery: String = "",
    val filter: PostFilter = PostFilter(),
    val departments: List<DepartmentItem> = emptyList(),
    val users: List<FollowUserItem> = emptyList(),
    val isLoading: Boolean = true,
    val notFound: Boolean = false,
    val errorMessage: String? = null,
    val sessionExpired: Boolean = false,
) {
    /** sd21-12: まだフォローしていない人(自分を除く)。 */
    val notFollowingUsers: List<FollowUserItem>
        get() = users.filter { !it.isSelf && !it.isFollowing }

    /** sd21-12: 相互フォローの人。 */
    val mutualUsers: List<FollowUserItem>
        get() = users.filter { it.isMutual }

    /** フォロー中だが相互でない人・自分など(フォロワー一覧での取りこぼし防止)。 */
    val otherUsers: List<FollowUserItem>
        get() = users.filter { it.isSelf || (it.isFollowing && !it.isMutual) }
}

/** sd21 フォロー一覧画面の Presenter。 */
class FollowListPresenter(
    private val targetUserId: Long,
    initialTab: FollowListTab,
    private val socialApi: SocialApi,
    private val postApi: PostApi,
    private val tokenStorage: TokenStorage,
) {
    private val _state = MutableStateFlow(
        FollowListUiState(targetUserId = targetUserId, selectedTab = initialTab),
    )
    val state: StateFlow<FollowListUiState> = _state.asStateFlow()

    /** sd21-1〜12: フォロー一覧と絞り込み用学科マスタを取得する。 */
    suspend fun load() {
        val token = tokenStorage.load()
        if (token.isNullOrBlank()) {
            expireSession()
            return
        }
        _state.update { it.copy(isLoading = true, notFound = false, errorMessage = null) }
        val current = _state.value
        runCatching {
            val res = socialApi.getFollows(
                token = token,
                userId = targetUserId,
                tab = current.selectedTab.apiValue,
                query = current.searchQuery.trim().takeIf { it.isNotEmpty() },
                filter = current.filter,
            )
            val depts = if (current.departments.isEmpty()) {
                runCatching { postApi.getDepartments(token).departments }.getOrDefault(emptyList())
            } else {
                current.departments
            }
            res to depts
        }.fold(
            onSuccess = { (res, depts) ->
                _state.update {
                    it.copy(
                        isLoading = false,
                        targetDisplayName = res.displayName,
                        followingCount = res.followingCount,
                        followerCount = res.followerCount,
                        users = res.users,
                        departments = depts,
                        notFound = false,
                        errorMessage = null,
                    )
                }
            },
            onFailure = { e ->
                if (e is ApiException && e.statusCode == 404) {
                    _state.update { it.copy(isLoading = false, notFound = true) }
                } else {
                    handleFailure(e)
                }
            },
        )
    }

    /** sd21-13〜21: フォロー中・フォロワーのタブを切り替える。 */
    suspend fun selectTab(tab: FollowListTab) {
        if (_state.value.selectedTab == tab) return
        _state.update { it.copy(selectedTab = tab) }
        load()
    }

    /** sd21-22〜27: 検索語を更新する。 */
    fun updateSearchQuery(value: String) {
        _state.update { it.copy(searchQuery = value) }
    }

    suspend fun submitSearch() {
        load()
    }

    /** sd21-28〜29: カレッジ・学科・学年で絞り込む。 */
    suspend fun applyFilter(filter: PostFilter) {
        _state.update { it.copy(filter = filter) }
        load()
    }

    suspend fun clearFilter() {
        _state.update { it.copy(filter = PostFilter()) }
        load()
    }

    /** sd21-30〜46: 一覧内のユーザーのフォロー状態を切り替える。 */
    suspend fun toggleFollow(userId: Long) {
        val token = tokenStorage.load() ?: return expireSession()
        runCatching { socialApi.toggleFollow(token, userId) }.fold(
            onSuccess = { res ->
                _state.update { s ->
                    val updated = s.users.map { u ->
                        if (u.userId == res.userId) {
                            u.copy(
                                isFollowing = res.following,
                                isMutual = !u.isSelf && res.following && u.isFollowedBy,
                            )
                        } else {
                            u
                        }
                    }
                    s.copy(users = updated, errorMessage = null)
                }
            },
            onFailure = { handleFailure(it) },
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
                    errorMessage = e.message ?: "通信エラーが発生しました",
                )
            }
        }
    }
}
