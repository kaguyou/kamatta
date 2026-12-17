package jp.kamatta.app.platform

/**
 * OS 固有のコンテキスト。
 * Android では Activity と Google クライアント ID を保持し、iOS では空のマーカーとして扱う。
 */
expect class PlatformContext

/** 自動ログイントークンの安全な保存先(Android: Keystore 暗号化、iOS: Keychain)。 */
interface TokenStorage {
    fun load(): String?
    fun save(token: String)
    fun clear()
}

expect fun createTokenStorage(context: PlatformContext): TokenStorage

/** Google サインインの結果。 */
sealed interface GoogleSignInResult {
    data class Success(val idToken: String) : GoogleSignInResult
    data object Cancelled : GoogleSignInResult
    data class Error(val message: String) : GoogleSignInResult
}

/** OS 別の Google サインイン入口(Android: Credential Manager、iOS: 未対応スタブ)。 */
interface GoogleSignInProvider {
    suspend fun signIn(): GoogleSignInResult
}

expect fun createGoogleSignInProvider(context: PlatformContext): GoogleSignInProvider
