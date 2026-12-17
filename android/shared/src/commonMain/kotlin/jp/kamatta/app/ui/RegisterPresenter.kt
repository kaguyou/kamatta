package jp.kamatta.app.ui

import jp.kamatta.app.data.AccountApi
import jp.kamatta.app.data.ApiException
import jp.kamatta.app.data.RegisterResponse
import jp.kamatta.app.data.buildDevIdToken
import jp.kamatta.app.platform.GoogleSignInProvider
import jp.kamatta.app.platform.GoogleSignInResult
import jp.kamatta.app.platform.TokenStorage
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update

/** sd02-31: 削除後 30 日以内のアカウントが見つかったときの選択待ち状態。 */
data class PendingRestoreChoice(
    val idToken: String,
    val deletedAt: String?,
    val restoreDeadline: String?,
)

data class RegisterUiState(
    val isLoading: Boolean = false,
    val message: String? = null,
    val pendingRestoreChoice: PendingRestoreChoice? = null,
    val registeredUserId: Long? = null,
)

/** sd02 アカウント新規登録画面の Presenter。 */
class RegisterPresenter(
    private val api: AccountApi,
    private val tokenStorage: TokenStorage,
    private val googleSignIn: GoogleSignInProvider,
) {
    private val _state = MutableStateFlow(RegisterUiState())
    val state: StateFlow<RegisterUiState> = _state.asStateFlow()

    /** sd02-3〜30: Googleで登録ボタンを押す()。 */
    suspend fun onGoogleRegisterClick(): Boolean {
        _state.update { it.copy(isLoading = true, message = null) }
        return when (val result = googleSignIn.signIn()) {
            is GoogleSignInResult.Success -> checkAndProceed(result.idToken)
            GoogleSignInResult.Cancelled -> {
                _state.update { it.copy(isLoading = false) }
                false
            }
            is GoogleSignInResult.Error -> {
                _state.update { it.copy(isLoading = false, message = result.message) }
                false
            }
        }
    }

    /** デバッグ用新規登録(ADR-0060)。リリースビルドでは UI を出さない。 */
    suspend fun onDevRegisterClick(sub: String, email: String): Boolean {
        if (sub.isBlank() || email.isBlank() || !email.contains('@')) {
            _state.update { it.copy(message = "sub とメールアドレスを入力してください") }
            return false
        }
        _state.update { it.copy(isLoading = true, message = null) }
        return checkAndProceed(buildDevIdToken(sub, email))
    }

    /** sd02-32〜94: 削除後 30 日以内の選択(復活する / 新しく登録する)。 */
    suspend fun onChooseRestoreOrNew(restore: Boolean): Boolean {
        val pending = _state.value.pendingRestoreChoice ?: return false
        val choice = if (restore) "restore" else "new_account"
        _state.update { it.copy(isLoading = true, message = null) }
        return runCatching { api.registerWithChoice(pending.idToken, choice) }.fold(
            onSuccess = { res -> handleRegisterOutcome(res, pending.idToken) },
            onFailure = { e -> handleError(e) },
        )
    }

    fun dismissRestoreChoice() {
        _state.update { it.copy(pendingRestoreChoice = null) }
    }

    private suspend fun checkAndProceed(idToken: String): Boolean =
        runCatching { api.checkRegistration(idToken) }.fold(
            onSuccess = { check ->
                when (check.status) {
                    // sd02-14: 未登録・削除後 30 日超はそのままアカウントを登録する
                    "unregistered", "deleted_over_30_days" -> {
                        runCatching { api.register(idToken) }.fold(
                            onSuccess = { res -> handleRegisterOutcome(res, idToken) },
                            onFailure = { e -> handleError(e) },
                        )
                    }
                    // sd02-31: 削除後 30 日以内の場合は選択ダイアログを表示する
                    "deleted_within_30_days" -> {
                        _state.update {
                            it.copy(
                                isLoading = false,
                                pendingRestoreChoice = PendingRestoreChoice(
                                    idToken = idToken,
                                    deletedAt = check.deletedAt,
                                    restoreDeadline = check.restoreDeadline,
                                ),
                            )
                        }
                        false
                    }
                    // sd02-95: 利用中の場合
                    "already_registered" -> {
                        _state.update {
                            it.copy(
                                isLoading = false,
                                message = "このアカウントはすでに登録済みです。ログイン画面からログインしてください",
                            )
                        }
                        false
                    }
                    // sd02-96: 利用停止中の場合
                    "suspended" -> {
                        _state.update {
                            it.copy(
                                isLoading = false,
                                message = "利用停止中のため新規登録できません",
                            )
                        }
                        false
                    }
                    // sd02-97: 学校のアカウント以外の場合
                    "not_school_account" -> {
                        _state.update {
                            it.copy(
                                isLoading = false,
                                message = "学校のアカウント(@g.neec.ac.jp)のみ登録できます",
                            )
                        }
                        false
                    }
                    else -> {
                        _state.update {
                            it.copy(isLoading = false, message = "登録確認に失敗しました(${check.status})")
                        }
                        false
                    }
                }
            },
            onFailure = { e -> handleError(e) },
        )

    private fun handleRegisterOutcome(res: RegisterResponse, idToken: String): Boolean =
        when (res.status) {
            "success" -> {
                val token = res.token
                if (token.isNullOrBlank()) {
                    _state.update { it.copy(isLoading = false, message = "トークンの取得に失敗しました") }
                    false
                } else {
                    tokenStorage.save(token)
                    _state.update {
                        it.copy(
                            isLoading = false,
                            message = null,
                            pendingRestoreChoice = null,
                            registeredUserId = res.userId,
                        )
                    }
                    true
                }
            }
            "deleted_within_30_days" -> {
                _state.update {
                    it.copy(
                        isLoading = false,
                        pendingRestoreChoice = PendingRestoreChoice(
                            idToken = idToken,
                            deletedAt = res.deletedAt,
                            restoreDeadline = res.restoreDeadline,
                        ),
                    )
                }
                false
            }
            "already_registered" -> {
                _state.update {
                    it.copy(
                        isLoading = false,
                        pendingRestoreChoice = null,
                        message = "このアカウントはすでに登録済みです。ログイン画面からログインしてください",
                    )
                }
                false
            }
            "suspended" -> {
                _state.update {
                    it.copy(
                        isLoading = false,
                        pendingRestoreChoice = null,
                        message = "利用停止中のため新規登録できません",
                    )
                }
                false
            }
            "not_school_account" -> {
                _state.update {
                    it.copy(
                        isLoading = false,
                        pendingRestoreChoice = null,
                        message = "学校のアカウント(@g.neec.ac.jp)のみ登録できます",
                    )
                }
                false
            }
            else -> {
                _state.update {
                    it.copy(isLoading = false, message = "登録に失敗しました(${res.status})")
                }
                false
            }
        }

    private fun handleError(e: Throwable): Boolean {
        val msg = when (e) {
            is ApiException -> if (e.statusCode == 401) {
                "Google 認証の確認に失敗しました。もう一度お試しください"
            } else {
                e.message
            }
            else -> "通信エラーが発生しました: ${e.message ?: "不明なエラー"}"
        }
        _state.update { it.copy(isLoading = false, message = msg) }
        return false
    }
}
