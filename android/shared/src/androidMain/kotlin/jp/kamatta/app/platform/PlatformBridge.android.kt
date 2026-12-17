package jp.kamatta.app.platform

import android.app.Activity
import android.content.Context
import android.net.Uri
import android.provider.OpenableColumns
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import androidx.activity.ComponentActivity
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.credentials.CredentialManager
import androidx.credentials.CustomCredential
import androidx.credentials.GetCredentialRequest
import androidx.credentials.exceptions.GetCredentialCancellationException
import androidx.credentials.exceptions.GetCredentialException
import com.google.android.libraries.identity.googleid.GetGoogleIdOption
import com.google.android.libraries.identity.googleid.GoogleIdTokenCredential
import com.google.android.libraries.identity.googleid.GoogleIdTokenParsingException
import java.security.KeyStore
import java.util.concurrent.atomic.AtomicInteger
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec
import kotlin.coroutines.resume
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withContext

actual class PlatformContext(
    val activity: Activity,
    val googleClientId: String,
)

actual fun createTokenStorage(context: PlatformContext): TokenStorage =
    AndroidKeystoreTokenStorage(context.activity.applicationContext)

actual fun createGoogleSignInProvider(context: PlatformContext): GoogleSignInProvider =
    AndroidGoogleSignInProvider(context.activity, context.googleClientId)

actual fun createMediaPicker(context: PlatformContext): MediaPicker =
    AndroidMediaPicker(context.activity)

/**
 * Android Keystore(AES-256-GCM)で暗号化して SharedPreferences に自動ログイントークンを保存する(ADR-0061)。
 */
private class AndroidKeystoreTokenStorage(context: Context) : TokenStorage {
    private val prefs = context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)

    override fun load(): String? {
        val raw = prefs.getString(KEY_TOKEN, null) ?: return null
        return runCatching {
            val parts = raw.split(":", limit = 2)
            if (parts.size != 2) return null
            val iv = Base64.decode(parts[0], Base64.NO_WRAP)
            val cipherText = Base64.decode(parts[1], Base64.NO_WRAP)
            val cipher = Cipher.getInstance(TRANSFORMATION)
            cipher.init(Cipher.DECRYPT_MODE, getOrCreateKey(), GCMParameterSpec(GCM_TAG_BITS, iv))
            String(cipher.doFinal(cipherText), Charsets.UTF_8)
        }.getOrElse {
            clear()
            null
        }
    }

    override fun save(token: String) {
        val cipher = Cipher.getInstance(TRANSFORMATION)
        cipher.init(Cipher.ENCRYPT_MODE, getOrCreateKey())
        val iv = Base64.encodeToString(cipher.iv, Base64.NO_WRAP)
        val encrypted = Base64.encodeToString(
            cipher.doFinal(token.toByteArray(Charsets.UTF_8)),
            Base64.NO_WRAP,
        )
        prefs.edit().putString(KEY_TOKEN, "$iv:$encrypted").apply()
    }

    override fun clear() {
        prefs.edit().remove(KEY_TOKEN).apply()
    }

    private fun getOrCreateKey(): SecretKey {
        val keyStore = KeyStore.getInstance(KEYSTORE_PROVIDER).apply { load(null) }
        val existing = keyStore.getKey(KEY_ALIAS, null) as? SecretKey
        if (existing != null) return existing

        val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, KEYSTORE_PROVIDER)
        val spec = KeyGenParameterSpec.Builder(
            KEY_ALIAS,
            KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT,
        )
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .setKeySize(256)
            .build()
        generator.init(spec)
        return generator.generateKey()
    }

    companion object {
        private const val KEYSTORE_PROVIDER = "AndroidKeyStore"
        private const val KEY_ALIAS = "kamatta_auto_login_token_key"
        private const val PREFS_NAME = "kamatta_secure_session"
        private const val KEY_TOKEN = "auto_login_token_enc"
        private const val TRANSFORMATION = "AES/GCM/NoPadding"
        private const val GCM_TAG_BITS = 128
    }
}

/**
 * Credential Manager + Google ID で Google の ID トークンを取得する。
 */
private class AndroidGoogleSignInProvider(
    private val activity: Activity,
    private val serverClientId: String,
) : GoogleSignInProvider {
    override suspend fun signIn(): GoogleSignInResult {
        if (serverClientId.isBlank()) {
            return GoogleSignInResult.Error(
                "Google ログインのクライアント ID が未設定です(-PkamattaGoogleClientId)"
            )
        }
        val option = GetGoogleIdOption.Builder()
            .setFilterByAuthorizedAccounts(false)
            .setServerClientId(serverClientId)
            .build()
        val request = GetCredentialRequest.Builder()
            .addCredentialOption(option)
            .build()
        return try {
            val response = CredentialManager.create(activity).getCredential(
                context = activity,
                request = request,
            )
            val credential = response.credential
            if (credential is CustomCredential &&
                credential.type == GoogleIdTokenCredential.TYPE_GOOGLE_ID_TOKEN_CREDENTIAL
            ) {
                val idToken = GoogleIdTokenCredential.createFrom(credential.data).idToken
                GoogleSignInResult.Success(idToken)
            } else {
                GoogleSignInResult.Error("Google ID トークンを取得できませんでした")
            }
        } catch (_: GetCredentialCancellationException) {
            GoogleSignInResult.Cancelled
        } catch (e: GoogleIdTokenParsingException) {
            GoogleSignInResult.Error("Google ID トークンの読み取りに失敗しました: ${e.message}")
        } catch (e: GetCredentialException) {
            GoogleSignInResult.Error("Google ログインに失敗しました: ${e.message}")
        }
    }
}

