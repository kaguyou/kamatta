package jp.kamatta.app.ui

import jp.kamatta.app.data.ApiException
import jp.kamatta.app.data.EventApi
import jp.kamatta.app.data.EventListItemDto
import jp.kamatta.app.data.EventSortOption
import jp.kamatta.app.data.PostFilter
import jp.kamatta.app.platform.TokenStorage
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update

data class EventListUiState(
    val sort: EventSortOption = EventSortOption.SOONEST,
    val participatingOnly: Boolean = false,
    val filter: PostFilter = PostFilter(),
    val events: List<EventListItemDto> = emptyList(),
    val isLoading: Boolean = true,
    val errorMessage: String? = null,
    val infoMessage: String? = null,
    val sessionExpired: Boolean = false,
) {
    /** sd07-28: 参加中を選んでいて 1 件も無いとき。 */
    val showNoParticipatingMessage: Boolean
        get() = participatingOnly && !isLoading && events.isEmpty() && errorMessage == null
}

/** sd07 イベント一覧画面・sd40 イベントの削除(一覧の … から)の Presenter。 */
class EventListPresenter(
    private val api: EventApi,
    private val tokenStorage: TokenStorage,
) {
    private val _state = MutableStateFlow(EventListUiState())
    val state: StateFlow<EventListUiState> = _state.asStateFlow()

    /** ログイン・新規登録・ログアウトのときに初期状態へ戻す(App 直下で持つため。android/AGENTS.md「過去の失敗」)。 */
    fun reset() {
        _state.value = EventListUiState()
    }

    /** sd07-1〜9・19〜28: 現在の並び順・参加中・絞り込み条件で一覧を取得する。 */
    suspend fun load() {
        val token = tokenStorage.load()
        if (token.isNullOrBlank()) {
            expireSession()
            return
        }
        val current = _state.value
        _state.update { it.copy(isLoading = true, errorMessage = null) }
        runCatching {
            api.listEvents(
                token = token,
                sort = current.sort,
                participatingOnly = current.participatingOnly,
                filter = current.filter,
            )
        }.fold(
            onSuccess = { res ->
                _state.update { it.copy(isLoading = false, events = res.events, errorMessage = null) }
            },
            onFailure = { handleFailure(it) },
        )
    }

    /** sd07-10〜18: 開催が近い順・人気順を選ぶ。 */
    suspend fun selectSort(sort: EventSortOption) {
        if (_state.value.sort == sort) return
        _state.update { it.copy(sort = sort, infoMessage = null) }
        load()
    }

    /** sd07-19〜28: 参加中を押す(もう一度押すと全体に戻す)。 */
    suspend fun toggleParticipating() {
        _state.update { it.copy(participatingOnly = !it.participatingOnly, infoMessage = null) }
        load()
    }

    /** sd07-29〜30 の戻り: 絞り込み画面で選んだ条件を当てる。 */
    suspend fun applyFilter(filter: PostFilter) {
        _state.update { it.copy(filter = filter, infoMessage = null) }
        load()
    }

    /** sd07-31〜39: 絞り込みの×を押す。 */
    suspend fun clearFilter() {
        _state.update { it.copy(filter = PostFilter(), infoMessage = null) }
        load()
    }

    /** sd07-40〜56: いいねを切り替える。 */
    suspend fun toggleLike(eventId: Long) {
        val token = tokenStorage.load() ?: return expireSession()
        runCatching { api.toggleLike(token, eventId) }.fold(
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
            onFailure = { handleActionFailure(eventId, it) },
        )
    }

    /** sd07-57〜73: 共有を切り替える。 */
    suspend fun toggleShare(eventId: Long) {
        val token = tokenStorage.load() ?: return expireSession()
        runCatching { api.toggleShare(token, eventId) }.fold(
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
            onFailure = { handleActionFailure(eventId, it) },
        )
    }

    /** sd40-1〜40(一覧・学内マップの … から削除): 成功したら一覧から消して true。 */
    suspend fun deleteEvent(eventId: Long): Boolean {
        val token = tokenStorage.load()
        if (token.isNullOrBlank()) {
            expireSession()
            return false
        }
        return runCatching { api.deleteEvent(token, eventId) }.fold(
            onSuccess = {
                // sd40-39: 画面からイベントを消し、削除したことを表示する
                _state.update { s ->
                    s.copy(
                        events = s.events.filterNot { it.eventId == eventId },
                        infoMessage = "イベントを削除しました",
                        errorMessage = null,
                    )
                }
                true
            },
            onFailure = { e ->
                if (e is ApiException && e.statusCode == 401) {
                    expireSession()
                } else {
                    // sd40-40: 削除できないことを表示する
                    _state.update { it.copy(errorMessage = "イベントを削除できませんでした: ${e.message ?: "通信エラー"}") }
                }
                false
            },
        )
    }

    fun dismissInfo() {
        _state.update { it.copy(infoMessage = null) }
    }

    private fun expireSession() {
        tokenStorage.clear()
        _state.update { it.copy(isLoading = false, sessionExpired = true) }
    }

    /** 範囲外・削除済み(404)なら一覧から外す。それ以外は通信エラーを出す。 */
    private fun handleActionFailure(eventId: Long, e: Throwable) {
        if (e is ApiException && e.statusCode == 404) {
            _state.update { s ->
                s.copy(
                    events = s.events.filterNot { it.eventId == eventId },
                    infoMessage = "このイベントは見つかりませんでした",
                )
            }
        } else {
            handleFailure(e)
        }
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
