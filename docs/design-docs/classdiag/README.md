# 詳細クラス図(PlantUML)

2026-12-03 の詳細クラス図(PNG、22817×4696 px)を PlantUML に写したもの。**ここが正**で、PNG は参考。
図を直すときはこの `.puml` を直し、`make gen-classdiag` で `docs/generated/classdiag/*.svg` を作り直す(SVG は手で触らない)。

| ファイル | 中身 | 実装での対応 |
|---|---|---|
| [entities.puml](entities.puml) | エンティティ 39(継承 4 系統、関連の多重度) | `backend/src/domain/` の struct と `backend/migrations/` のテーブル |
| [dm.puml](dm.puml) | DM 31(データ管理) | `backend/src/domain/` の trait + `backend/src/infra/` の sqlx 実装 |
| [ctl-user.puml](ctl-user.puml) | 利用者向け ctl 23 + 共通 2、ctl → DM の依存 | `backend/src/app/`。public メソッド 1 本 = API 1 本 |
| [ctl-admin.puml](ctl-admin.puml) | 管理者向け ctl 15 | 同上 |
| [boundary-user.puml](boundary-user.puml) | 利用者向け画面 23 + 共通部品 2 | `android/` の Compose 画面 |
| [boundary-admin.puml](boundary-admin.puml) | 管理者向け画面 15 | `admin-web/` の React ページ |

## 写したときの注意(要確認)
- **関連の線**: PNG では関連線が束になって端点を追えないため、多重度とロール名の表記から復元した。`entities.puml` 内の `' ?` コメントが推測した箇所
- **ctl → DM の依存**: PNG からではなく、シーケンス図の写し(`docs/references/seqdiag/`)で各画面が呼ぶ DM から復元した。DM 名はクラス図の名前に揃えた(自動ログイントークンDM → ログイン情報DM、ユーザー操作ログDM → 操作履歴ログDM など。対応表は [クラス図レビュー](../classdiag-review-2026-12-03.md) C)
- **中身は忠実に写した**。戻り値 void、引数の欠落、重複メソッドなど[レビュー](../classdiag-review-2026-12-03.md)で指摘した点は直していない。直すときはレビューの番号を commit に書く

## 描き方
```bash
make gen-classdiag          # docs/generated/classdiag/*.svg
make gen-docs               # seqdiag と DB スキーマも一緒に
```
PlantUML が無いとき(Java 21 と graphviz は入っている前提):
```bash
mkdir -p ~/.local/share/plantuml
curl -sSL -o ~/.local/share/plantuml/plantuml.jar https://github.com/plantuml/plantuml/releases/latest/download/plantuml.jar
```
別の場所に置いたら `make gen-classdiag PLANTUML_JAR=<path>`。
