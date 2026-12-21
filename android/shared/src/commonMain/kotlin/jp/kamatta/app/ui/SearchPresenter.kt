package jp.kamatta.app.ui

// sd15 検索画面の Presenter。
import jp.kamatta.app.data.ApiException
import jp.kamatta.app.data.NextScheduleItem
import jp.kamatta.app.data.PostApi
import jp.kamatta.app.data.PostFilter
import jp.kamatta.app.data.PostItem
import jp.kamatta.app.data.SearchApi
import jp.kamatta.app.data.SearchEventItem
import jp.kamatta.app.data.SearchFacilityItem
import jp.kamatta.app.data.SearchTab
import jp.kamatta.app.data.SearchUserItem
import jp.kamatta.app.data.TrendingKeyword
import jp.kamatta.app.platform.TokenStorage
import jp.kamatta.app.util.JstDate
import jp.kamatta.app.util.parseIsoToJstDateTime
import jp.kamatta.app.util.todayJstDate
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlin.time.Clock
import kotlin.time.ExperimentalTime

data class SearchUiState(
    val queryInput: String = "",
    val activeKeyword: String? = null,
    val selectedTab: SearchTab = SearchTab.POPULAR,
    val filter: PostFilter = PostFilter(),
    val recentKeywords: List<String> = emptyList(),
    val trending: List<TrendingKeyword> = emptyList(),
    val nextSchedule: NextScheduleItem? = null,
    /** 話題を読み込んだ時刻(エポック秒)。fragment_search_discover.xml の「11:20 更新」に出す。まだ読んでいなければ null。 */
    val discoverLoadedAtEpochSeconds: Long? = null,
    val facilities: List<SearchFacilityItem> = emptyList(),
    val posts: List<PostItem> = emptyList(),
    val users: List<SearchUserItem> = emptyList(),
    val events: List<SearchEventItem> = emptyList(),
    val isLoading: Boolean = false,
    val errorMessage: String? = null,
    val infoMessage: String? = null,
    val sessionExpired: Boolean = false,
) {
    val isShowingResults: Boolean
        get() = activeKeyword != null
}

