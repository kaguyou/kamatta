# 設計文書 索引

| 文書 | 何が書いてあるか |
|---|---|
| [core-beliefs.md](core-beliefs.md) | 判断に迷ったときの基準。迷ったらここ |
| [adr/](adr/) | 設計判断の記録。1 判断 1 ファイル、番号順 |
| [classdiag/](classdiag/README.md) | 詳細クラス図の PlantUML(**正**)。エンティティ 39・DM 31・ctl 40・画面 42。描画は `make gen-classdiag` → `docs/generated/classdiag/` |
| [classdiag-review-2026-12-03.md](classdiag-review-2026-12-03.md) | 詳細クラス図(4 層・36 エンティティ)のレビュー。DM の戻り値・引数の欠落、重複メソッド、主キーの欠落、シーケンス図との食い違いと実装への対応表 |
| [seqdiag-review-2026-12-03.md](seqdiag-review-2026-12-03.md) | シーケンス図(修正版15)のレビュー。約束にすべき決め(A)、図の直し方(B)、11/28 修正一覧との照合(C)、未決の質問(D) |
| [../../ARCHITECTURE.md](../../ARCHITECTURE.md) | 全体の地図(設計文書の親) |

## ADR 一覧(新しいものを上に追記)
| 番号 | 題名 | 状態 | 日付 |
|---|---|---|---|
| 0008 | [管理者(教職員)の学内アカウントも g.neec.ac.jp で共通にする](adr/0008-管理者も学内アカウントはg.neec.ac.jpで共通にする.md) | 採用 | 2026-12-03 |
| 0007 | [学生の学内アカウントは Google の hd = g.neec.ac.jp で判定する](adr/0007-学生の学内アカウントはg.neec.ac.jpで判定する.md) | 採用 | 2026-12-03 |
| 0006 | [Android の画面は提供された XML レイアウトで作る](adr/0006-Androidの画面は提供されたXMLレイアウトで作る.md) | 採用(試作で検証中。ADR-0003 の Compose を上書き) | 2026-12-03 |
| 0005 | [API は Cloud Run、DB は Supabase に置く](adr/0005-APIはCloud-Run・DBはSupabaseに置く.md) | 採用 | 2026-12-02 |
| 0004 | [リポジトリは 3 サブプロジェクトのモノレポにする](adr/0004-リポジトリは3サブプロジェクトのモノレポにする.md) | 採用 | 2026-12-02 |
| 0003 | [技術スタックは Rust・Kotlin・TypeScript にする](adr/0003-技術スタックはRust・Kotlin・TypeScriptにする.md) | 採用 | 2026-12-02 |
| 0002 | [完了の判定は make check に一本化する](adr/0002-完了の判定はmake-checkに一本化する.md) | 採用 | 2026-12-02 |
| 0001 | [設計判断は ADR で残す](adr/0001-設計判断はADRで残す.md) | 採用 | 2026-12-02 |

## 書くときのルール
- 設計の「なぜ」は ADR へ。「どう動くか」は ARCHITECTURE.md へ
- ADR は過去を書き換えない。覆すときは新しい ADR で「置き換え」と書く
- 文書を増やしたらこの索引に 1 行足す
