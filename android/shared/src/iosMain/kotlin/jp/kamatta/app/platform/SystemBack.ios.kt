package jp.kamatta.app.platform

import androidx.compose.runtime.Composable

/** iOS には OS の戻るボタンが無い。画面の戻るボタンだけで戻る。 */
@Composable
actual fun SystemBackHandler(enabled: Boolean, onBack: () -> Unit) {
    // 何もしない
}
