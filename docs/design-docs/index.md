# 設計文書 索引

| 文書 | 何が書いてあるか |
|---|---|
| [core-beliefs.md](core-beliefs.md) | 判断に迷ったときの基準。迷ったらここ |
| [adr/](adr/) | 技術・設計判断の記録(仕様の決定は product-specs)。1 判断 1 ファイル、番号順 |
| [classdiag/](classdiag/README.md) | 詳細クラス図の PlantUML(**正**)。エンティティ 42・DM 32・ctl 41・画面 40。描画は `make gen-classdiag` → `docs/generated/classdiag/` |
| [er-diagram.md](er-diagram.md) | ER 図(**正**)。表 44 の列・型・キー・制約を Mermaid の図と表で。migrations(#28)の元 |
| [テーブル一覧](../generated/table-layout/table-list.md)・[テーブルレイアウト](../generated/table-layout/table-layout.md) | ER 図から自動で作った、表の一覧と表ごとの列の詳細(手で直さない) |
| [admin-web-design-map.md](admin-web-design-map.md) | 管理 Web の画面・状態と、デザイン(P2-Admin-*)の対応表。合わせた/一部と、違うところの理由 |
| [admin-operation-log-targets.md](admin-operation-log-targets.md) | 管理者操作ログの操作種別(1〜13)と、それぞれの対象(どの表の ID を入れるか)。シーケンス図の記録の場面から洗い出した |
| [user-operation-types.md](user-operation-types.md) | ユーザー操作ログの操作種別(`user_operation_logs.operation`)の番号一覧。sd01 から順に実装と揃えて追記する |
| [reviews/classdiag-review-2026-12-03.md](reviews/classdiag-review-2026-12-03.md) | 詳細クラス図(4 層・36 エンティティ)のレビュー。DM の戻り値・引数の欠落、重複メソッド、主キーの欠落、シーケンス図との食い違いと実装への対応表 |
| [reviews/seqdiag-review-2026-12-03.md](reviews/seqdiag-review-2026-12-03.md) | シーケンス図(修正版15)のレビュー。約束にすべき決め(A)、図の直し方(B)、11/28 修正一覧との照合(C)、未決の質問(D) |
| [../../ARCHITECTURE.md](../../ARCHITECTURE.md) | 全体の地図(設計文書の親) |

## ADR の一覧
- 一覧は [adr/](adr/) のフォルダそのもの。ファイル名が「番号-題名」、各 ADR の「- 状態:」の行が今の状態、「- 日付:」の行が日付。**ここに表は置かない**(どの PR も表の同じ所に行を足して競合したため。ADR-0120)
- 表で見たいときは `make adr-list`(番号・題名・状態・日付を ADR のファイルから読んで、新しい順に出す)
- 状態の行は「採用」「置き換え」「却下」「product-specs に移した」のどれかで始める。1 行目の「# ADR-番号: 題名」・日付の行・番号の重なりと合わせて `make lint-repo`(`scripts/check-adr-index.sh`)が見る

## product-specs に移した ADR(ADR-0038)
仕様の決定だった ADR は、今の仕様を `docs/product-specs/` に書き直した。旧 ADR は履歴として残す(本文は変えず、状態の行に移し先を書いた)。今の仕様は右の列を見る。

| 移し先 | 移した ADR |
|---|---|
| [アカウントと設定](../product-specs/アカウントと設定.md) | 0007、0008、0022、0026 |
| [通知](../product-specs/通知.md) | 0013、0018、0019、0020、0027 |
| [イベント](../product-specs/イベント.md) | 0014、0021、0023、0024、0025、0028、0030、0031 |
| [予定](../product-specs/予定.md) | 0029 |
| [通報](../product-specs/通報.md) | 0037 |

## 書くときのルール
- ADR は**技術・設計の判断だけ**(覆すと作り直しが大きい、技術の選択肢を比べた)。画面・機能の仕様の決定は `docs/product-specs/` に書き換え可能な形で書く(ADR-0038)
- 設計の「なぜ」は ADR へ。「どう動くか」は ARCHITECTURE.md へ
- ADR は過去を書き換えない。覆すときは新しい ADR で「置き換え」と書く。古い ADR の状態の行は、置き換え・却下・product-specs へ移したときだけ書き換えてよい(ADR-0006・0028 と同じ扱い)
- 状態は「採用」で書いて PR に出す。人がマージしたら決まり。決めないならマージせずに閉じる(ADR-0054)。状態の行が上の 4 つのどれでも始まらないと `make lint-repo` が落ちる
- ADR を足しても、この索引は直さない(ADR-0120)。ADR 以外の文書を増やしたら、上の表に 1 行足す