/**
 * Android の Photo Picker(`PickVisualMedia` / `PickMultipleVisualMedia`)で写真・動画を選ぶ(sd04)。
 */
private class AndroidMediaPicker(
    private val activity: Activity,
) : MediaPicker {
    override suspend fun pickPhotos(maxCount: Int): MediaPickResult {
        val componentActivity = activity as? ComponentActivity
            ?: return MediaPickResult.Error("写真選択を起動できませんでした")
        val limit = maxCount.coerceIn(1, 4)
        val uris: List<Uri> = if (limit == 1) {
            val single = launchSingle(
                componentActivity,
                ActivityResultContracts.PickVisualMedia.ImageOnly,
            )
            listOfNotNull(single)
        } else {
            launchMultiple(
                componentActivity,
                limit,
                ActivityResultContracts.PickVisualMedia.ImageOnly,
            )
        }
        if (uris.isEmpty()) return MediaPickResult.Cancelled
        return readUris(componentActivity, uris, isVideo = false)
    }

    override suspend fun pickVideo(): MediaPickResult {
        val componentActivity = activity as? ComponentActivity
            ?: return MediaPickResult.Error("動画選択を起動できませんでした")
        val uri = launchSingle(
            componentActivity,
            ActivityResultContracts.PickVisualMedia.VideoOnly,
        ) ?: return MediaPickResult.Cancelled
        return readUris(componentActivity, listOf(uri), isVideo = true)
    }

    private suspend fun launchSingle(
        activity: ComponentActivity,
        mediaType: ActivityResultContracts.PickVisualMedia.VisualMediaType,
    ): Uri? = suspendCancellableCoroutine { cont ->
        val key = "kamatta_pick_single_${requestSeq.incrementAndGet()}"
        var launcher: androidx.activity.result.ActivityResultLauncher<PickVisualMediaRequest>? = null
        launcher = activity.activityResultRegistry.register(
            key,
            ActivityResultContracts.PickVisualMedia(),
        ) { uri ->
            launcher?.unregister()
            if (cont.isActive) cont.resume(uri)
        }
        cont.invokeOnCancellation { launcher.unregister() }
        launcher.launch(PickVisualMediaRequest(mediaType))
    }

    private suspend fun launchMultiple(
        activity: ComponentActivity,
        maxItems: Int,
        mediaType: ActivityResultContracts.PickVisualMedia.VisualMediaType,
    ): List<Uri> = suspendCancellableCoroutine { cont ->
        val key = "kamatta_pick_multi_${requestSeq.incrementAndGet()}"
        var launcher: androidx.activity.result.ActivityResultLauncher<PickVisualMediaRequest>? = null
        launcher = activity.activityResultRegistry.register(
            key,
            ActivityResultContracts.PickMultipleVisualMedia(maxItems),
        ) { uris ->
            launcher?.unregister()
            if (cont.isActive) cont.resume(uris)
        }
        cont.invokeOnCancellation { launcher.unregister() }
        launcher.launch(PickVisualMediaRequest(mediaType))
    }

    private suspend fun readUris(
        context: Context,
        uris: List<Uri>,
        isVideo: Boolean,
    ): MediaPickResult = withContext(Dispatchers.IO) {
        runCatching {
            val resolver = context.contentResolver
            val items = uris.mapIndexed { idx, uri ->
                val mime = resolver.getType(uri) ?: if (isVideo) "video/mp4" else "image/jpeg"
                val name = resolveFileName(context, uri)
                    ?: if (isVideo) "video_${idx + 1}.mp4" else "photo_${idx + 1}.jpg"
                val bytes = resolver.openInputStream(uri)?.use { it.readBytes() }
                    ?: error("ファイルを読み込めませんでした")
                PickedMedia(bytes = bytes, contentType = mime, fileName = name, isVideo = isVideo)
            }
            MediaPickResult.Success(items)
        }.getOrElse { e ->
            MediaPickResult.Error("ファイルの読み込みに失敗しました: ${e.message ?: "不明なエラー"}")
        }
    }

    private fun resolveFileName(context: Context, uri: Uri): String? =
        context.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)
            ?.use { cursor ->
                if (cursor.moveToFirst()) cursor.getString(0) else null
            }

    companion object {
        private val requestSeq = AtomicInteger(0)
    }
}
