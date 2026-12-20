# ADR-0095: アプリの画像表示に Coil 3 と Ktor 連携を使う

- 状態: 採用
- 日付: 2026-12-18
- 関係する計画: 2026-12-18-学生アプリに実画像を表示する

## 背景
学生向けスマホアプリは Compose Multiplatform の `commonMain` で Android と iOS の画面と API 通信を共有している(ADR-0032・ADR-0057)。
投稿の写真、DM の写真、イベントのカバー画像、プロフィール画像(ヘッダー・アイコン)はこれまで文字プレースホルダや頭文字の丸表示に留まっており(#152)、`commonMain` からネットワーク上の署名付き閲覧 URL(ADR-0016・ADR-0069)および端末から選んだローカル画像のバイト列(`PickedMedia.bytes`)を非同期読み込み・描画する仕組みが必要になった。

## 決めたこと
- 画像読み込みライブラリとして **Coil 3**(`io.coil-kt.coil3:coil-compose` と `io.coil-kt.coil3:coil-network-ktor3`)を採用し、版を `android/gradle/libs.versions.toml` に固定する
- `android/shared/src/commonMain/kotlin/jp/kamatta/app/App.kt` で `setSingletonImageLoaderFactory` を設定し、`KtorNetworkFetcherFactory` に既存の `httpClientEngineFactory()`(Android: OkHttp、iOS: Darwin)から作る Ktor `HttpClient` を渡す。これにより Android と iOS の両方で `commonMain` から同じコードで画像を取得できる
- backend が返す署名付き閲覧 URL には有効期限があるため(ADR-0069)、Coil のディスクキャッシュは無効(`CachePolicy.DISABLED`)にし、アプリ側でも署名 URL を永続保存しない(セッション中のメモリキャッシュのみ利用し、再読み込み時は新しい署名 URL を取得する)
- Coil の `memoryCacheKey` は `MediaUrl.kt` の純粋関数 `mediaMemoryCacheKey(apiBaseUrl, rawUrl)` で決める。本番 Supabase Storage などの絶対署名 URL は応答ごとに変わるクエリ文字列(`?token=...`)を除いた URL をキーにして同一画像のメモリキャッシュを再利用し、開発用ローカルストレージが返す相対 URL(`/dev/media/files/{token}`)は解決後の URL をそのままキーにする
- 開発用ローカルストレージ(`LocalDiskMediaStorage`)が返す相対パス(`/dev/media/files/{token}`)と本番 Supabase Storage が返す絶対 URL(`https://...`)の違いを吸収するため、`android/shared/src/commonMain/kotlin/jp/kamatta/app/util/MediaUrl.kt` の純粋関数 `resolveMediaUrl(apiBaseUrl, rawUrl)` 1 か所で URL を解決する
- LazyList 内での描画コストを避けるため、画像描画には `SubcomposeAsyncImage` を使わず `AsyncImage` を使う
- 動画の再生UI は重量な OS 別プレイヤーを要しシーケンス図にも再生操作が無いため本決定の範囲外(#152)とし、画像表示コンポーネントとは分けて再生不可のプレースホルダ表示に留める

## 検討した選択肢
| 選択肢 | 利点 | 欠点 |
|---|---|---|
| Coil 3 (`coil-compose` + `coil-network-ktor3`)(採用) | Compose Multiplatform 公式対応で Android / iOS ともに `commonMain` で完結する。既存の Ktor 3 エンジン(OkHttp / Darwin)をそのまま流用でき、URL とローカル `ByteArray` の両方を扱える | 新規ライブラリ依存が 2 つ増える |
| Ktor で手書き取得 + OS 別デコーダ(`expect/actual` で `BitmapFactory` / `UIImage`) | 外部依存を増やさずに済む | メモリキャッシュ・リサイズ・キャンセル・ライフサイクル管理を自前で実装・保守する負担が大きく、バグや OOM の原因になりやすい |
| Kamel / Compose ImageLoader 等の別ライブラリ | KMP 対応 | Ktor 3 + Compose Multiplatform 最新版への追従・実績で Coil 3 に劣る |

## 結果・影響
- 良くなること: 投稿・DM・イベント・プロフィール・各種一覧で Android / iOS 共通の `commonMain` コードだけで実画像を表示でき、読み込み中・失敗時のフォールバックも統一できる
- 悪くなること・限界:
  - Coil 3 の依存が追加され、Compose Multiplatform / Ktor の版上げ時に Coil 3 の対応版もあわせて確認する必要がある
  - 開発用ローカルストレージの相対 URL(`/dev/media/files/{token}`)はパス自体に応答ごとのトークンが入るため、応答をまたいでメモリキャッシュキーは一致せず、画面更新のたびに再取得する(本番の Supabase 絶対署名 URL ではクエリ除去によりキャッシュが効く)
  - 署名付き閲覧 URL の有効期限(1 時間 = 3600 秒、ADR-0069)を過ぎた後にメモリキャッシュ外の画像を取得しようとした場合、エラー表示(プレースホルダ/頭文字フォールバック)になり、画面を再読み込みして新しい署名 URL を取り直すまで復帰しない
- 変わるファイル・文書: `android/gradle/libs.versions.toml`、`android/shared/build.gradle.kts`、`android/shared/src/commonMain/kotlin/jp/kamatta/app/App.kt`、`android/shared/src/commonMain/kotlin/jp/kamatta/app/util/MediaUrl.kt`、`android/shared/src/commonMain/kotlin/jp/kamatta/app/ui/KamattaImages.kt`、`android/AGENTS.md`、`docs/design-docs/index.md`
