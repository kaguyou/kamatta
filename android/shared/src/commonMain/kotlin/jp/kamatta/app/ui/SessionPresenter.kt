package jp.kamatta.app.ui

import jp.kamatta.app.data.AccountApi
import jp.kamatta.app.platform.TokenStorage

/** sd01-2〜17: 起動時のログイン状態確認の結果。 */
sealed interface SessionStartResult {
    data class LoggedIn(val userId: Long) : SessionStartResult
    data class RequireLogin(val initialMessage: String? = null) : SessionStartResult
}

/** sd01: 起動時に保存済みトークンで GET /auth/session を確認する。 */
class SessionPresenter(
    private val api: AccountApi,
    private val tokenStorage: TokenStorage,
) {
    suspend fun checkInitialSession(): SessionStartResult {
        val savedToken = tokenStorage.load()
        return runCatching { api.checkSession(savedToken) }
            .fold(
                onSuccess = { res ->
                    when (res.status) {
                        "logged_in" -> SessionStartResult.LoggedIn(res.userId ?: 0L)
                        "suspended" -> {
                            tokenStorage.clear()
                            // sd01-15〜16: 利用停止中であることを表示し、ログイン画面を表示する
                            SessionStartResult.RequireLogin(
                                initialMessage = "このアカウントは利用停止中のためログインできません"
                            )
                        }
                        else -> {
                            // sd01-17: 自動ログイントークンがない場合
                            if (savedToken != null) tokenStorage.clear()
                            SessionStartResult.RequireLogin(initialMessage = null)
                        }
                    }
                },
                onFailure = { e ->
                    SessionStartResult.RequireLogin(
                        initialMessage = "サーバーに接続できませんでした: ${e.message ?: "通信エラー"}"
                    )
                },
            )
    }
}
