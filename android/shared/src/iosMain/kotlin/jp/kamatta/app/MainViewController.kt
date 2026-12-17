package jp.kamatta.app

import androidx.compose.ui.window.ComposeUIViewController
import jp.kamatta.app.platform.PlatformContext
import platform.Foundation.NSBundle

private const val DEFAULT_API_BASE_URL = "http://localhost:8080"

/**
 * iOS の起点。SwiftUI の ContentView から呼ぶ。
 * API ベース URL は Info.plist の `KamattaApiUrl` から読む(未設定時は http://localhost:8080)。
 */
fun MainViewController(isDebug: Boolean = false) = ComposeUIViewController {
    val apiBaseUrl = (NSBundle.mainBundle.objectForInfoDictionaryKey("KamattaApiUrl") as? String)
        ?.trim()
        ?.takeIf { it.isNotEmpty() }
        ?: DEFAULT_API_BASE_URL
    App(
        apiBaseUrl = apiBaseUrl,
        platformContext = PlatformContext(),
        isDebug = isDebug,
    )
}
