# ADR-0093: iOS のビルド検査は PR では手で回し、main への push でだけ自動で回す

- 状態: 採用
- 日付: 2026-12-17
- 関係する計画: docs/exec-plans/completed/2026-12-17-iOSのビルド検査をPRでは手で回す.md

## 背景
ADR-0057 で、`.github/workflows/ios.yml` を `android/**` が変わった `pull_request` と `main` への `push` で動かすと決めた。2026-12-17 に画面の実装を PR 4 本(#145〜#148)に重ねて出したところ、どの PR も `android/` を変えているため、1 回の push で macOS のジョブが何本も動いた。macOS ランナーはプライベートリポジトリでは消費時間が 10 倍で数えられ、同じ日に GitHub Actions が支払い上限で止まり、`check.yml` と自動レビューまで動かなくなった。

## 決めたこと
`ios.yml` から `pull_request` の起動を外し、自動で動くのは `main` への `push`(`android/**` または `ios.yml` が変わったとき)だけにする。`android/` を変えた PR は、マージ前に `gh workflow run ios.yml --ref <ブランチ名>` で手で 1 回回す。重ねた PR では、いちばん上の PR で 1 回回せば下の PR の変更もまとめて確かめられる。

## 検討した選択肢
| 選択肢 | 利点 | 欠点 |
|---|---|---|
| A. PR では手で回し、main への push でだけ自動で回す(採用) | macOS の消費が「マージ 1 回につき 1 回」と、手で回した分だけになる。重ねた PR はまとめて 1 回で済む | 回し忘れると、iOS の壊れに main に入ってから気づく |
| B. 今のまま(paths を絞った PR ごとの自動実行) | 回し忘れが無い | 画面の実装は全部 `android/` を変えるので、絞りが効かない。重ねた PR では push のたびに本数分動く |
| C. ラベル `ios` を付けた PR だけ自動で回す | PR の画面から操作でき、付け忘れが見える | ラベルを付けたままだと push のたびに動き、B と同じになる。外し忘れの管理が要る |
| D. 支払い上限を上げて B のまま | 運用を変えない | 学生のチームで毎月の支払いが続く。PR を重ねるほど増える |

## 結果・影響
- 良くなること: macOS の消費が PR の数と push の回数に比例しなくなる。Linux の `check.yml` と自動レビューの枠を iOS が食いつぶさない
- 悪くなること・引き受けること: PR を開いただけでは iOS のビルドが確かめられない。`android/` を変えた PR は、マージ前に手で回し、結果を PR の「確認したこと」に書く。回し忘れたときは、main への push で動く `ios.yml` が最後の網になる
- 変わるファイル・文書: `.github/workflows/ios.yml`、`docs/design-docs/adr/0057-*.md`(状態のみ)、`docs/design-docs/index.md`、`android/AGENTS.md`
