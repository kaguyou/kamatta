# android — このフォルダの目次

> 親: [../AGENTS.md](../AGENTS.md)。ここにはスマホアプリ(KMP + Compose Multiplatform)固有のことだけ書く。

## 責務
学生が使うスマホアプリ(Kotlin Multiplatform + Compose Multiplatform。ADR-0032・ADR-0057 により移行済み)。
シーケンス図 sd01〜sd23 と共通の sd39〜41 の「○○画面」を `shared/src/commonMain` に実装し、Android と iOS で画面と API 通信を共有する。
業務ルールは持たない。backend の API を呼んで表示する。

## 中身
| ファイル/フォルダ | 役割 |
|---|---|
| `shared/src/commonMain/kotlin/jp/kamatta/app/App.kt` | 共有 UI の起点・Coil 3 画像ローダー設定(ADR-0095)・画面遷移(起動時の `/auth/session` 確認 → sd01 ログイン / sd02 新規登録 / ホーム(下部 5 タブ: sd03 タイムライン・sd07 イベント一覧・sd13 学内マップ・sd15 検索・sd17 DM一覧) / sd04 投稿作成 / sd05 投稿詳細 / sd10 絞り込み / sd23 設定 / sd14 施設の投稿 / sd11 カレンダー(イベント一覧のトップバーと検索の「次の予定」から)/ sd12 予定の追加・編集 / sd08 イベント詳細 / sd09 イベント投稿・編集 / sd18 DMトーク / sd19 プロフィール / sd20 プロフィール編集 / sd21 フォロー一覧 / sd22 ユーザープロフィール / sd16 通知 / sd06 通報。各画面の戻る先は `returnTo`。下部ナビ・丸いプロフィールボタン・通知ベルは全画面共通でここから渡す) |
| `shared/src/commonMain/kotlin/jp/kamatta/app/ui/` | 共有の画面・Presenter・テーマ・共通部品(`Theme.kt` 配色・文字サイズ・Noto Sans JP、`KamattaComponents.kt` トップバー・ボタン・入力欄・ダイアログなどレイアウト XML どおりの共通部品、`BottomNav.kt` 下部ナビの項目と未読の目印(ADR-0104)・`KamattaImages.kt`(ADR-0095)・`SessionPresenter.kt`・sd01 `Login*`・sd02 `Register*`・`HomePlaceholderScreen.kt`・sd03 `Timeline*`・sd04 `PostComposer*`・sd05 `PostDetail*`・sd10 `Filter*`・sd39/41 `PostCard.kt`・sd23 `Settings*`)・sd13 `CampusMap*`・sd14 `FacilityPost*`・sd19 `Profile*`・sd20 `ProfileEdit*`・sd21 `FollowList*`・sd22 `UserProfile*`・sd16 `Notifications*`・sd06 `Report*`・sd11 `Calendar*`・sd12 `ScheduleEditor*`・sd07 `EventList*`・sd08 `EventDetail*`・sd09 `EventEditor*`(Material3 日時ピッカー)・sd07/40 `EventCard.kt`・sd15 `Search*`・sd17 `DmList*`・sd18 `DmChat*`(新着は 5 秒ポーリング: ADR-0092、過去取得は `before_id`: ADR-0100) |
| `shared/src/commonMain/kotlin/jp/kamatta/app/util/` | 共通ユーティリティ(`JstDate.kt` JST 日時変換・相対時刻「10分前」・`TextLength.kt` コードポイント文字数・`MediaUrl.kt` 相対メディア URL 解決(ADR-0095)) |
| `shared/src/commonMain/kotlin/jp/kamatta/app/data/` | API 呼び出し(Ktor + kotlinx.serialization)。`HealthApi.kt`、`AccountApi.kt`・`AccountModels.kt`、`PostApi.kt`・`PostModels.kt`、`HttpClientFactory.kt`・`FacilityApi.kt`・`FacilityModels.kt`・`SocialApi.kt`・`SocialModels.kt`・`CalendarApi.kt`・`CalendarModels.kt`・`EventApi.kt`・`EventModels.kt`・`SearchApi.kt`・`SearchModels.kt`・`DmApi.kt`・`DmModels.kt` |
| `shared/src/commonMain/kotlin/jp/kamatta/app/platform/` | OS 固有機能の `expect` 宣言(`TokenStorage`・`GoogleSignInProvider`・`MediaPicker`・`PlatformContext`、ADR-0061)と、写真・動画の上限 `MediaLimits`(ADR-0109)。`SystemBack.kt` の `SystemBackHandler` は端末の戻るを受ける(Android は `BackHandler`、iOS は何もしない。自作の暗幕・全画面のシートで使う) |
| `shared/src/androidMain/kotlin/jp/kamatta/app/` | Android 固有の `actual` 実装(OkHttp エンジン、Keystore AES-GCM トークン保存、Credential Manager による Google ログイン、Photo Picker による写真・動画選択) |
| `shared/src/iosMain/kotlin/jp/kamatta/app/` | iOS 固有の `actual` 実装(Darwin エンジン、Keychain トークン保存、Google ログイン・メディアピッカー未対応スタブ、`MainViewController.kt` で Info.plist の `KamattaApiUrl` を読む) |
| `shared/src/commonTest/kotlin/jp/kamatta/app/` | 共通単体テスト(`kotlin.test` + `kotlinx-coroutines-test`。JSON の読み書き、各 Presenter の全分岐) |
| `androidApp/` | Android アプリの器(`MainActivity` が `App(BuildConfig.API_BASE_URL, PlatformContext, BuildConfig.DEBUG)` を呼ぶ)。URL は既定 `http://10.0.2.2:8080`(`-PkamattaApiUrl=`)、Google クライアント ID は `-PkamattaGoogleClientId=` |
| `iosApp/` | 最小の Xcode プロジェクト(SwiftUI の `ContentView` が `MainViewController(isDebug:)` を表示。`Info.plist` の `KamattaApiUrl` はビルド設定 `KAMATTA_API_URL` 既定 `http://localhost:8080`) |
| `shared/src/commonMain/composeResources/` | デザイナー提供のアイコン 95 個(`drawable/ic_*.xml`)と Noto Sans JP(`font/`、ライセンスは `shared/LICENSES/`)。`Res.drawable.*` / `Res.font.*` で使う(ADR-0104) |
| `gradle/libs.versions.toml` | 依存の版はすべてここに集約する |
| `local.properties` | `sdk.dir`。**コミットしない**(gitignore 済み) |

