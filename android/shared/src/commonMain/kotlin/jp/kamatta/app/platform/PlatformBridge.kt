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

/** 端末から選択した写真・動画 1 件(sd04)。 */
data class PickedMedia(
    val bytes: ByteArray,
    val contentType: String,
    val fileName: String,
    val isVideo: Boolean,
) {
    override fun equals(other: Any?): Boolean {
        if (this === other) return true
        if (other !is PickedMedia) return false
        return bytes.contentEquals(other.bytes) &&
            contentType == other.contentType &&
            fileName == other.fileName &&
            isVideo == other.isVideo
    }

    override fun hashCode(): Int {
        var result = bytes.contentHashCode()
        result = 31 * result + contentType.hashCode()
        result = 31 * result + fileName.hashCode()
        result = 31 * result + isVideo.hashCode()
        return result
    }
}

/** OS 別の写真・動画選択結果。 */
sealed interface MediaPickResult {
    data class Success(val items: List<PickedMedia>) : MediaPickResult
    data object Cancelled : MediaPickResult
    data class Error(val message: String) : MediaPickResult
}

/** OS 別の写真・動画ピッカー(Android: Photo Picker、iOS: 未対応スタブ)。 */
interface MediaPicker {
    suspend fun pickPhotos(maxCount: Int): MediaPickResult
    suspend fun pickVideo(): MediaPickResult
}

expect fun createMediaPicker(context: PlatformContext): MediaPicker
