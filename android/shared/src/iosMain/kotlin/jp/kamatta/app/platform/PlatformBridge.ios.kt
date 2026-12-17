@file:OptIn(kotlinx.cinterop.ExperimentalForeignApi::class, kotlinx.cinterop.BetaInteropApi::class)

package jp.kamatta.app.platform

import kotlinx.cinterop.alloc
import kotlinx.cinterop.memScoped
import kotlinx.cinterop.ptr
import kotlinx.cinterop.value
import platform.CoreFoundation.CFDictionaryAddValue
import platform.CoreFoundation.CFDictionaryCreateMutable
import platform.CoreFoundation.CFRelease
import platform.CoreFoundation.CFTypeRef
import platform.CoreFoundation.CFTypeRefVar
import platform.CoreFoundation.kCFBooleanTrue
import platform.Foundation.CFBridgingRelease
import platform.Foundation.CFBridgingRetain
import platform.Foundation.NSData
import platform.Foundation.NSString
import platform.Foundation.NSUTF8StringEncoding
import platform.Foundation.create
import platform.Foundation.dataUsingEncoding
import platform.Security.SecItemAdd
import platform.Security.SecItemCopyMatching
import platform.Security.SecItemDelete
import platform.Security.errSecSuccess
import platform.Security.kSecAttrAccessible
import platform.Security.kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
import platform.Security.kSecAttrAccount
import platform.Security.kSecAttrService
import platform.Security.kSecClass
import platform.Security.kSecClassGenericPassword
import platform.Security.kSecMatchLimit
import platform.Security.kSecMatchLimitOne
import platform.Security.kSecReturnData
import platform.Security.kSecValueData

actual class PlatformContext

actual fun createTokenStorage(context: PlatformContext): TokenStorage = IosKeychainTokenStorage()

actual fun createGoogleSignInProvider(context: PlatformContext): GoogleSignInProvider =
    IosGoogleSignInProvider()

actual fun createMediaPicker(context: PlatformContext): MediaPicker = IosMediaPicker()

/**
 * iOS Keychain(`platform.Security`)に自動ログイントークンを保存する(ADR-0061)。
 */
private class IosKeychainTokenStorage : TokenStorage {
    override fun load(): String? = memScoped {
        val retained = mutableListOf<CFTypeRef>()
        val query = CFDictionaryCreateMutable(null, 0L, null, null) ?: return@memScoped null
        try {
            CFDictionaryAddValue(query, kSecClass, kSecClassGenericPassword)
            addString(query, kSecAttrService, SERVICE, retained)
            addString(query, kSecAttrAccount, ACCOUNT, retained)
            CFDictionaryAddValue(query, kSecReturnData, kCFBooleanTrue)
            CFDictionaryAddValue(query, kSecMatchLimit, kSecMatchLimitOne)

            val result = alloc<CFTypeRefVar>()
            val status = SecItemCopyMatching(query, result.ptr)
            if (status != errSecSuccess) return@memScoped null
            val data = CFBridgingRelease(result.value) as? NSData ?: return@memScoped null
            NSString.create(data = data, encoding = NSUTF8StringEncoding)?.toString()
        } finally {
            retained.forEach { CFRelease(it) }
            CFRelease(query)
        }
    }

    override fun save(token: String) {
        clear()
        val data = NSString.create(string = token).dataUsingEncoding(NSUTF8StringEncoding) ?: return
        val retained = mutableListOf<CFTypeRef>()
        val query = CFDictionaryCreateMutable(null, 0L, null, null) ?: return
        try {
            CFDictionaryAddValue(query, kSecClass, kSecClassGenericPassword)
            addString(query, kSecAttrService, SERVICE, retained)
            addString(query, kSecAttrAccount, ACCOUNT, retained)
            CFDictionaryAddValue(
                query,
                kSecAttrAccessible,
                kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly,
            )
            CFBridgingRetain(data)?.let {
                retained.add(it)
                CFDictionaryAddValue(query, kSecValueData, it)
            }
            SecItemAdd(query, null)
        } finally {
            retained.forEach { CFRelease(it) }
            CFRelease(query)
        }
    }

    override fun clear() {
        val retained = mutableListOf<CFTypeRef>()
        val query = CFDictionaryCreateMutable(null, 0L, null, null) ?: return
        try {
            CFDictionaryAddValue(query, kSecClass, kSecClassGenericPassword)
            addString(query, kSecAttrService, SERVICE, retained)
            addString(query, kSecAttrAccount, ACCOUNT, retained)
            SecItemDelete(query)
        } finally {
            retained.forEach { CFRelease(it) }
            CFRelease(query)
        }
    }

    private fun addString(
        dict: platform.CoreFoundation.CFMutableDictionaryRef,
        key: platform.CoreFoundation.CFStringRef?,
        value: String,
        retained: MutableList<CFTypeRef>,
    ) {
        val ref = CFBridgingRetain(NSString.create(string = value)) ?: return
        retained.add(ref)
        CFDictionaryAddValue(dict, key, ref)
    }

    companion object {
        private const val SERVICE = "jp.kamatta.app.session"
        private const val ACCOUNT = "auto_login_token"
    }
}

/** iOS の Google サインインは未対応(開発用ログインのみ利用可)。 */
private class IosGoogleSignInProvider : GoogleSignInProvider {
    override suspend fun signIn(): GoogleSignInResult =
        GoogleSignInResult.Error("未対応")
}

/** iOS の写真・動画ピッカーは未対応(スタブ)。 */
private class IosMediaPicker : MediaPicker {
    override suspend fun pickPhotos(maxCount: Int): MediaPickResult =
        MediaPickResult.Error("未対応")

    override suspend fun pickVideo(): MediaPickResult =
        MediaPickResult.Error("未対応")
}
