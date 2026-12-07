# ADR-0006: Android の画面は提供された XML レイアウト(View + Material3)で作る

- 状態: 置き換え(→ ADR-0032)
- 日付: 2026-12-03
- 関係する計画: 試作リポジトリ(kaguyou/kamatta-prototype)の docs/exec-plans/completed/2026-12-03-プロトタイプ縦スライス.md
- 出どころ: 試作リポジトリで決めたものを 2026-12-05 に本体へ写した(試作は破棄する予定なので、判断だけ残す)。本体の `android/` はまだ Compose の骨組みのまま(反映は tech-debt-tracker)

## 背景
ADR-0003 では Android を Jetpack Compose で作ると決めた。その後、デザイン側から利用者向け 41 画面の
レイアウトが **Android の View XML**(`学内SNS_Androidレイアウト.zip`、62 ファイル、Material Components 前提)で届いた。
Compose に移植し直すと、デザインの更新のたびに手で写す作業が発生する。

## 決めたこと
- Android の画面は **届いた XML レイアウトをそのまま使う**(View + `com.google.android.material`、ViewBinding)
- Compose の依存とプラグインは外す。Compose に戻すのは、デザイン側が Compose で出すようになってから
- レイアウトは `android/app/src/main/res/layout/` に置く。**デザインから届いたファイルは手で直さない**。
  直したい点はデザイン側に戻す(文字列・色の `strings.xml` / `colors.xml` 化も同様)
- アイコンは Material Symbols の 24dp パスを `res/drawable/ic_*.xml` に手で入れる。`ic_google` は仮(公式素材に差し替える)

## 検討した選択肢
| 選択肢 | 利点 | 欠点 |
|---|---|---|
| View XML をそのまま使う(採用) | デザインとの差分が無い。更新は上書きで済む | Compose より記述が長い。ViewBinding と RecyclerView.Adapter が要る |
| Compose に移植 | ADR-0003 のまま。状態管理が楽 | 41 画面の移植と、以後の更新のたびの再移植 |
| XML を Compose から `AndroidView` で包む | 両方使える | 中途半端。状態の受け渡しが二重になる |

## 影響
- ADR-0003 の「Jetpack Compose」は本 ADR で上書き(ADR-0003 は書き換えない)
- `android/AGENTS.md`、`android/app/build.gradle.kts`、`gradle/libs.versions.toml` を更新
