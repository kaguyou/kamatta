# ADR-0065: 管理者追加申請の対象内容は target_detail に JSON で保存する

- 状態: 採用
- 日付: 2026-12-17
- 関係する計画: docs/exec-plans/completed/2026-12-17-管理者のアカウント(sd24・sd29〜35).md

## 背景
管理者の追加申請(sd31)は、2 名の承認が揃った時点でシステムが自動で `admins` 表に行を登録する(sd33・`product-specs/管理者.md`)。
一方、管理者の停止申請(sd30)では ADR-0042 で追加した `target_admin_id` で停止対象を特定できるが、追加申請の時点では対象の管理者行がまだ存在しないため、`target_admin_id` は NULL であり、追加する管理者の名前(`admin_name`)とメールアドレス(`admin_email`)は `admin_operation_permission_requests.target_detail`(VARCHAR(500)) に保持する必要がある。
自由書式の文字列(例: `"名前 <email>"`)で保存すると、名前に記号や空白が含まれたときに sd33 の自動実行時に安全に分解できない。

## 決めたこと
- 管理者アカウント作成の申請(`requested_operation = 1`)では、`admin_operation_permission_requests.target_detail` に `{"admin_name":"...","admin_email":"..."}` の JSON 文字列を保存する。
- 管理者アカウント停止の申請(`requested_operation = 2`)では、実行対象はこれまでどおり `target_admin_id`(ADR-0042)を使い、`target_detail` には一覧表示用の対象情報(`"<名前> (<メールアドレス>)"`)を保存する。
- `domain` 層は JSON 文字列を直接扱わず型付きの構造体(`AddAdminTarget`)だけを持ち、JSON との変換は `infra` 層(`pg_permission_requests`)で行う(ADR-0059)。

## 検討した選択肢
| 選択肢 | 利点 | 欠点 |
|---|---|---|
| `target_detail` に JSON を保存する(採用) | 既存のテーブル定義・マイグレーションを変えずに名前とメールアドレスを曖昧さなく復元できる(`admin_name` 最大 100 文字 + `admin_email` 最大 255 文字で 500 文字に収まる) | SQL 単体でメールアドレス列として索引を張れない |
| `admin_operation_permission_requests` に `target_admin_name` / `target_admin_email` 列を足す | 列単位で型と NOT NULL を持てる | 停止申請では空になる列が増え、マイグレーションと ER 図・クラス図の変更が要る |
| 自由書式の文字列を区切り文字で分解する | 見た目が短い | 名前に区切り文字が入ると壊れる |

## 結果・影響
- 良くなること: 追加申請の 2 人目承認時(sd33)に、名前に記号や空白が含まれていても確実に `admins` へ登録できる。スキーマ変更も不要。
- 引き受けること: `target_detail` の JSON 形式を変える場合は既存行との互換性を保つ必要がある。API 応答では分解済みの `target_admin_name` / `target_admin_email` も返し、admin-web に JSON パースをさせない。
- 変わるファイル・文書: `backend/src/domain/permission_request.rs`、`backend/src/infra/pg_permission_requests.rs`
