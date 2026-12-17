package jp.kamatta.app.ui

import jp.kamatta.app.data.AccountApi
import jp.kamatta.app.data.ApiException
import jp.kamatta.app.data.NotificationKind
import jp.kamatta.app.data.UserSettingsResponse
import jp.kamatta.app.platform.TokenStorage
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update

data class SettingsUiState(
    val isLoading: Boolean = true,
    val isSubmitting: Boolean = false,
    val settings: UserSettingsResponse? = null,
    val errorMessage: String? = null,
    val sessionExpired: Boolean = false,
) {
    fun isKindEnabled(kind: NotificationKind): Boolean =
        settings?.disabledNotificationKinds?.contains(kind.code) != true

    /** 所属欄の表示文字列(学生: カレッジ・学科・学年、教職員: 教職員)。 */
    fun affiliationLabel(): String? {
        val s = settings ?: return null
        if (s.userType == "staff") return "教職員"
        val dept = listOfNotNull(s.college, s.departmentName).joinToString("・")
        val grade = s.grade?.let { "${it}年" }
        val combined = listOfNotNull(dept.takeIf { it.isNotEmpty() }, grade).joinToString(" ")
        return combined.takeIf { it.isNotEmpty() }
    }
}

/** sd23 設定画面の Presenter。 */
class SettingsPresenter(
    private val api: AccountApi,
    private val tokenStorage: TokenStorage,
) {
    private val _state = MutableStateFlow(SettingsUiState())
    val state: StateFlow<SettingsUiState> = _state.asStateFlow()

    /** sd23-2〜18: 設定を取得する()。 */
    suspend fun load() {
        val token = tokenStorage.load()
        if (token.isNullOrBlank()) {
            _state.update { it.copy(isLoading = false, sessionExpired = true) }
            return
        }
        _state.update { it.copy(isLoading = true, errorMessage = null) }
        runCatching { api.getSettings(token) }.fold(
            onSuccess = { res ->
                _state.update { it.copy(isLoading = false, settings = res, errorMessage = null) }
            },
            onFailure = { e -> handleFailure(e) },
        )
    }

    /** sd23-19〜24: 全体の通知スイッチを切り替える()。 */
    suspend fun toggleGlobalNotifications(notifyOn: Boolean) {
        val token = tokenStorage.load() ?: return expireSession()
        val previous = _state.value.settings ?: return
        _state.update {
            it.copy(settings = previous.copy(notifyOn = notifyOn), errorMessage = null)
        }
        runCatching { api.updateGlobalNotifications(token, notifyOn) }.fold(
            onSuccess = { res ->
                _state.update { s ->
                    s.copy(settings = s.settings?.copy(notifyOn = res.notifyOn))
                }
            },
            onFailure = { e ->
                _state.update { it.copy(settings = previous) }
                handleFailure(e)
            },
        )
    }

    /** sd23-25〜32: 通知の種類のスイッチを切り替える(種別)。 */
    suspend fun toggleNotificationKind(kind: NotificationKind, enabled: Boolean) {
        val token = tokenStorage.load() ?: return expireSession()
        val previous = _state.value.settings ?: return
        if (!previous.notifyOn) return

        val optimisticDisabled = if (enabled) {
            previous.disabledNotificationKinds.filterNot { it == kind.code }
        } else {
            (previous.disabledNotificationKinds + kind.code).distinct().sorted()
        }
        _state.update {
            it.copy(
                settings = previous.copy(disabledNotificationKinds = optimisticDisabled),
                errorMessage = null,
            )
        }
        runCatching { api.updateNotificationKind(token, kind.code, enabled) }.fold(
            onSuccess = {},
            onFailure = { e ->
                _state.update { it.copy(settings = previous) }
                handleFailure(e)
            },
        )
    }

    /** sd23-37〜44: ログアウトする()。成功時はローカルのトークンも消して true を返す。 */
    suspend fun confirmLogout(): Boolean {
        val token = tokenStorage.load()
        if (token.isNullOrBlank()) {
            expireSession()
            return true
        }
        _state.update { it.copy(isSubmitting = true, errorMessage = null) }
        return runCatching { api.logout(token) }.fold(
            onSuccess = {
                tokenStorage.clear()
                _state.update { it.copy(isSubmitting = false) }
                true
            },
            onFailure = { e ->
                if (e is ApiException && e.statusCode == 401) {
                    tokenStorage.clear()
                    _state.update { it.copy(isSubmitting = false, sessionExpired = true) }
                    true
                } else {
                    _state.update {
                        it.copy(
                            isSubmitting = false,
                            errorMessage = "ログアウトに失敗しました: ${e.message ?: "通信エラー"}",
                        )
                    }
                    false
                }
            },
        )
    }

    /** sd23-49〜111: アカウントを削除する()。成功時はローカルのトークンも消して true を返す。 */
    suspend fun confirmDeleteAccount(): Boolean {
        val token = tokenStorage.load()
        if (token.isNullOrBlank()) {
            expireSession()
            return true
        }
        _state.update { it.copy(isSubmitting = true, errorMessage = null) }
        return runCatching { api.deleteAccount(token) }.fold(
            onSuccess = {
                tokenStorage.clear()
                _state.update { it.copy(isSubmitting = false) }
                true
            },
            onFailure = { e ->
                if (e is ApiException && e.statusCode == 401) {
                    tokenStorage.clear()
                    _state.update { it.copy(isSubmitting = false, sessionExpired = true) }
                    true
                } else {
                    _state.update {
                        it.copy(
                            isSubmitting = false,
                            errorMessage = "アカウント削除に失敗しました: ${e.message ?: "通信エラー"}",
                        )
                    }
                    false
                }
            },
        )
    }

    private fun expireSession() {
        tokenStorage.clear()
        _state.update { it.copy(isLoading = false, isSubmitting = false, sessionExpired = true) }
    }

    private fun handleFailure(e: Throwable) {
        if (e is ApiException && e.statusCode == 401) {
            expireSession()
        } else {
            _state.update {
                it.copy(
                    isLoading = false,
                    isSubmitting = false,
                    errorMessage = "通信エラーが発生しました: ${e.message ?: "不明なエラー"}",
                )
            }
        }
    }
}
