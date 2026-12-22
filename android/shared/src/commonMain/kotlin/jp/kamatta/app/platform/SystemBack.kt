package jp.kamatta.app.platform

import androidx.compose.runtime.Composable

/**
 * 端末の戻る操作(Android の戻るボタン・戻るジェスチャー)を受ける。
 * [enabled] の間だけ [onBack] を呼び、アプリ(Activity)を閉じさせない。
 * iOS には OS の戻るボタンが無いので何もしない。
 */
@Composable
expect fun SystemBackHandler(enabled: Boolean = true, onBack: () -> Unit)
