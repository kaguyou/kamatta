# 詳細クラス図(PlantUML)

詳細クラス図を PlantUML で書いたもの。**ここが正**。
図を直すときはこの `.puml` を直し、`make gen-classdiag` で `docs/generated/classdiag/*.svg` を作り直す(SVG は手で触らない)。

2026-12-07 に、詳細クラス図 v11 の仕様(手元の astah を作った元データ)を、シーケンス図 修正版20 と ADR-0015〜0031(その後 0033・0037・0039・0040、#79 も)の決定に合わせて作り直した(#27)。
それまでの版は 2026-12-03 の PNG から手で写したもので、名前が古く(アイデンティティ・ログイン情報・操作履歴ログなど)、関連線の一部が推測だった。

| ファイル | 中身 | 実装での対応 |
|---|---|---|
| [entities.puml](entities.puml) | エンティティ 42(継承 4 系統、関連の多重度とロール名、値の意味のメモ) | `backend/src/domain/` の struct と `backend/migrations/` のテーブル(表の定義は [ER 図](../er-diagram.md)) |
| [dm.puml](dm.puml) | DM 32(データ管理)と、DM → エンティティの依存(ADR-0015) | `backend/src/domain/` の trait + `backend/src/infra/` の sqlx 実装 |
| [ctl-user.puml](ctl-user.puml) | 利用者向け ctl 23 + 共通 2 + 定期実行 1、ctl → DM の関連(ADR-0015) | `backend/src/app/`。public メソッド 1 本 = API 1 本 |
| [ctl-admin.puml](ctl-admin.puml) | 管理者向け ctl 15 | 同上 |
| [boundary-user.puml](boundary-user.puml) | 利用者向け画面 23 + 共通部品 2、外部(Google 認証・Supabase ストレージ) | `android/` の画面 |
| [boundary-admin.puml](boundary-admin.puml) | 管理者向け画面 15 | `admin-web/` の React ページ |

## 作り方と読み方
- **メソッド**: シーケンス図(修正版20)の矢印から集めた。画面 = 利用者が押す操作(`+`)と画面の中の処理(`-`)、ctl = 画面から呼ばれる処理、DM = ctl から呼ばれる処理と SQL の実行(`-`)
- **戻り値は書いていない**(シーケンス図の戻りの矢印は値の名前だけで型が決まっていないため。前の版の `: void` は誤りだったので外した)。引数の型はエンティティの型にそろえた(状態・種別などの番号は int、複数は `[]`)。「入力内容」「条件」など、シーケンス図で中身が分かれていないものは String のまま。`IDトークンを検証する` は、シーケンス図に書いてある署名・有効期限・発行先が検証で見る項目なので、引数を IDトークン にした
- **クラスの別名**(`as E03` など)は機械的に振った番号。図には日本語名が出る。関連を読むときは、ファイル上部のクラス宣言で番号と名前を対応させる
- **ctl の図**: 枠 1 つが ctl 1 つと、それが呼び出す DM。1 つの DM の箱に線を集めると重なって読めないので、同じ DM を呼び出す ctl の数だけ描いている(同じ名前なら同じ 1 つのクラス)
- **DM の名前**: 「イベント参加申請DM」はエンティティ名を「イベント参加」に変えたあとも、DM の名前が決まっていないので残している(ADR-0024)

## 描き方
```bash
make gen-classdiag          # docs/generated/classdiag/*.svg
make gen-docs               # seqdiag と DB スキーマも一緒に
```
PlantUML が無いとき(Java 21 と graphviz は入っている前提):
```bash
mkdir -p ~/.local/share/plantuml
curl -sSL -o ~/.local/share/plantuml/plantuml.jar https://github.com/plantuml/plantuml/releases/download/v1.2026.10/plantuml-1.2026.10.jar   # CI と同じ版
```
別の場所に置いたら `make gen-classdiag PLANTUML_JAR=<path>`。

## 文字がつぶれるとき
PlantUML は文字の幅を、SVG を作った環境のフォントで測って SVG に書き込む。日本語フォントの無い環境(CI のコンテナなど)で作ると、
幅が狭く測られ、見る側で文字が詰まって重なる。`make lint-repo`(`scripts/check-svg-text.py`)がこれを見つけて落とす。
落ちたら、日本語フォントのある環境(`fc-list :lang=ja` で 1 つ以上出る)で `make gen-classdiag` を回し直す。
