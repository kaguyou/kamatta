# ユーザー操作ログの操作種別

ユーザー操作ログ(`user_operation_logs`)の 1 行は、「誰が(ユーザーID)・いつ(ユーザー操作日時)・何をしたか(ユーザー操作種別)・詳しく(ユーザー操作内容)」を表す。
この文書は、実装で使う `user_operation_logs.operation` の番号を一覧にしたもの(管理者側の [admin-operation-log-targets.md](admin-operation-log-targets.md) と対になる)。

## 一覧

| 種別 | 操作 | 画面 | 備考 |
|---|---|---|---|
| 1 | ログイン | sd01 | Google でログイン成功時に記録(sd01-31) |
| 2 | 自動ログイン | sd01 | 自動ログイントークン確認で利用中だったときに記録(sd01-9) |
| 3 | アカウント新規登録 | sd02 | 初回登録(sd02-27)および削除後の新世代登録(sd02-91、`operation_detail = "new_generation"`)で記録 |
| 4 | アカウント復活 | sd02 | 削除後 30 日以内のアカウント復活時に記録(sd02-91) |
| 5 | ログアウト | sd23 | ログアウト時に記録(sd23-41) |
| 6 | アカウント削除 | sd23 | アカウント論理削除時に記録(sd23-105) |
| 7 | 混雑状況の選択 | sd13 | 共有施設の混雑状況を選択・上書きしたときに記録(sd13-21、`operation_detail = "facility_id=<ID>,level=<1..3>"`) |
| 8 | 施設利用予定の投稿 | sd14 | 施設利用予定を登録したときに記録(sd14-22、`operation_detail = "use_plan_id=<ID>,facility_id=<ID>"`) |

以降の番号(新規登録・投稿作成・コメント・通報など)は、各画面を実装するときに追記する。

## 決めごと

- **番号と実装を一致させる。** Rust の `backend/src/domain/user_operation_log.rs` の `UserOperation` と番号を揃える
- **ユーザーID は必ず入れる(NULL 不可)。** マイグレーション 0005 で `user_id NOT NULL` を付けている
- **一度割り当てた番号は変えない。** 既存のログ行と意味がずれるため、新しい操作は末尾に足す
- **操作内容(`operation_detail`)は任意。** 補助情報があるときだけ入れ、不要なら `NULL` にする
