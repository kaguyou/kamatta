package jp.kamatta.app

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import jp.kamatta.app.platform.PlatformContext

/** Android の起点。共有モジュール(shared)の App() を表示する。 */
class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val platformContext = PlatformContext(
            activity = this,
            googleClientId = BuildConfig.GOOGLE_CLIENT_ID,
        )
        setContent {
            App(
                apiBaseUrl = BuildConfig.API_BASE_URL,
                platformContext = platformContext,
                isDebug = BuildConfig.DEBUG,
            )
        }
    }
}
