# android — このフォルダの目次

> 親: [../AGENTS.md](../AGENTS.md)。ここにはスマホアプリ(KMP + Compose Multiplatform)固有のことだけ書く。

## 責務
学生が使うスマホアプリ(Kotlin Multiplatform + Compose Multiplatform。ADR-0032・ADR-0057 により移行済み)。
シーケンス図 sd01〜sd23 と共通の sd39〜41 の「○○画面」を `shared/src/commonMain` に実装し、Android と iOS で画面と API 通信を共有する。
業務ルールは持たない。backend の API を呼んで表示する。

## 中身
| ファイル/フォルダ | 役割 |
|---|---|
| `shared/src/commonMain/kotlin/jp/kamatta/app/App.kt` | 共有 UI の起点。今は API 生存確認を表示するだけ(ログイン画面 sd01 で置き換える) |
| `shared/src/commonMain/kotlin/jp/kamatta/app/data/` | API 呼び出し(Ktor + kotlinx.serialization)。`HealthApi.kt` が見本、`HttpClientFactory.kt` でエンジンを OS 別に差し替える |
| `shared/src/androidMain/kotlin/jp/kamatta/app/` | Android 固有の `actual` 実装(Ktor の OkHttp エンジンなど) |
| `shared/src/iosMain/kotlin/jp/kamatta/app/` | iOS 固有の `actual` 実装(Ktor の Darwin エンジン、`MainViewController.kt` の `ComposeUIViewController`) |
| `shared/src/commonTest/kotlin/jp/kamatta/app/` | 共通単体テスト(`kotlin.test`。JSON の読み書き、表示用の変換) |
| `androidApp/` | Android アプリの器(`MainActivity` が共有の `App(BuildConfig.API_BASE_URL)` を呼ぶ)。既定 URL は `http://10.0.2.2:8080`、実機は `-PkamattaApiUrl=` |
| `iosApp/` | 最小の Xcode プロジェクト(SwiftUI の `ContentView` が `Shared` フレームワークの `MainViewController` を表示) |
| `gradle/libs.versions.toml` | 依存の版はすべてここに集約する |
| `local.properties` | `sdk.dir`。**コミットしない**(gitignore 済み) |

## 依存
- backend のソースを import しない。JSON の形を `backend/src/domain/*.rs` の `Serialize` 型に合わせる
- 版の更新は `libs.versions.toml` だけで行う

## ルール
- 画面の遷移・ボタンはシーケンス図の「ユーザー → 画面: ○○を押す()」に対応させ、関数名を図の日本語から英語にして付ける
- 1 画面 = 1 ファイル、`sdNN` をコメントに書く(今後 `shared/src/commonMain/kotlin/jp/kamatta/app/ui/` に置く)
- 検査: Linux では `make lint-android test-android`(Android SDK が必要。`kotlin.native.ignoreDisabledTargets=true` により iOS ターゲットは無視する)。iOS ビルドは GitHub Actions の macOS ランナー(`.github/workflows/ios.yml`)で検査する(ADR-0057)
- 平文 HTTP(Android の `usesCleartextTraffic`、iOS の `NSAllowsLocalNetworking`)は開発用。公開前に外す(Issue「実装のときにやること」に入れる。その Issue はまだ作っていないので、作るときに iOS の分も入れる)
