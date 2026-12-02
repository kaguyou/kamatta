package jp.kamatta.app

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import jp.kamatta.app.data.HealthApi

/** 最初の 1 画面: API の生存確認を表示する。ログイン画面(sd01)はここを置き換える。 */
class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContent {
            MaterialTheme {
                Surface { HealthScreen(HealthApi(BuildConfig.API_BASE_URL)) }
            }
        }
    }
}

@Composable
fun HealthScreen(api: HealthApi) {
    var text by remember { mutableStateOf("接続中...") }
    LaunchedEffect(Unit) {
        text = runCatching { api.fetch() }
            .fold({ "API: ${it.service} (${it.status})" }, { "API に接続できない: ${it.message}" })
    }
    Text(text)
}
