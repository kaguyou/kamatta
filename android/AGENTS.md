# android — このフォルダの目次

> 親: [../AGENTS.md](../AGENTS.md)。ここにはスマホアプリ(KMP + Compose Multiplatform)固有のことだけ書く。

## 責務
学生が使うスマホアプリ(Kotlin Multiplatform + Compose Multiplatform。ADR-0032・ADR-0057 により移行済み)。
シーケンス図 sd01〜sd23 と共通の sd39〜41 の「○○画面」を `shared/src/commonMain` に実装し、Android と iOS で画面と API 通信を共有する。
業務ルールは持たない。backend の API を呼んで表示する。

## 中身
| ファイル/フォルダ | 役割 |
|---|---|
| `shared/src/commonMain/kotlin/jp/kamatta/app/App.kt` | 共有 UI の起点と画面遷移(起動時の `/auth/session` 確認 → sd01 ログイン / sd02 新規登録 / ホーム(sd03 タイムライン) / sd04 投稿作成 / sd05 投稿詳細 / sd10 絞り込み / sd23 設定)。ホームのマップタブ(sd13)/ sd14 施設の投稿、カレンダータブ(sd11)/ sd12 予定の追加・編集。ホームのイベントタブ(sd07)/ sd08 イベント詳細 / sd09 イベント投稿・編集 / イベント一覧からの sd10 絞り込み。ホームの検索タブ(sd15、絞り込みは sd10 を再利用)/ DM タブ(sd17)/ sd18 DMトーク / sd19 プロフィール / sd20 プロフィール編集 / sd21 フォロー一覧 / sd22 ユーザープロフィール / sd16 通知 / sd06 通報(戻る先は画面の `returnTo`) |
| `shared/src/commonMain/kotlin/jp/kamatta/app/ui/` | 共有の画面・Presenter・テーマ(`Theme.kt`・`SessionPresenter.kt`・sd01 `Login*`・sd02 `Register*`・`HomePlaceholderScreen.kt`・sd03 `Timeline*`・sd04 `PostComposer*`・sd05 `PostDetail*`・sd10 `Filter*`・sd39/41 `PostCard.kt`・sd23 `Settings*`)・sd13 `CampusMap*`・sd14 `FacilityPost*`・sd19 `Profile*`・sd20 `ProfileEdit*`・sd21 `FollowList*`・sd22 `UserProfile*`・sd16 `Notifications*`・sd06 `Report*`・sd11 `Calendar*`・sd12 `ScheduleEditor*`・sd07 `EventList*`・sd08 `EventDetail*`・sd09 `EventEditor*`・sd07/40 `EventCard.kt`・sd15 `Search*`・sd17 `DmList*`・sd18 `DmChat*`(新着は 5 秒ポーリング: ADR-0092) |
| `shared/src/commonMain/kotlin/jp/kamatta/app/data/` | API 呼び出し(Ktor + kotlinx.serialization)。`HealthApi.kt`、`AccountApi.kt`・`AccountModels.kt`、`PostApi.kt`・`PostModels.kt`、`HttpClientFactory.kt`・`FacilityApi.kt`・`FacilityModels.kt`・`SocialApi.kt`・`SocialModels.kt`・`CalendarApi.kt`・`CalendarModels.kt`・`EventApi.kt`・`EventModels.kt`・`SearchApi.kt`・`SearchModels.kt`・`DmApi.kt`・`DmModels.kt` |
| `shared/src/commonMain/kotlin/jp/kamatta/app/platform/` | OS 固有機能の `expect` 宣言(`TokenStorage`・`GoogleSignInProvider`・`MediaPicker`・`PlatformContext`、ADR-0061) |
| `shared/src/androidMain/kotlin/jp/kamatta/app/` | Android 固有の `actual` 実装(OkHttp エンジン、Keystore AES-GCM トークン保存、Credential Manager による Google ログイン、Photo Picker による写真・動画選択) |
| `shared/src/iosMain/kotlin/jp/kamatta/app/` | iOS 固有の `actual` 実装(Darwin エンジン、Keychain トークン保存、Google ログイン・メディアピッカー未対応スタブ、`MainViewController.kt` で Info.plist の `KamattaApiUrl` を読む) |
| `shared/src/commonTest/kotlin/jp/kamatta/app/` | 共通単体テスト(`kotlin.test` + `kotlinx-coroutines-test`。JSON の読み書き、各 Presenter の全分岐) |
| `androidApp/` | Android アプリの器(`MainActivity` が `App(BuildConfig.API_BASE_URL, PlatformContext, BuildConfig.DEBUG)` を呼ぶ)。URL は既定 `http://10.0.2.2:8080`(`-PkamattaApiUrl=`)、Google クライアント ID は `-PkamattaGoogleClientId=` |
| `iosApp/` | 最小の Xcode プロジェクト(SwiftUI の `ContentView` が `MainViewController(isDebug:)` を表示。`Info.plist` の `KamattaApiUrl` はビルド設定 `KAMATTA_API_URL` 既定 `http://localhost:8080`) |
| `gradle/libs.versions.toml` | 依存の版はすべてここに集約する |
| `local.properties` | `sdk.dir`。**コミットしない**(gitignore 済み) |

