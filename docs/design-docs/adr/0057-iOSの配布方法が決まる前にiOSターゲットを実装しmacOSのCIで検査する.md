# ADR-0057: iOS の配布方法が決まる前に iOS ターゲットを実装し、macOS の CI で検査する

- 状態: 採用(CI を動かす時は ADR-0093 で一部を置き換え)
- 日付: 2026-12-17
- 関係する計画: docs/exec-plans/active/2026-12-07-iOS対応のためCompose-Multiplatformへ移行する.md
- 出どころ: Issue #59(オーナーの判断「なんとかする」)

## 背景
ADR-0032 でスマホアプリを Kotlin Multiplatform + Compose Multiplatform で作ると決めたが、App Store には公開しないため学生の iPhone への配布手段が未解決だった。そのため ADR-0032 では「配布方法が決まるまで iOS ターゲットの実装には進まない」としていた。

Issue #59 で、配布についてオーナーは「なんとかする」と答えて閉じた。2026-12-17 にオーナーが、配布が決まる前に移行を進めると決めた。今の `android/` はまだ API 生存確認の 1 画面だけの骨組みであり、業務画面を積み上げる前に KMP + Compose Multiplatform の土台(`shared/`・`androidApp/`・`iosApp/`)と iOS ビルドの検査を整えておく方が手戻りが小さい。

## 決めたこと
- **配布方法の決定を待たず、iOS ターゲットと共有 UI の土台を先に実装する**(ADR-0032 の「決まるまで iOS ターゲットの実装には進まない」を上書きする)。配布方法は未決定のまま(Issue #59 は閉じている。【検討】#150 で決める)
- `android/` 配下を `shared/`(KMP 共通モジュール: `commonMain` / `androidMain` / `iosMain` / `commonTest`)、`androidApp/`(Android アプリ)、`iosApp/`(Xcode プロジェクト)の 3 つに分ける。トップフォルダ名 `android/` とパッケージ `jp.kamatta.app` は維持する
- Linux 上の `make check` は iOS ターゲットのビルドができないため、`kotlin.native.ignoreDisabledTargets=true` で iOS ターゲットを無視し、Android 側の lint・テストと共通テストを回す
- **iOS ビルドの検査は GitHub Actions の macOS ランナーで行う**。専用のワークフロー `.github/workflows/ios.yml` を作り、`iosSimulatorArm64` のフレームワーク生成と `xcodebuild`(シミュレータ向け・`CODE_SIGNING_ALLOWED=NO`)を回す
- macOS ランナーの実行時間は消費倍率が 10 倍(プライベートリポジトリの無料枠消費が大きい)のため、`.github/workflows/ios.yml` は `android/**` または `.github/workflows/ios.yml` が変わった `pull_request` と `main` への `push`、および手動実行(`workflow_dispatch`)のときだけ動かす

## 検討した選択肢
| 選択肢 | 利点 | 欠点 |
|---|---|---|
| A. 配布を待たず土台を作り、paths 絞りの macOS CI で検査する(採用) | 画面実装前に KMP 構成を固められる。iOS 側のビルド崩れを PR ごとに検知でき、変更時だけ回すことで macOS の課金枠を抑えられる | 配布方法が最後まで決まらないリスクは残る。プライベートリポジトリでは macOS ランナーの実行時間が 10 倍消費される |
| B. 配布方法が決まるまで Android のみで進める(ADR-0032 のまま) | 無駄な iOS 対応を避けられる | 23 画面を Android 固有 API で積み上げた後の移植コストが大きい |
| C. iOS ターゲットは作るが CI で検査しない(手元の Mac 頼み) | GitHub Actions の macOS 枠を使わない | Linux 開発環境では iOS のコンパイルエラーに気づけず、すぐ壊れる |

## 結果・影響
- 良くなること: これから実装する 23 画面を最初から `shared/src/commonMain` に書ける。iOS ビルドの破綻を PR の CI で検知できる
- 悪くなること・注意点: プライベートリポジトリでは macOS ランナーの実行時間が 10 倍消費される(paths フィルターで `android/**` 変更時のみ実行して抑える)。実機配布の手段は未決定のまま(【検討】#150)
- 変わるファイル・文書: `docs/design-docs/adr/0032-*.md`(状態のみ)、`docs/design-docs/index.md`、`docs/exec-plans/active/2026-12-07-iOS対応のためCompose-Multiplatformへ移行する.md`、`android/`(`shared/`・`androidApp/`・`iosApp/` への再構成、`android/AGENTS.md`・`android/CLAUDE.md`)、`.github/workflows/ios.yml`、`Makefile`、`AGENTS.md`、`ARCHITECTURE.md`、`README.md`
