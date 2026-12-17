package jp.kamatta.app

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent

/** Android の起点。共有モジュール(shared)の App() を表示する。 */
class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContent {
            App(apiBaseUrl = BuildConfig.API_BASE_URL)
        }
    }
}