## 依存
- backend のソースを import しない。JSON の形を `backend/src/domain/*.rs` の `Serialize` 型に合わせる
- 版の更新は `libs.versions.toml` だけで行う

## ルール
- 画面の遷移・ボタンはシーケンス図の「ユーザー → 画面: ○○を押す()」に対応させ、関数名を図の日本語から英語にして付ける
- 1 画面 = 1 ファイル、`sdNN` をコメントに書く(今後 `shared/src/commonMain/kotlin/jp/kamatta/app/ui/` に置く)
- 検査: Linux では `make lint-android test-android`(Android SDK が必要。`kotlin.native.ignoreDisabledTargets=true` により iOS ターゲットは無視する)。iOS ビルドは GitHub Actions の macOS ランナー(`.github/workflows/ios.yml`)で検査する(ADR-0057)。PR では自動で動かないので、`android/` を変えた PR はマージ前に `gh workflow run ios.yml --ref <ブランチ名>` で回し、結果を PR に書く(ADR-0093)
- 平文 HTTP(Android の `usesCleartextTraffic`、iOS の `NSAllowsLocalNetworking`)は開発用。公開前に外す(#152「実装のときにやること」。Android と iOS の両方)

## 過去の失敗(android だけのもの。書き方は AGENTS.md §9)
- API が UTC(Z)で返す日時を、画面で文字列を切り出して表示し、テストの値は +09:00 で書いていた(2026-12-17 #147)→ 日時は JST に直す共通の関数(`util/JstDate.kt`)を通して表示する。テストの JSON は backend が実際に返す形で作る
- ログイン中だけ使う Presenter を App 直下で remember し、401・ログアウトの後も状態が残った(2026-12-17 #147、2026-12-17 #148 のタイムライン)→ 画面をまたいで持つ Presenter は、ログイン時・ログアウト時に reset する(機械では見られない。確かめ方: `App.kt` で `remember` している Presenter を並べ、どれもログイン・新規登録・ログアウトで `reset()` を呼んでいるかを見る)
- 図の手順(sd11-20 縦長の週表示・sd11-38)とレイアウトの画面を作らないまま、product-specs の画面一覧を「実装済み」にした(2026-12-17 カレンダー S5)→ 「実装済み」にする前に、図の「画面 → ユーザー」の手順番号を 1 つずつ「実装した」か「残したこと(→ Issue)」に振り分けて計画に書く(機械では見られない。確かめ方: 図の `pN->>p0` の各行の番号が、コードのコメントか計画の振り分けにあるかを見る)
