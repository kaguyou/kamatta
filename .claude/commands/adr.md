---
description: ADR を新規作成する
argument-hint: <決めたこと>
---

0. 技術・設計の判断か確かめる。画面・機能の仕様の決定なら ADR にせず、`docs/product-specs/` の該当ファイルを書き換える(ADR-0038)。そう伝えて止まる
1. `docs/design-docs/adr/` の最大番号 +1 を採番する
2. `0000-テンプレート.md` を元に `NNNN-$ARGUMENTS.md` を作る。状態は「採用」(人がマージしたら決まり。ADR-0054)、日付は今日
3. 背景・決めたこと・選択肢・影響を、今の会話の文脈から埋める
4. `docs/design-docs/index.md` は直さない(一覧は `adr/` のフォルダで、表は `make adr-list` が作る。ADR-0120)。`make lint-repo` で題名・状態・日付の行が通るかを見る
5. 作ったファイルのパスだけ報告する