## 依存
- backend のソースを import しない。JSON の形を `backend/src/domain/*.rs` の `Serialize` 型に合わせる
- 版の更新は `libs.versions.toml` だけで行う

## ルール
- 画面の遷移・ボタンはシーケンス図の「ユーザー → 画面: ○○を押す()」に対応させ、関数名を図の日本語から英語にして付ける
- 1 画面 = 1 ファイル、`sdNN` をコメントに書く(今後 `shared/src/commonMain/kotlin/jp/kamatta/app/ui/` に置く)
- 見た目は `docs/references/android-layout/` の XML に合わせる(1px = 1dp/1sp)。色は `KamattaColors`、アイコンは `KamattaIcon`、トップバー・ボタン・入力欄などは `KamattaComponents.kt` の部品を使い、16 進の色や文字でのアイコン代替を画面に書かない(ADR-0104)
- 検査: Linux では `make lint-android test-android`(Android SDK が必要。`kotlin.native.ignoreDisabledTargets=true` により iOS ターゲットは無視する)。iOS ビルドは GitHub Actions の macOS ランナー(`.github/workflows/ios.yml`)で検査する(ADR-0057)。PR では自動で動かないので、`android/` を変えた PR はマージ前に `gh workflow run ios.yml --ref <ブランチ名>` で回し、結果を PR に書く(ADR-0093)
- 平文 HTTP(Android の `usesCleartextTraffic`、iOS の `NSAllowsLocalNetworking`)は開発用。公開前に外す(#152「実装のときにやること」。Android と iOS の両方)

## 過去の失敗(android だけのもの。書き方は AGENTS.md §9)
- API が UTC(Z)で返す日時を、画面で文字列を切り出して表示し、テストの値は +09:00 で書いていた(2026-12-17 #147、2026-12-21 #178)→ 日時は JST に直す共通の関数(`util/JstDate.kt`)を通して表示する。テストの JSON は backend が実際に返す形で作る(機械では見られない。確かめ方: アプリで `detail` を分けて読むときは `git grep -n` で backend のすべての作り手を洗い出し、形ごとにテストを置く)
- ログイン中だけ使う Presenter を App 直下で remember し、401・ログアウトの後も状態が残った(2026-12-17 #147、2026-12-17 #148 のタイムライン)→ 画面をまたいで持つ Presenter は、ログイン時・ログアウト時に reset する(機械では見られない。確かめ方: `App.kt` で `remember` している Presenter を並べ、どれもログイン・新規登録・ログアウトで `reset()` を呼んでいるかを見る)
- 図の手順(sd11-20 縦長の週表示・sd11-38)とレイアウトの画面を作らないまま、product-specs の画面一覧を「実装済み」にした(2026-12-17 カレンダー S5)→ 「実装済み」にする前に、図の「画面 → ユーザー」の手順番号を 1 つずつ「実装した」か「残したこと(→ Issue)」に振り分けて計画に書く(機械では見られない。確かめ方: 図の `pN->>p0` の各行の番号が、コードのコメントか計画の振り分けにあるかを見る)
