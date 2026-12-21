# ADR-0104: 学生アプリのアイコンとフォントを Compose Multiplatform リソースで同梱する

- 状態: 採用
- 日付: 2026-12-20
- 関係する計画: 2026-12-20-学生アプリ全画面のデザイン準拠

## 背景
学生向けスマホアプリ(`android/shared`)は Compose Multiplatform の `commonMain` で Android と iOS の画面を共有している(ADR-0032・ADR-0057)。
デザイナー提供の画面レイアウト(`docs/references/android-layout/`)には 95 個のベクターアイコン(`ic_*.xml`)と Noto Sans JP(400 / 700)フォントが使われているが、従来の実装ではアイコンを文字(T/E/M/S/D や「＋ 投稿」など)で代替し、システム既定フォントのみを使っていた。
Android と iOS の両方で `commonMain` から同じアイコンとフォントを参照できる仕組みを決める必要がある。

## 決めたこと
- 依存に `org.jetbrains.compose.components:components-resources`(`android/gradle/libs.versions.toml` に `compose-components-resources` として版を統一)を追加し、`android/shared/build.gradle.kts` で `androidResources.enable = true` と `compose.resources { packageOfResClass = "jp.kamatta.app.generated.resources" }` を有効にする
- デザイナー提供の 95 個のベクター XML(`ic_*.xml`)はすべて `@color` や `?attr` を含まない純粋な `<vector>` であるため、変換せずそのまま `android/shared/src/commonMain/composeResources/drawable/` に配置し、`painterResource(Res.drawable.ic_...)` で描画する
- フォントは Google Fonts 配布の Noto Sans JP 静的 TTF(400 Regular・700 Bold)を `android/shared/src/commonMain/composeResources/font/noto_sans_jp_regular.ttf` と `android/shared/src/commonMain/composeResources/font/noto_sans_jp_bold.ttf` に同梱し、SIL Open Font License 1.1 の全文を `android/shared/LICENSES/OFL-NotoSansJP.txt` に置く
- 色(`colors.xml`)・文字サイズ(`dimens.xml`)・Noto Sans JP タイポグラフィは `android/shared/src/commonMain/kotlin/jp/kamatta/app/ui/Theme.kt` に名前付きトークンとして集約し、各画面ファイルに 16 進カラーを直書きしない(名前の無い `c_xxxxxx` も `KamattaColors.Cxxxxxx` として置く)
- タイポグラフィは Material3 の各スタイルのフォントを Noto Sans JP にし、行の高さ(Material の固定値)と字間を外して Android の TextView と同じくフォントなりにする。レイアウトが行の高さを指定している所だけ画面で `lineHeight` を付ける
- アイコンは `KamattaIcon(Res.drawable.ic_..., ...)` で色を付けて描き、トップバー・下部ナビ・ボタン・入力欄・ダイアログなどの共通部品は `android/shared/src/commonMain/kotlin/jp/kamatta/app/ui/KamattaComponents.kt` に集める
- 例外: `ic_shape_cd5d5.xml`(動画の再生の印)は線幅 0 で塗りも無く、そのままでは見えないので、`composeResources` の写しにだけ `fillColor` を足す(写し元の `docs/references/` は変えない)
- 例外: 弧(`a`)の旗を詰めて書いた `pathData`(例 `a7 7 0 100 14 7 7 0 000-14z`)は Compose の読み取りで円の半分が欠ける(検索・人・時計などのアイコン 37 個)。`composeResources` の写しだけ、旗を空白で区切り弧ごとに `a` を書き直す。形は変わらない(書き直し前後を SVG で描いて画素が一致することを確かめた)

## 検討した選択肢
| 選択肢 | 利点 | 欠点 |
|---|---|---|
| Compose Multiplatform Resources (`composeResources/drawable/` + `composeResources/font/`)(採用) | 公式の KMP 共通リソース機構で Android / iOS の両方で同じ API(`painterResource` / `Font`)がそのまま動く。デザイナーの `<vector>` XML を無加工で配置できるため差分の追跡・更新が容易 | ライブラリ依存が 1 つ増える。TTF 同梱でアプリ容量が約 11MB 増える |
| Kotlin の `ImageVector` コードへ変換して同梱 | 依存を増やさずに済む | 95 個のパス定義をコード生成・保守する必要があり、デザイナーから更新が届いた際の再取り込みが煩雑。フォント同梱には結局リソース機構が要る |
| Material Icons Extended (`material-icons-extended`) を使う | 既存アイコンをすぐ呼べる | デザイナー独自のベクター形状(線幅・丸み・独自シェイプ)と一致しない。APK 容量も大きく増える |

## 結果・影響
- 良くなること: Android / iOS 共通の `commonMain` コードからデザイナー提供のベクターアイコン 95 種と Noto Sans JP フォントをそのまま利用でき、デザインとの乖離を防げる
- 悪くなること・限界:
  - 静的 TTF 2 ファイル(合計約 11MB)を同梱するため、リポジトリとアプリバイナリのサイズが増える(配布前にサブセット化や可変フォント化の検討余地は #150)
  - AGP 9 の `android-kotlin-multiplatform-library` プラグインでは `androidResources.enable = true` が必須であり、Gradle 設定を戻すと実行時にリソースが見つからなくなる
- 変わるファイル・文書: `android/gradle/libs.versions.toml`、`android/shared/build.gradle.kts`、`android/shared/src/commonMain/composeResources/font/noto_sans_jp_regular.ttf`、`android/shared/src/commonMain/composeResources/font/noto_sans_jp_bold.ttf`、`android/shared/LICENSES/OFL-NotoSansJP.txt`、`android/shared/src/commonMain/kotlin/jp/kamatta/app/ui/Theme.kt`、`android/shared/src/commonMain/kotlin/jp/kamatta/app/ui/KamattaComponents.kt`、`android/shared/src/commonMain/composeResources/drawable/`(アイコン 95 個。うち 37 個は弧の書き直し、`ic_shape_cd5d5.xml` は塗りを足した)、`android/shared/src/commonMain/kotlin/jp/kamatta/app/ui/BottomNav.kt`、`android/AGENTS.md`、`docs/design-docs/index.md`
