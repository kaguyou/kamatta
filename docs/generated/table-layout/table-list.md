<!-- 自動生成。手で編集しない。元は docs/design-docs/er-diagram.md。再生成: make gen-docs -->
# テーブル一覧

テーブル 44、列 249。名前を押すと、[テーブルレイアウト](table-layout.md)の詳細に移る。

## アカウント・管理

| No. | テーブル名 | 物理名 | 列数 | 主キー | 説明 |
|---:|---|---|---:|---|---|
| 1 | [Googleアカウント](table-layout.md#google_accounts) | `google_accounts` | 5 | GoogleアカウントID | ログインに使う大学のGoogleアカウント。利用停止の状態もここに持つ |
| 2 | [ユーザー](table-layout.md#users) | `users` | 9 | ユーザーID | アプリの利用者(学生・教職員)。退会後の再登録は世代番号で区別する |
| 3 | [プロフィール](table-layout.md#profiles) | `profiles` | 9 | ユーザーID | ユーザーの表示名・学科・自己紹介などの公開情報 |
| 4 | [所属学科](table-layout.md#departments) | `departments` | 3 | 学科ID | カレッジと学科の一覧 |
| 5 | [自動ログイントークン](table-layout.md#auto_login_tokens) | `auto_login_tokens` | 5 | トークンのハッシュ | 次回から自動でログインするための情報(ユーザー・管理者共通) |
| 6 | [ユーザー操作ログ](table-layout.md#user_operation_logs) | `user_operation_logs` | 5 | ユーザー操作ログID | ユーザーが行った操作の記録 |
| 7 | [管理者](table-layout.md#admins) | `admins` | 8 | 管理者ID | 管理画面を使う管理者 |
| 8 | [管理者操作ログ](table-layout.md#admin_operation_logs) | `admin_operation_logs` | 6 | 管理者操作ログID | 管理者が行った操作の記録 |
| 9 | [管理操作権限申請](table-layout.md#admin_operation_permission_requests) | `admin_operation_permission_requests` | 8 | 申請ID | 管理者の追加・停止の申請 |
| 10 | [申請承認記録](table-layout.md#request_approvals) | `request_approvals` | 3 | 承認者ID・申請ID | 管理者の追加・停止の申請を、だれがいつ承認したか |

## つながり・通知・個人の記録

| No. | テーブル名 | 物理名 | 列数 | 主キー | 説明 |
|---:|---|---|---:|---|---|
| 11 | [フォロー](table-layout.md#follows) | `follows` | 5 | フォローされる人ID・フォローする人ID | だれがだれをフォローしているか |
| 12 | [相手別通知設定](table-layout.md#user_notification_settings) | `user_notification_settings` | 3 | 通知対象ユーザーID・設定した人ID | 特定の相手の投稿・イベントの通知を受け取る設定 |
| 13 | [通知種別設定](table-layout.md#notification_type_settings) | `notification_type_settings` | 2 | ユーザーID・通知種別 | オフにした通知の種類(行があればオフ、無ければオン) |
| 14 | [通知](table-layout.md#notifications) | `notifications` | 9 | 通知ID | ユーザーに届いた通知 |
| 15 | [検索履歴](table-layout.md#search_histories) | `search_histories` | 3 | ユーザーID・キーワード | ユーザーが検索した言葉の履歴 |
| 16 | [ユーザー予定](table-layout.md#user_schedules) | `user_schedules` | 11 | 予定ID | ユーザーが自分で登録したカレンダーの予定 |

## ダイレクトメッセージ

| No. | テーブル名 | 物理名 | 列数 | 主キー | 説明 |
|---:|---|---|---:|---|---|
| 17 | [ダイレクトメッセージルーム](table-layout.md#direct_message_rooms) | `direct_message_rooms` | 5 | ダイレクトメッセージルームID | 2人で行うダイレクトメッセージの部屋 |
| 18 | [ダイレクトメッセージ](table-layout.md#direct_messages) | `direct_messages` | 8 | ダイレクトメッセージID | 部屋の中で送られたメッセージ |
| 19 | [ダイレクトメッセージの写真・動画](table-layout.md#direct_message_media_files) | `direct_message_media_files` | 4 | ダイレクトメッセージID・ファイル表示順 | メッセージに付けた写真・動画 |

## 投稿

| No. | テーブル名 | 物理名 | 列数 | 主キー | 説明 |
|---:|---|---|---:|---|---|
| 20 | [投稿](table-layout.md#posts) | `posts` | 14 | 投稿ID | ユーザーの投稿。返信と下書きも含む |
| 21 | [投稿の写真・動画](table-layout.md#post_media_files) | `post_media_files` | 4 | 投稿ID・ファイル表示順 | 投稿に付けた写真・動画 |
| 22 | [アンケート選択肢](table-layout.md#poll_options) | `poll_options` | 3 | 投稿ID・選択肢表示順 | 投稿に付けたアンケートの選択肢 |
| 23 | [アンケート投票](table-layout.md#poll_votes) | `poll_votes` | 6 | ユーザーID・投稿ID | アンケートへの投票 |
| 24 | [投稿いいね](table-layout.md#post_likes) | `post_likes` | 5 | ユーザーID・投稿ID | 投稿に付けられたいいね |
| 25 | [投稿共有](table-layout.md#post_shares) | `post_shares` | 5 | ユーザーID・投稿ID | 投稿の共有 |
| 26 | [投稿公開先](table-layout.md#post_visibility_targets) | `post_visibility_targets` | 2 | 投稿ID・学科ID | 投稿を「選んだ学科だけ」に公開するときの学科 |

## イベント

| No. | テーブル名 | 物理名 | 列数 | 主キー | 説明 |
|---:|---|---|---:|---|---|
| 27 | [イベント](table-layout.md#events) | `events` | 24 | イベントID | ユーザーが主催するイベント |
| 28 | [イベント参加](table-layout.md#event_participations) | `event_participations` | 6 | ユーザーID・イベントID | イベントへの参加・取り消し |
| 29 | [イベントお知らせ](table-layout.md#event_announcements) | `event_announcements` | 7 | お知らせID | イベントについて出されたお知らせ |
| 30 | [イベント質問](table-layout.md#event_questions) | `event_questions` | 8 | 質問ID | イベントへの質問と、その返信 |
| 31 | [イベントいいね](table-layout.md#event_likes) | `event_likes` | 5 | ユーザーID・イベントID | イベントに付けられたいいね |
| 32 | [イベント共有](table-layout.md#event_shares) | `event_shares` | 5 | ユーザーID・イベントID | イベントの共有 |
| 33 | [イベント公開先](table-layout.md#event_visibility_targets) | `event_visibility_targets` | 2 | イベントID・学科ID | イベントを「選んだ学科だけ」に公開するときの学科 |

## 施設

| No. | テーブル名 | 物理名 | 列数 | 主キー | 説明 |
|---:|---|---|---:|---|---|
| 34 | [建物](table-layout.md#buildings) | `buildings` | 3 | 建物ID | 学内の建物 |
| 35 | [階](table-layout.md#floors) | `floors` | 2 | 建物ID・階数 | 建物ごとの階 |
| 36 | [施設](table-layout.md#facilities) | `facilities` | 5 | 施設ID | 部屋・屋外の場所・共有施設など、学内の場所 |
| 37 | [施設利用予定](table-layout.md#facility_use_plans) | `facility_use_plans` | 9 | 施設利用予定ID | 部屋や屋外の場所を、いつ使うかの予定 |
| 38 | [混雑度状況](table-layout.md#congestion_statuses) | `congestion_statuses` | 6 | 施設ID・ユーザーID | 共有施設の混み具合(ユーザーが選んだもの) |

## 通報

| No. | テーブル名 | 物理名 | 列数 | 主キー | 説明 |
|---:|---|---|---:|---|---|
| 39 | [通報](table-layout.md#reports) | `reports` | 7 | 通報ID | 通報に共通する内容(通報者・理由・処理状況) |
| 40 | [投稿通報](table-layout.md#post_reports) | `post_reports` | 2 | 通報ID | どの投稿への通報か |
| 41 | [イベント通報](table-layout.md#event_reports) | `event_reports` | 2 | 通報ID | どのイベントへの通報か |
| 42 | [ユーザー通報](table-layout.md#user_reports) | `user_reports` | 2 | 通報ID | どのユーザーへの通報か |
| 43 | [質問通報](table-layout.md#question_reports) | `question_reports` | 2 | 通報ID | どのイベント質問への通報か |
| 44 | [ダイレクトメッセージ通報](table-layout.md#direct_message_reports) | `direct_message_reports` | 2 | 通報ID | どのダイレクトメッセージへの通報か |
