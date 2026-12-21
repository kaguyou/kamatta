package jp.kamatta.app.platform

import android.app.Activity
import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Matrix
import android.media.ExifInterface
import android.media.MediaMetadataRetriever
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
import java.io.ByteArrayOutputStream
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
                // 大きすぎる動画は、全体をメモリに読む前に断る(大きさが分からなければ読んでから見る)
                if (isVideo && (resolveFileSize(context, uri) ?: 0L) > MediaLimits.MAX_VIDEO_BYTES) {
                    return@runCatching MediaPickResult.Error(MediaLimits.videoTooLarge(name))
                }
                // 動画の長さも、全体を読み込む前に見る
                val millis = if (isVideo) videoDurationMillis(context, uri) else null
                if (isVideo && millis != null && millis > MediaLimits.MAX_VIDEO_MILLIS) {
                    return@runCatching MediaPickResult.Error(MediaLimits.videoTooLong(name))
                }
                val bytes = resolver.openInputStream(uri)?.use { it.readBytes() }
                    ?: error("ファイルを読み込めませんでした")
                val picked = if (isVideo) {
                    PickedMedia(bytes = bytes, contentType = mime, fileName = name, isVideo = true)
                } else {
                    // 写真は縮小して JPEG にしてから送る(HEIC など backend が受け付けない形式も JPEG になる)
                    PickedMedia(
                        bytes = shrinkPhoto(bytes),
                        contentType = "image/jpeg",
                        fileName = name.substringBeforeLast('.') + ".jpg",
                        isVideo = false,
                    )
                }
                MediaLimits.violation(picked, millis)?.let { return@runCatching MediaPickResult.Error(it) }
                picked
            }
            MediaPickResult.Success(items)
        }.getOrElse { e ->
            MediaPickResult.Error("ファイルの読み込みに失敗しました: ${e.message ?: "不明なエラー"}")
        }
    }

    /**
     * 写真を長い辺 [MediaLimits.PHOTO_SHRINK_LONG_SIDE_PX] 以下に縮め、JPEG にする。
     * 縦に撮った写真が横向きにならないよう、Exif の向き(回転と反転)を画素に反映してから保存する(JPEG にすると Exif は消える)。
     * JPEG には透過が無いので、透明な所は白で塗る(GIF アニメは 1 コマ目の静止画になる)。
     * 2 MB を超えるときは画質を下げて作り直す。
     */
    private fun shrinkPhoto(original: ByteArray): ByteArray {
        val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeByteArray(original, 0, original.size, bounds)
        if (bounds.outWidth <= 0 || bounds.outHeight <= 0) error("写真を読み込めませんでした")
        // 大きい写真をそのまま読むとメモリが足りなくなるので、先に 2 の累乗で間引いて読む
        var sample = 1
        while (maxOf(bounds.outWidth, bounds.outHeight) / (sample * 2) >= MediaLimits.PHOTO_SHRINK_LONG_SIDE_PX) {
            sample *= 2
        }
        val decoded = BitmapFactory.decodeByteArray(
            original, 0, original.size,
            BitmapFactory.Options().apply { inSampleSize = sample },
        ) ?: error("写真を読み込めませんでした")
        val (w, h) = MediaLimits.scaledSize(decoded.width, decoded.height)
        val matrix = Matrix().apply {
            postScale(w.toFloat() / decoded.width, h.toFloat() / decoded.height)
            postConcat(exifTransform(original))
        }
        val transformed = Bitmap.createBitmap(decoded, 0, 0, decoded.width, decoded.height, matrix, true)
        val bitmap = if (transformed.hasAlpha()) {
            Bitmap.createBitmap(transformed.width, transformed.height, Bitmap.Config.ARGB_8888).also {
                Canvas(it).apply {
                    drawColor(Color.WHITE)
                    drawBitmap(transformed, 0f, 0f, null)
                }
            }
        } else {
            transformed
        }
        var quality = MediaLimits.PHOTO_JPEG_QUALITY
        while (true) {
            val out = ByteArrayOutputStream()
            bitmap.compress(Bitmap.CompressFormat.JPEG, quality, out)
            val bytes = out.toByteArray()
            if (bytes.size <= MediaLimits.MAX_PHOTO_BYTES || quality <= 40) return bytes
            quality -= 15
        }
    }

    /** Exif の向き 8 通り(回転 4 つと、反転を含む 4 つ)を、画素に当てる変換にする */
    private fun exifTransform(bytes: ByteArray): Matrix {
        val orientation = runCatching {
            ExifInterface(bytes.inputStream())
                .getAttributeInt(ExifInterface.TAG_ORIENTATION, ExifInterface.ORIENTATION_NORMAL)
        }.getOrDefault(ExifInterface.ORIENTATION_NORMAL)
        return Matrix().apply {
            when (orientation) {
                ExifInterface.ORIENTATION_FLIP_HORIZONTAL -> postScale(-1f, 1f)
                ExifInterface.ORIENTATION_ROTATE_180 -> postRotate(180f)
                ExifInterface.ORIENTATION_FLIP_VERTICAL -> postScale(1f, -1f)
                ExifInterface.ORIENTATION_TRANSPOSE -> {
                    postRotate(90f)
                    postScale(-1f, 1f)
                }
                ExifInterface.ORIENTATION_ROTATE_90 -> postRotate(90f)
                ExifInterface.ORIENTATION_TRANSVERSE -> {
                    postRotate(-90f)
                    postScale(-1f, 1f)
                }
                ExifInterface.ORIENTATION_ROTATE_270 -> postRotate(270f)
            }
        }
    }

    /** ファイルの大きさ(バイト)。分からなければ null */
    private fun resolveFileSize(context: Context, uri: Uri): Long? =
        context.contentResolver.query(uri, arrayOf(OpenableColumns.SIZE), null, null, null)
            ?.use { cursor ->
                if (cursor.moveToFirst() && !cursor.isNull(0)) cursor.getLong(0) else null
            }

    /** 動画の長さ(ミリ秒)。読めなければ null(大きさだけで判断する) */
    private fun videoDurationMillis(context: Context, uri: Uri): Long? =
        runCatching {
            val retriever = MediaMetadataRetriever()
            try {
                retriever.setDataSource(context, uri)
                retriever.extractMetadata(MediaMetadataRetriever.METADATA_KEY_DURATION)?.toLongOrNull()
            } finally {
                retriever.release()
            }
        }.getOrNull()

    private fun resolveFileName(context: Context, uri: Uri): String? =
        context.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)
            ?.use { cursor ->
                if (cursor.moveToFirst()) cursor.getString(0) else null
            }

    companion object {
        private val requestSeq = AtomicInteger(0)
    }
}
