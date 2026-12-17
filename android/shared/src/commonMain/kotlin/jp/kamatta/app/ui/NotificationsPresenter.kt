package jp.kamatta.app.ui

import jp.kamatta.app.data.ApiException
import jp.kamatta.app.data.NotificationItem
import jp.kamatta.app.data.SocialApi
import jp.kamatta.app.platform.TokenStorage
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update

enum class NotificationTab(val apiValue: String, val label: String) {
    ALL("all", "すべて"),
    POSTS("posts", "投稿"),
    EVENTS("events", "イベント"),
}

data class NotificationsUiState(
    val selectedTab: NotificationTab = NotificationTab.ALL,
    val notifications: List<NotificationItem> = emptyList(),
    val markedReadCount: Long = 0,
    val isLoading: Boolean = true,
    val infoMessage: String? = null,
    val errorMessage: String? = null,
    val sessionExpired: Boolean = false,
)

/** sd16 通知画面の Presenter。 */
class NotificationsPresenter(
    private val socialApi: SocialApi,
    private val tokenStorage: TokenStorage,
) {
    private val _state = MutableStateFlow(NotificationsUiState())
    val state: StateFlow<NotificationsUiState> = _state.asStateFlow()

    fun reset() {
        _state.value = NotificationsUiState()
    }

    /** sd16-1〜10: 自分宛ての通知一覧を取得し既読化する。 */
    suspend fun load() {
        val token = tokenStorage.load()
        if (token.isNullOrBlank()) {
            expireSession()
            return
        }
        _state.update { it.copy(isLoading = true, errorMessage = null, infoMessage = null) }
        val filter = _state.value.selectedTab.apiValue
        runCatching { socialApi.getNotifications(token, filter) }.fold(
            onSuccess = { res ->
                _state.update {
                    it.copy(
                        isLoading = false,
                        notifications = res.notifications,
                        markedReadCount = res.markedReadCount,
                        errorMessage = null,
                    )
                }
            },
            onFailure = { handleFailure(it) },
        )
    }

    suspend fun selectTab(tab: NotificationTab) {
        if (_state.value.selectedTab == tab) return
        _state.update { it.copy(selectedTab = tab) }
        load()
    }

    /** sd16-11〜16: 通知を押したときの行き先コールバックを呼ぶ。 */
    fun openNotification(
        item: NotificationItem,
        onOpenPostDetail: (Long) -> Unit,
        onOpenUserProfile: (Long) -> Unit,
        onOpenEventDetail: (Long) -> Unit,
    ) {
        when (val dest = notificationDestination(item)) {
            is NotificationDestination.PostDetail -> onOpenPostDetail(dest.postId)
            is NotificationDestination.UserProfile -> onOpenUserProfile(dest.userId)
            is NotificationDestination.EventDetail -> onOpenEventDetail(dest.eventId)
            NotificationDestination.None -> Unit
        }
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
