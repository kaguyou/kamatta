package jp.kamatta.app

import androidx.compose.ui.window.ComposeUIViewController

/** iOS の起点。SwiftUI の ContentView から呼ぶ。 */
fun MainViewController() = ComposeUIViewController {
    App(apiBaseUrl = "http://localhost:8080")
}
