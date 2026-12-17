package jp.kamatta.app.ui

import jp.kamatta.app.data.AccountApi
import jp.kamatta.app.data.ApiException
import jp.kamatta.app.data.buildDevIdToken
import jp.kamatta.app.platform.GoogleSignInProvider
import jp.kamatta.app.platform.GoogleSignInResult
import jp.kamatta.app.platform.TokenStorage
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update

data class LoginUiState(
    val isLoading: Boolean = false,
    val message: String? = null,
    val loggedInUserId: Long? = null,
)

/** sd01 ログイン画面の Presenter。 */
class LoginPresenter(
    private val api: AccountApi,
    private val tokenStorage: TokenStorage,
    private val googleSignIn: GoogleSignInProvider,
    initialMessage: String? = null,
) {
    private val _state = MutableStateFlow(LoginUiState(message = initialMessage))
    val state: StateFlow<LoginUiState> = _state.asStateFlow()

    /** sd01-18〜37: Googleでログインボタンを押す()。 */
    suspend fun onGoogleLoginClick(): Boolean {
        _state.update { it.copy(isLoading = true, message = null) }
        return when (val result = googleSignIn.signIn()) {
            is GoogleSignInResult.Success -> loginWithIdToken(result.idToken)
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

    /** デバッグ用ログイン(ADR-0060: `dev:<sub>:<email>` を送る)。リリースビルドでは UI を出さない。 */
    suspend fun onDevLoginClick(sub: String, email: String): Boolean {
        if (sub.isBlank() || email.isBlank() || !email.contains('@')) {
            _state.update { it.copy(message = "sub とメールアドレスを入力してください") }
            return false
        }
        _state.update { it.copy(isLoading = true, message = null) }
        return loginWithIdToken(buildDevIdToken(sub, email))
    }

    private suspend fun loginWithIdToken(idToken: String): Boolean =
        runCatching { api.login(idToken) }.fold(
            onSuccess = { res ->
                when (res.status) {
                    "success" -> {
                        val token = res.token
                        if (token.isNullOrBlank()) {
                            _state.update {
                                it.copy(isLoading = false, message = "トークンの取得に失敗しました")
                            }
                            false
                        } else {
                            tokenStorage.save(token)
                            // sd01-34: タイムライン画面へ遷移する
                            _state.update {
                                it.copy(isLoading = false, message = null, loggedInUserId = res.userId)
                            }
                            true
                        }
                    }
                    // sd01-35: 学校のアカウント以外の場合
                    "not_school_account" -> {
                        _state.update {
                            it.copy(
                                isLoading = false,
                                message = "学校のアカウント(@g.neec.ac.jp)のみ利用できます",
                            )
                        }
                        false
                    }
                    // sd01-36: 登録されていない・削除済みの場合
                    "not_registered" -> {
                        _state.update {
                            it.copy(
                                isLoading = false,
                                message = "アカウントが登録されていません。アカウント新規登録から登録してください",
                            )
                        }
                        false
                    }
                    // sd01-37: 利用停止中の場合
                    "suspended" -> {
                        _state.update {
                            it.copy(
                                isLoading = false,
                                message = "このアカウントは利用停止中のためログインできません",
                            )
                        }
                        false
                    }
                    else -> {
                        _state.update {
                            it.copy(isLoading = false, message = "ログインに失敗しました(${res.status})")
                        }
                        false
                    }
                }
            },
            onFailure = { e ->
                val msg = when (e) {
                    is ApiException -> if (e.statusCode == 401) {
                        "Google 認証の確認に失敗しました。もう一度お試しください"
                    } else {
                        e.message
                    }
                    else -> "通信エラーが発生しました: ${e.message ?: "不明なエラー"}"
                }
                _state.update { it.copy(isLoading = false, message = msg) }
                false
            },
        )
}
