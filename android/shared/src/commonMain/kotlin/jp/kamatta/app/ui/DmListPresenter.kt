package jp.kamatta.app.ui

// sd17 DM一覧画面の Presenter。
import jp.kamatta.app.data.ApiException
import jp.kamatta.app.data.DmApi
import jp.kamatta.app.data.DmRoomSummary
import jp.kamatta.app.platform.TokenStorage
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update

data class DmListUiState(
    val rooms: List<DmRoomSummary> = emptyList(),
    val hasUnreadDm: Boolean = false,
    val isLoading: Boolean = true,
    val errorMessage: String? = null,
    val sessionExpired: Boolean = false,
)

/** sd17 DM一覧画面の Presenter。 */
class DmListPresenter(
    private val api: DmApi,
    private val tokenStorage: TokenStorage,
) {
    private val _state = MutableStateFlow(DmListUiState())
    val state: StateFlow<DmListUiState> = _state.asStateFlow()

    /** ログイン・新規登録・ログアウト時に状態を初期化する(App 直下で保持するため)。 */
    fun reset() {
        _state.value = DmListUiState()
    }

    /** sd17-1〜9: DM ルーム一覧と各ルームの未読件数を取得する。 */
    suspend fun load() {
        val token = tokenStorage.load()
        if (token.isNullOrBlank()) {
            expireSession()
            return
        }
        _state.update { it.copy(isLoading = true, errorMessage = null) }
        runCatching { api.listRooms(token) }.fold(
            onSuccess = { res ->
                _state.update {
                    it.copy(
                        isLoading = false,
                        rooms = res.rooms,
                        hasUnreadDm = res.hasUnreadDm,
                        errorMessage = null,
                    )
                }
            },
            onFailure = { err ->
                if (err is ApiException && err.statusCode == 401) {
                    expireSession()
                } else {
                    _state.update {
                        it.copy(
                            isLoading = false,
                            errorMessage = err.message ?: "DM 一覧の取得に失敗しました",
                        )
                    }
                }
            },
        )
    }

    private fun expireSession() {
        tokenStorage.clear()
        _state.update { it.copy(isLoading = false, sessionExpired = true) }
    }
}
