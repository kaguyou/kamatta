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
| 9 | 投稿の作成 | sd04 | 投稿の公開(新規作成・下書き公開)時に記録(sd04-47、`operation_detail = "post_id=<ID>"`) |
| 10 | コメントの作成 | sd05 | 投稿へのコメント作成時に記録(sd05-19、`operation_detail = "post_id=<ID>,reply_to_id=<親ID>"`) |
| 11 | 投稿のいいね・取り消し | sd39 | 投稿・コメントへのいいね/取り消し時に記録(sd39-14、`operation_detail = "like:post_id=<ID>"` / `"unlike:post_id=<ID>"`) |
| 12 | 投稿の共有・取り消し | sd39 | 投稿・コメントの共有/取り消し時に記録(sd39-31、`operation_detail = "share:post_id=<ID>"` / `"unshare:post_id=<ID>"`) |
| 13 | アンケートへの投票 | sd39 | アンケート投票の登録成功時に記録(sd39-40、`operation_detail = "post_id=<ID>,sort_order=<順>"`) |
| 14 | 投稿の削除 | sd41 | 本人による投稿・コメントの論理削除時に記録(sd41-20、`operation_detail = "post_id=<ID>"`) |
| 15 | 投稿の編集 | sd19 | 本人による公開済み投稿本文の編集時に記録(sd19-32、`operation_detail = "post_id=<ID>"`) |
| 16 | プロフィールの編集 | sd20 | プロフィール更新時に記録(sd20-24) |
| 17 | フォロー・解除 | sd21・sd22 | ユーザーのフォロー登録・解除時に記録(sd21-43・sd22-39、`operation_detail = "follow:user_id=<ID>"` / `"unfollow:user_id=<ID>"`) |
| 18 | 相手別通知設定の切り替え | sd22 | 相手別通知(ベル)のオン・オフ切り替え時に記録(sd22-50、`operation_detail = "on:user_id=<ID>"` / `"off:user_id=<ID>"`) |
| 19 | 通報の作成 | sd06 | 投稿・ユーザー・イベント・質問・DM の通報登録時に記録(sd06-24、`operation_detail = "report_id=<ID>,target_type=<種別>,target_id=<ID>,reason=<1..7>"`) |
| 25 | イベントの投稿 | sd09 | イベントの新規投稿時に記録(sd09-45、`operation_detail = "event_id=<ID>"`) |
| 26 | イベントの編集 | sd09 | イベントの編集更新時に記録(sd09-62、`operation_detail = "event_id=<ID>"`) |
| 27 | イベントの中止 | sd08 | 主催者によるイベント中止時に記録(sd08-159、`operation_detail = "event_id=<ID>"`) |
| 28 | イベントの削除 | sd40 | 主催者によるイベント論理削除時に記録(sd40-33、`operation_detail = "event_id=<ID>"`) |
| 29 | イベントへの参加・取り消し | sd08 | イベントへの参加登録・取り消し時に記録(sd08-43・62、`operation_detail = "join:event_id=<ID>"` / `"cancel:event_id=<ID>"`) |
| 30 | イベントのいいね・取り消し | sd07 | イベントへのいいね/取り消し時に記録(sd07-53、`operation_detail = "like:event_id=<ID>"` / `"unlike:event_id=<ID>"`) |
| 31 | イベントの共有・取り消し | sd07 | イベントの共有/取り消し時に記録(sd07-70、`operation_detail = "share:event_id=<ID>"` / `"unshare:event_id=<ID>"`) |
| 32 | イベントお知らせの投稿 | sd08 | 主催者によるお知らせ投稿時に記録(sd08-80、`operation_detail = "announcement_id=<ID>,event_id=<ID>"`) |
| 33 | イベント質問・返信の投稿 | sd08 | 質問または返信の投稿時に記録(sd08-99・120、`operation_detail = "question_id=<ID>,event_id=<ID>"` / `"question_id=<ID>,reply_to_id=<親ID>,event_id=<ID>"`) |
| 34 | イベント質問・返信の削除 | sd08 | 本人または主催者による質問・返信の論理削除時に記録(sd08-135、`operation_detail = "question_id=<ID>,event_id=<ID>"`) |
| 35 | 予定の追加 | sd12 | 個人予定を新規追加したときに記録(sd12-23、`operation_detail = "schedule_id=<ID>"`) |
| 36 | 予定の編集 | sd12 | 個人予定を更新したときに記録(sd12-23、`operation_detail = "schedule_id=<ID>"`) |
| 37 | 予定の削除 | sd11 | 個人予定を削除したときに記録(sd11-46、`operation_detail = "schedule_id=<ID>"`) |
| 45 | ダイレクトメッセージの送信 | sd18 | DM のメッセージ送信成功時に記録(sd18-27、`operation_detail = "room_id=<ルームID>,message_id=<メッセージID>"`) |

以降の番号(新規登録・投稿作成・コメント・通報など)は、各画面を実装するときに追記する。
- 2026-12-17 に並行して実装した回には、番号を範囲で割り当てた(15〜24 ソーシャル S3、25〜34 イベント S4、35〜44 カレンダー S5、45〜54 検索・DM S6)。表の 14 の次が 35 なのはこのため。各回は自分の範囲の先頭から使う

## 決めごと

- **番号と実装を一致させる。** Rust の `backend/src/domain/user_operation_log.rs` の `UserOperation` と番号を揃える
- **ユーザーID は必ず入れる(NULL 不可)。** マイグレーション 0005 で `user_id NOT NULL` を付けている
- **一度割り当てた番号は変えない。** 既存のログ行と意味がずれるため、新しい操作は末尾に足す
- **操作内容(`operation_detail`)は任意。** 補助情報があるときだけ入れ、不要なら `NULL` にする
- **ログ閲覧(sd29)の「対象」は操作内容から読み取る。** `backend/src/domain/user_operation_log.rs` の `user_log_target` が、上の表の書き方の操作内容から対象の種類(`post`・`event`・`user`・`facility`・`facility_use_plan`・`question`・`direct_message`・`schedule`)と ID を読み取り、一覧の応答の `target_type`・`target_id` に入れる。操作内容の書き方を変えたら、この関数とテストも直す
