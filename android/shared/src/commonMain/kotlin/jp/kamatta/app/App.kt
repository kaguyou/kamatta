package jp.kamatta.app

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import jp.kamatta.app.data.HealthApi

/** Android / iOS で共有する最初の 1 画面: API の生存確認を表示する。ログイン画面(sd01)はここを置き換える。 */
@Composable
fun App(apiBaseUrl: String) {
    val api = remember(apiBaseUrl) { HealthApi(apiBaseUrl) }
    MaterialTheme {
        Surface(modifier = Modifier.fillMaxSize()) {
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .safeDrawingPadding()
                    .padding(16.dp)
            ) {
                HealthScreen(api)
            }
        }
    }
}

@Composable
fun HealthScreen(api: HealthApi) {
    var text by remember { mutableStateOf("接続中...") }
    LaunchedEffect(api) {
        text = runCatching { api.fetch() }
            .fold({ "API: ${it.service} (${it.status})" }, { "API に接続できない: ${it.message}" })
    }
    Text(text)
}
