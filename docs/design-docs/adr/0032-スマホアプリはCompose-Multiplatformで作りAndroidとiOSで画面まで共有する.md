# ADR-0032: スマホアプリは Compose Multiplatform で作り、Android と iOS で画面まで共有する

- 状態: 採用(ADR-0006 を置き換え。一部 → 0057)
- 日付: 2026-12-07
- 関係する計画: docs/exec-plans/active/2026-12-07-iOS対応のためCompose-Multiplatformへ移行する.md
- 出どころ: Issue #59(学生の半分ほどが iPhone ユーザーで、Android だけでは使えない)

## 背景
ADR-0006 で「画面はデザインから届いた View XML をそのまま使う」と決めたが、XML は iOS で使えない。
学生の約半数が iPhone ユーザーのため、iOS 対応が要る。本体の `android/` はまだ Compose の骨組み
(`MainActivity` が API 生存確認を出すだけ)で、ADR-0006 の反映(XML への切り替え)も済んでいない。
今なら移行の手戻りが最も小さい。

## 決めたこと
- スマホアプリは **Kotlin Multiplatform + Compose Multiplatform** で作り、通信・モデル・画面を Android と iOS で共有する
- ADR-0006(View XML をそのまま使う)は **置き換える**。デザインから届いた XML は、Compose へ写す際の参照資料として扱う
- ADR-0003 の「Kotlin(スマホ)」「Jetpack Compose」は、Compose Multiplatform に拡張する(ADR-0003 は書き換えない)
- プラットフォーム固有の部分(Google ログイン、プッシュ通知、画像・動画の選択とアップロード)は `expect/actual` か
  インターフェースで分け、各 OS 側に実装する
- backend は変更しない(API は共通)

## 検討した選択肢
| 選択肢 | 利点 | 欠点 |
|---|---|---|
| A. Compose Multiplatform で画面まで共有(採用) | 1 つのコードで 2 OS。ADR-0003 の Kotlin / Compose に近い | XML を Compose に写す作業。デザイン更新のたびに再移植。iOS ビルドに Mac が要る |
| B. 通信・モデルだけ共有し、画面は XML / SwiftUI | ADR-0006 が崩れない | 画面を 2 回作る |
| C. PWA | 1 つの Web | プッシュ通知(ADR-0013)の制約。ネイティブらしさが落ちる |
| D. Flutter など | 画面も共有 | ADR-0003 を丸ごと覆す |

## 結果・影響
- 良くなること: iPhone ユーザーも使える。画面を 1 回で作れる。骨組みの段階なので移行が安い
- 引き受ける負債(tech-debt-tracker に転記): iOS ビルドは Linux の CI(`make check`)で検査できない
  (macOS ランナーを足すか、対象外にして記録する)。デザインが XML で届く限り、更新ごとに手で Compose へ写す
- 未解決: **App Store には公開しない**(Issue #59 で確認)。無料の Apple ID では自分の端末にしか入れられず、
  TestFlight・Ad Hoc も有料登録が要るため、学生の iPhone への配布手段が決まっていない。
  決まるまで iOS ターゲットの実装には進まない。配布方法が決まったら、新しい ADR で本 ADR の前提を見直す
- 変わる文書: `AGENTS.md`、`ARCHITECTURE.md`、`android/AGENTS.md`(移行の計画を実施する際に更新)、ADR-0006 の状態
- 変わるコード: 本 ADR では変えない。移行は計画ファイルの手順で行う