/** sd15 検索画面(検索前・検索結果・リアクション連携)の Presenter。 */
@OptIn(ExperimentalTime::class)
class SearchPresenter(
    private val searchApi: SearchApi,
    private val postApi: PostApi,
    private val tokenStorage: TokenStorage,
    /** 今の時刻(エポック秒)。テストでは固定の値を渡す。 */
    private val nowEpochSeconds: () -> Long = { Clock.System.now().epochSeconds },
) {
    private val _state = MutableStateFlow(SearchUiState())
    val state: StateFlow<SearchUiState> = _state.asStateFlow()

    /** タブを続けて押したとき、古い検索の応答で新しい結果を上書きしないための通し番号。 */
    private var searchSeq = 0

    /** ログイン・新規登録・ログアウト時に状態を初期化する(App 直下で保持するため)。 */
    fun reset() {
        searchSeq++
        _state.value = SearchUiState()
    }

    fun updateQueryInput(value: String) {
        _state.update { it.copy(queryInput = value, errorMessage = null) }
    }

    /** sd15-2〜15: 検索前の情報(最近の検索・話題・次の予定)を取得する。 */
    suspend fun loadDiscover() {
        val token = tokenStorage.load()
        if (token.isNullOrBlank()) {
            expireSession()
            return
        }
        _state.update { it.copy(isLoading = true, errorMessage = null, infoMessage = null) }
        runCatching { searchApi.getDiscover(token) }.fold(
            onSuccess = { res ->
                _state.update {
                    it.copy(
                        isLoading = false,
                        recentKeywords = res.recentKeywords,
                        trending = res.trending,
                        nextSchedule = res.nextSchedule,
                        discoverLoadedAtEpochSeconds = nowEpochSeconds(),
                        errorMessage = null,
                    )
                }
            },
            onFailure = { handleFailure(it) },
        )
    }

    /** 検索結果から検索前の画面へ戻る。 */
    suspend fun backToDiscover() {
        // 待っている検索の応答が後から届いても、結果の画面に戻さない
        searchSeq++
        _state.update {
            it.copy(
                activeKeyword = null,
                facilities = emptyList(),
                posts = emptyList(),
                users = emptyList(),
                events = emptyList(),
                errorMessage = null,
                infoMessage = null,
            )
        }
        loadDiscover()
    }

    /** sd15-16〜31: 入力語(または候補・話題タップ)で検索を実行する(人気順・履歴登録あり)。 */
    suspend fun submitSearch(rawKeyword: String = _state.value.queryInput) {
        val normalized = normalizeKeywordClient(rawKeyword)
        if (normalized == null) {
            _state.update { it.copy(errorMessage = "検索キーワードを入力してください") }
            return
        }
        _state.update {
            it.copy(
                queryInput = normalized,
                selectedTab = SearchTab.POPULAR,
                errorMessage = null,
                infoMessage = null,
            )
        }
        executeSearch(normalized, SearchTab.POPULAR, recordHistory = true)
    }

    /** sd15-32〜40: 人気・最新・ユーザー・イベントのタブを切り替えて再検索する。 */
    suspend fun selectTab(tab: SearchTab) {
        val keyword = _state.value.activeKeyword ?: return
        if (_state.value.selectedTab == tab && !_state.value.isLoading) return
        _state.update { it.copy(selectedTab = tab, errorMessage = null, infoMessage = null) }
        executeSearch(keyword, tab, recordHistory = false)
    }

    /** sd15-41〜42: 絞り込み条件を適用して再検索する。 */
    suspend fun applyFilter(filter: PostFilter) {
        _state.update { it.copy(filter = filter) }
        val keyword = _state.value.activeKeyword
        if (keyword != null) {
            executeSearch(keyword, _state.value.selectedTab, recordHistory = false)
        }
    }

    /** sd39: 検索結果内の投稿にいいねを切り替える。 */
    suspend fun toggleLike(postId: Long) {
        val token = tokenStorage.load() ?: return expireSession()
        runCatching { postApi.toggleLike(token, postId) }.fold(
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

    /** sd39: 検索結果内の投稿に共有を切り替える。 */
    suspend fun toggleShare(postId: Long) {
        val token = tokenStorage.load() ?: return expireSession()
        runCatching { postApi.toggleShare(token, postId) }.fold(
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

    /** sd39: 検索結果内のアンケート投稿に投票する。 */
    suspend fun votePoll(postId: Long, sortOrder: Int) {
        val token = tokenStorage.load() ?: return expireSession()
        runCatching { postApi.votePoll(token, postId, sortOrder) }.fold(
            onSuccess = { res ->
                _state.update { s ->
                    s.copy(
                        posts = s.posts.map { p ->
                            if (p.postId == res.postId) p.copy(poll = res.poll) else p
                        },
                        infoMessage = if (res.alreadyVoted) "すでに投票済みです" else null,
                        errorMessage = null,
                    )
                }
            },
            onFailure = { handleFailure(it) },
        )
    }

    /** sd41: 検索結果内の自分の投稿を削除する。 */
    suspend fun deletePost(postId: Long) {
        val token = tokenStorage.load() ?: return expireSession()
        runCatching { postApi.deletePost(token, postId) }.fold(
            onSuccess = {
                _state.update { s ->
                    s.copy(
                        posts = s.posts.filterNot { it.postId == postId },
                        infoMessage = "投稿を削除しました",
                        errorMessage = null,
                    )
                }
            },
            onFailure = { handleFailure(it) },
        )
    }

    fun showInfoMessage(message: String) {
        _state.update { it.copy(infoMessage = message) }
    }

    /** sd15-43〜44: 検索結果のユーザーを押したらユーザープロフィール画面(sd22)へ移る。 */
    fun openUser(userId: Long, onOpenUserProfile: (Long) -> Unit) {
        onOpenUserProfile(userId)
    }

    /** sd15: 検索結果のイベントを押したらイベント詳細画面(sd08)へ移る。 */
    fun openEvent(eventId: Long, onOpenEventDetail: (Long) -> Unit) {
        onOpenEventDetail(eventId)
    }

    /**
     * sd15「次の予定」の「見る」(product-specs/検索.md):
     * イベントならイベント詳細(sd08)を直接開き、ユーザー予定なら開始日(JST)と予定IDをカレンダー画面(sd11)へ渡す。
     */
    fun openNextSchedule(
        item: NextScheduleItem,
        onOpenEventDetail: (eventId: Long) -> Unit,
        onOpenCalendar: (date: JstDate, expandScheduleId: Long?) -> Unit,
    ) {
        if (item.kind == "event") {
            onOpenEventDetail(item.id)
            return
        }
        val date = parseIsoToJstDateTime(item.startsAt)?.date ?: todayJstDate()
        val scheduleId = if (item.kind == "user_schedule") item.id else null
        onOpenCalendar(date, scheduleId)
    }

    private suspend fun executeSearch(
        keyword: String,
        tab: SearchTab,
        recordHistory: Boolean,
    ) {
        val token = tokenStorage.load()
        if (token.isNullOrBlank()) {
            expireSession()
            return
        }
        val filter = _state.value.filter
        val seq = ++searchSeq
        _state.update { it.copy(isLoading = true, errorMessage = null) }
        val result = runCatching {
            searchApi.search(
                token = token,
                query = keyword,
                tab = tab,
                filter = filter,
                recordHistory = recordHistory,
            )
        }
        if (seq != searchSeq) return
        result.fold(
            onSuccess = { res ->
                _state.update {
                    it.copy(
                        isLoading = false,
                        activeKeyword = res.keyword,
                        facilities = res.facilities,
                        posts = res.posts,
                        users = res.users,
                        events = res.events,
                        errorMessage = null,
                    )
                }
            },
            onFailure = { handleFailure(it) },
        )
    }

    private fun handleFailure(err: Throwable) {
        if (err is ApiException && err.statusCode == 401) {
            expireSession()
            return
        }
        _state.update {
            it.copy(isLoading = false, errorMessage = err.message ?: "検索に失敗しました")
        }
    }

    private fun expireSession() {
        tokenStorage.clear()
        _state.update { it.copy(isLoading = false, sessionExpired = true) }
    }

    companion object {
        /** product-specs/検索.md: 前後の半角・全角スペースを取り除いて空なら null。 */
        fun normalizeKeywordClient(raw: String): String? {
            val trimmed = raw.trim { it == ' ' || it == '\u3000' }
            return trimmed.takeIf { it.isNotBlank() }
        }
    }
}
