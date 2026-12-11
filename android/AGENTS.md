# android — このフォルダの目次

> 親: [../AGENTS.md](../AGENTS.md)。ここには Android 固有のことだけ書く。

## 責務
学生が使うスマホアプリ(Kotlin)。Compose Multiplatform で Android と iOS の画面まで共有すると決めた(ADR-0032)が、
移行はまだで、今のコードは Android だけの Jetpack Compose。移行の計画は `docs/exec-plans/active/2026-12-07-iOS対応のためCompose-Multiplatformへ移行する.md`
(iOS の配布方法が決まるまで、計画の手順 3 以降には進まない。共有モジュールへの API 層・画面の移行も含む)。シーケンス図 sd01〜sd23 と共通の sd39〜41 の「○○画面」を実装する。
業務ルールは持たない。backend の API を呼んで表示する。

## 中身
| ファイル/フォルダ | 役割 |
|---|---|
| `app/src/main/java/jp/kamatta/app/MainActivity.kt` | 起点。今は API 生存確認を表示するだけ(ログイン画面 sd01 で置き換える) |
| `app/src/main/java/jp/kamatta/app/data/` | API 呼び出し(Ktor + kotlinx.serialization)。`HealthApi.kt` が見本 |
| `app/src/main/java/jp/kamatta/app/ui/` | 画面(Compose)。1 画面 = 1 ファイル、`sdNN` をコメントに書く(まだない) |
| `app/src/test/` | JVM 単体テスト(JSON の読み書き、表示用の変換) |
| `app/build.gradle.kts` | `API_BASE_URL`(既定 `http://10.0.2.2:8080` = エミュレータから見たホスト)。実機は `-PkamattaApiUrl=` |
| `gradle/libs.versions.toml` | 依存の版。同じ環境でビルド実績のある crypto-dashboard-android と同じ |
| `local.properties` | `sdk.dir`。**コミットしない**(gitignore 済み) |

## 依存
- backend のソースを import しない。JSON の形を `backend/src/domain/*.rs` の `Serialize` 型に合わせる
- 版の更新は `libs.versions.toml` だけで行う

## ルール
- 画面の遷移・ボタンはシーケンス図の「ユーザー → 画面: ○○を押す()」に対応させ、関数名を図の日本語から英語にして付ける
- 検査は `make lint-android test-android`(Android SDK が必要。無い環境では「スキップ」と大きく出る)
- 平文 HTTP(`usesCleartextTraffic`)は開発用。公開前に外す(tech-debt-tracker に記録済み)
