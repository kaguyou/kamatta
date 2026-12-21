<!-- 自動生成。手で編集しない。元は docs/design-docs/er-diagram.md。再生成: make gen-docs -->
# テーブルレイアウト

全体の一覧は [テーブル一覧](table-list.md)。

- **データ型**: DB(PostgreSQL)の型。ER 図の INT は、自動採番の ID とそれを指す列が BIGINT、ほかは INTEGER。TIMESTAMP は TIMESTAMPTZ(時差つき)
- **必須**: ○ = 空(NULL)にできない
- **キー**: PK = 主キー、FK = 外部キー。PK が 2 行以上ある表は、その組み合わせが主キー(複合キー)

## アカウント・管理

<a id="google_accounts"></a>

### 1. Googleアカウント(`google_accounts`)

ログインに使う大学のGoogleアカウント。利用停止の状態もここに持つ。

| No. | 列名 | 物理名 | データ型 | 必須 | キー | 初期値 | 参照先 | 備考 |
|---:|---|---|---|:-:|:-:|---|---|---|
| 1 | GoogleアカウントID | `google_account_id` | BIGINT | ○ | PK | 自動採番 |  |  |
| 2 | Google識別子 | `google_sub` | VARCHAR(255) | ○ |  |  |  | 前後の空白(半角・全角スペース、タブ、改行)を除いて 1 文字以上 |
| 3 | Googleメールアドレス | `google_email` | VARCHAR(255) | ○ |  |  |  | 小文字で @ を 1 つ含む(ドメインはログインで決めるので固定しない: ADR-0008) |
| 4 | ユーザー状態 | `user_status` | INTEGER | ○ |  | 1 |  | 1=利用中、2=利用停止中(削除は ユーザー の削除フラグで持つ) |
| 5 | 停止理由 | `suspend_reason` | VARCHAR(500) |  |  |  |  |  |
| 6 | 停止日時 | `suspended_at` | TIMESTAMPTZ |  |  |  |  |  |

**重複禁止(主キーのほか)**

- Google識別子(`ak_google_accounts_sub`)

**列どうしの決まり**

- ユーザー状態が 2(利用停止中)なら 停止理由 と 停止日時 が入り、1(利用中)なら空

**このテーブルを参照しているテーブル**: [ユーザー](#users)、[管理者](#admins)

[一覧へ戻る](table-list.md)

<a id="users"></a>

### 2. ユーザー(`users`)

アプリの利用者(学生・教職員)。退会後の再登録は世代番号で区別する。

| No. | 列名 | 物理名 | データ型 | 必須 | キー | 初期値 | 参照先 | 備考 |
|---:|---|---|---|:-:|:-:|---|---|---|
| 1 | ユーザーID | `user_id` | BIGINT | ○ | PK | 自動採番 |  |  |
| 2 | GoogleアカウントID | `google_account_id` | BIGINT | ○ | FK |  | [Googleアカウント](#google_accounts).GoogleアカウントID |  |
| 3 | 世代番号 | `generation` | INTEGER | ○ |  |  |  |  |
| 4 | 区分 | `user_type` | INTEGER | ○ |  |  |  | 1=学生、2=教職員 |
| 5 | 学籍番号 | `student_number` | VARCHAR(20) |  |  |  |  | 英小文字 1 文字・数字 3 文字・英小文字 1 文字・数字 4 文字(例 a024c0001)。メールアドレスの @ より前から取る |
| 6 | 通知オン | `notify_on` | BOOLEAN | ○ |  |  |  |  |
| 7 | ユーザー登録日時 | `created_at` | TIMESTAMPTZ | ○ |  |  |  |  |
| 8 | 削除フラグ | `is_deleted` | BOOLEAN | ○ |  | FALSE |  |  |
| 9 | 削除日時 | `deleted_at` | TIMESTAMPTZ |  |  |  |  |  |

**重複禁止(主キーのほか)**

- GoogleアカウントID・世代番号(`ak_users_google_account_generation`)

**列どうしの決まり**

- 区分が 1(学生)なら 学籍番号 が入り、2(教職員)なら空
- 削除フラグが真なら 削除日時 が入り、偽なら空

**このテーブルを参照しているテーブル**: [プロフィール](#profiles)、[自動ログイントークン](#auto_login_tokens)、[ユーザー操作ログ](#user_operation_logs)、[フォロー](#follows)、[相手別通知設定](#user_notification_settings)、[通知種別設定](#notification_type_settings)、[通知](#notifications)、[検索履歴](#search_histories)、[ユーザー予定](#user_schedules)、[ダイレクトメッセージルーム](#direct_message_rooms)、[ダイレクトメッセージ](#direct_messages)、[投稿](#posts)、[アンケート投票](#poll_votes)、[投稿いいね](#post_likes)、[投稿共有](#post_shares)、[イベント](#events)、[イベント参加](#event_participations)、[イベントお知らせ](#event_announcements)、[イベント質問](#event_questions)、[イベントいいね](#event_likes)、[イベント共有](#event_shares)、[施設利用予定](#facility_use_plans)、[混雑度状況](#congestion_statuses)、[通報](#reports)、[ユーザー通報](#user_reports)

[一覧へ戻る](table-list.md)

<a id="profiles"></a>

### 3. プロフィール(`profiles`)

ユーザーの表示名・学科・自己紹介などの公開情報。

| No. | 列名 | 物理名 | データ型 | 必須 | キー | 初期値 | 参照先 | 備考 |
|---:|---|---|---|:-:|:-:|---|---|---|
| 1 | ユーザーID | `user_id` | BIGINT | ○ | PK・FK |  | [ユーザー](#users).ユーザーID |  |
| 2 | 学科ID | `department_id` | BIGINT |  | FK |  | [所属学科](#departments).学科ID |  |
| 3 | 表示名 | `display_name` | VARCHAR(100) | ○ |  |  |  | 前後の空白(半角・全角スペース、タブ、改行)を除いて 1 文字以上 |
| 4 | 学年 | `grade` | INTEGER |  |  |  |  | 1 以上(教職員と、まだ選んでいない人は空) |
| 5 | 自己紹介 | `bio` | VARCHAR(200) |  |  |  |  |  |
| 6 | アイコン画像アドレス | `icon_url` | VARCHAR(500) |  |  |  |  |  |
| 7 | ヘッダー画像アドレス | `header_url` | VARCHAR(500) |  |  |  |  |  |
| 8 | フォロー数 | `following_count` | INTEGER | ○ |  | 0 |  | 0 以上 |
| 9 | フォロワー数 | `follower_count` | INTEGER | ○ |  | 0 |  | 0 以上 |

[一覧へ戻る](table-list.md)

<a id="departments"></a>

### 4. 所属学科(`departments`)

カレッジと学科の一覧。

| No. | 列名 | 物理名 | データ型 | 必須 | キー | 初期値 | 参照先 | 備考 |
|---:|---|---|---|:-:|:-:|---|---|---|
| 1 | 学科ID | `department_id` | BIGINT | ○ | PK | 自動採番 |  |  |
| 2 | カレッジ | `college` | VARCHAR(100) | ○ |  |  |  | 前後の空白(半角・全角スペース、タブ、改行)を除いて 1 文字以上 |
| 3 | 学科 | `department_name` | VARCHAR(100) | ○ |  |  |  | 前後の空白(半角・全角スペース、タブ、改行)を除いて 1 文字以上 |

**重複禁止(主キーのほか)**

- カレッジ・学科(`ak_departments_name`)

**このテーブルを参照しているテーブル**: [プロフィール](#profiles)、[投稿公開先](#post_visibility_targets)、[イベント公開先](#event_visibility_targets)

[一覧へ戻る](table-list.md)

<a id="auto_login_tokens"></a>

### 5. 自動ログイントークン(`auto_login_tokens`)

次回から自動でログインするための情報(ユーザー・管理者共通)。

| No. | 列名 | 物理名 | データ型 | 必須 | キー | 初期値 | 参照先 | 備考 |
|---:|---|---|---|:-:|:-:|---|---|---|
| 1 | トークンのハッシュ | `token_hash` | CHAR(64) | ○ | PK |  |  |  |
| 2 | ユーザーID | `user_id` | BIGINT |  | FK |  | [ユーザー](#users).ユーザーID |  |
| 3 | 管理者ID | `admin_id` | BIGINT |  | FK |  | [管理者](#admins).管理者ID |  |
| 4 | ログイン日時 | `logged_in_at` | TIMESTAMPTZ | ○ |  |  |  |  |
| 5 | 有効期限 | `expires_at` | TIMESTAMPTZ | ○ |  |  |  |  |

**列どうしの決まり**

- ユーザーID と 管理者ID の **どちらか片方だけ** が入る
- 有効期限 は ログイン日時 より後
- トークンのハッシュ は 16 進(小文字の 0〜9・a〜f)64 文字

[一覧へ戻る](table-list.md)

<a id="user_operation_logs"></a>

### 6. ユーザー操作ログ(`user_operation_logs`)

ユーザーが行った操作の記録。

| No. | 列名 | 物理名 | データ型 | 必須 | キー | 初期値 | 参照先 | 備考 |
|---:|---|---|---|:-:|:-:|---|---|---|
| 1 | ユーザー操作ログID | `log_id` | BIGINT | ○ | PK | 自動採番 |  |  |
| 2 | ユーザーID | `user_id` | BIGINT | ○ | FK |  | [ユーザー](#users).ユーザーID |  |
| 3 | ユーザー操作日時 | `logged_at` | TIMESTAMPTZ | ○ |  |  |  |  |
| 4 | ユーザー操作種別 | `operation` | INTEGER | ○ |  |  |  |  |
| 5 | ユーザー操作内容 | `operation_detail` | VARCHAR(2000) |  |  |  |  |  |

[一覧へ戻る](table-list.md)

<a id="admins"></a>

### 7. 管理者(`admins`)

管理画面を使う管理者。

| No. | 列名 | 物理名 | データ型 | 必須 | キー | 初期値 | 参照先 | 備考 |
|---:|---|---|---|:-:|:-:|---|---|---|
| 1 | 管理者ID | `admin_id` | BIGINT | ○ | PK | 自動採番 |  |  |
| 2 | GoogleアカウントID | `google_account_id` | BIGINT |  | FK |  | [Googleアカウント](#google_accounts).GoogleアカウントID |  |
| 3 | 管理者メールアドレス | `admin_email` | VARCHAR(255) | ○ |  |  |  | 小文字で @ を 1 つ含む(ドメインはログインで決めるので固定しない: ADR-0008) |
| 4 | 名前 | `admin_name` | VARCHAR(100) | ○ |  |  |  | 前後の空白(半角・全角スペース、タブ、改行)を除いて 1 文字以上 |
| 5 | 画像アドレス | `image_url` | VARCHAR(500) |  |  |  |  |  |
| 6 | 管理者状態 | `admin_status` | INTEGER | ○ |  |  |  | 1=利用中、2=停止中 |
| 7 | 管理者登録日時 | `created_at` | TIMESTAMPTZ | ○ |  |  |  |  |
| 8 | 最終ログイン日時 | `last_login_at` | TIMESTAMPTZ |  |  |  |  |  |

**重複禁止(主キーのほか)**

- 管理者メールアドレス(`ak_admins_email`)
- GoogleアカウントID(空の行どうしは重複にしない)(`ak_admins_google_account`)

**このテーブルを参照しているテーブル**: [自動ログイントークン](#auto_login_tokens)、[管理者操作ログ](#admin_operation_logs)、[管理操作権限申請](#admin_operation_permission_requests)、[申請承認記録](#request_approvals)

[一覧へ戻る](table-list.md)

<a id="admin_operation_logs"></a>

### 8. 管理者操作ログ(`admin_operation_logs`)

管理者が行った操作の記録。

| No. | 列名 | 物理名 | データ型 | 必須 | キー | 初期値 | 参照先 | 備考 |
|---:|---|---|---|:-:|:-:|---|---|---|
| 1 | 管理者操作ログID | `log_id` | BIGINT | ○ | PK | 自動採番 |  |  |
| 2 | 管理者ID | `admin_id` | BIGINT | ○ | FK |  | [管理者](#admins).管理者ID |  |
| 3 | 管理者操作日時 | `logged_at` | TIMESTAMPTZ | ○ |  |  |  |  |
| 4 | 管理者操作種別 | `operation` | INTEGER | ○ |  |  |  | 1〜13(1=ログイン、2=ログアウト、3=プロフィールの編集、4=管理者の追加申請、5=管理者の停止申請、6=申請の承認と操作の実行、7=アカウントの停止、8=アカウントの停止解除、9=通報の対応、10=投稿の削除、11=イベントの削除、12=施設利用予定の削除、13=混雑度の削除) |
| 5 | 対象ID | `target_id` | BIGINT | ○ |  |  |  |  |
| 6 | 管理者操作内容 | `operation_detail` | VARCHAR(2000) |  |  |  |  |  |

[一覧へ戻る](table-list.md)

<a id="admin_operation_permission_requests"></a>

### 9. 管理操作権限申請(`admin_operation_permission_requests`)

管理者の追加・停止の申請。

| No. | 列名 | 物理名 | データ型 | 必須 | キー | 初期値 | 参照先 | 備考 |
|---:|---|---|---|:-:|:-:|---|---|---|
| 1 | 申請ID | `request_id` | BIGINT | ○ | PK | 自動採番 |  |  |
| 2 | 申請者ID | `requester_id` | BIGINT | ○ | FK |  | [管理者](#admins).管理者ID |  |
| 3 | 対象管理者ID | `target_admin_id` | BIGINT |  | FK |  | [管理者](#admins).管理者ID |  |
| 4 | 申請操作種別 | `requested_operation` | INTEGER | ○ |  |  |  | 1=管理者アカウント作成、2=管理者アカウント停止 |
| 5 | 対象の内容 | `target_detail` | VARCHAR(500) | ○ |  |  |  | 前後の空白(半角・全角スペース、タブ、改行)を除いて 1 文字以上 |
| 6 | 申請理由 | `request_reason` | VARCHAR(500) | ○ |  |  |  | 前後の空白(半角・全角スペース、タブ、改行)を除いて 1 文字以上 |
| 7 | 権限申請日時 | `requested_at` | TIMESTAMPTZ | ○ |  |  |  |  |
| 8 | ステータス | `request_status` | INTEGER | ○ |  |  |  | 1=承認待ち、2=実行済み(却下は無い) |

**列どうしの決まり**

- 申請操作種別が 2(停止)なら 対象管理者ID が入り、1(作成)なら空

**このテーブルを参照しているテーブル**: [申請承認記録](#request_approvals)

[一覧へ戻る](table-list.md)

<a id="request_approvals"></a>

### 10. 申請承認記録(`request_approvals`)

管理者の追加・停止の申請を、だれがいつ承認したか。

| No. | 列名 | 物理名 | データ型 | 必須 | キー | 初期値 | 参照先 | 備考 |
|---:|---|---|---|:-:|:-:|---|---|---|
| 1 | 承認者ID | `approver_id` | BIGINT | ○ | PK・FK |  | [管理者](#admins).管理者ID |  |
| 2 | 申請ID | `request_id` | BIGINT | ○ | PK・FK |  | [管理操作権限申請](#admin_operation_permission_requests).申請ID |  |
| 3 | 承認日時 | `decided_at` | TIMESTAMPTZ | ○ |  |  |  |  |

[一覧へ戻る](table-list.md)

## つながり・通知・個人の記録

<a id="follows"></a>

### 11. フォロー(`follows`)

だれがだれをフォローしているか。

| No. | 列名 | 物理名 | データ型 | 必須 | キー | 初期値 | 参照先 | 備考 |
|---:|---|---|---|:-:|:-:|---|---|---|
| 1 | フォローされる人ID | `followee_id` | BIGINT | ○ | PK・FK |  | [ユーザー](#users).ユーザーID |  |
| 2 | フォローする人ID | `follower_id` | BIGINT | ○ | PK・FK |  | [ユーザー](#users).ユーザーID |  |
| 3 | フォロー日時 | `followed_at` | TIMESTAMPTZ | ○ |  |  |  |  |
| 4 | 削除フラグ | `is_deleted` | BOOLEAN | ○ |  | FALSE |  |  |
| 5 | 削除日時 | `deleted_at` | TIMESTAMPTZ |  |  |  |  |  |

**列どうしの決まり**

- フォローする人ID ≠ フォローされる人ID
- 削除フラグが真なら 削除日時 が入り、偽なら空

[一覧へ戻る](table-list.md)

<a id="user_notification_settings"></a>

### 12. 相手別通知設定(`user_notification_settings`)

特定の相手の投稿・イベントの通知を受け取る設定。

| No. | 列名 | 物理名 | データ型 | 必須 | キー | 初期値 | 参照先 | 備考 |
|---:|---|---|---|:-:|:-:|---|---|---|
| 1 | 通知対象ユーザーID | `target_user_id` | BIGINT | ○ | PK・FK |  | [ユーザー](#users).ユーザーID |  |
| 2 | 設定した人ID | `setter_id` | BIGINT | ○ | PK・FK |  | [ユーザー](#users).ユーザーID |  |
| 3 | 設定登録日時 | `created_at` | TIMESTAMPTZ | ○ |  |  |  |  |

**列どうしの決まり**

- 設定した人ID ≠ 通知対象ユーザーID

[一覧へ戻る](table-list.md)

<a id="notification_type_settings"></a>

### 13. 通知種別設定(`notification_type_settings`)

オフにした通知の種類(行があればオフ、無ければオン)。

| No. | 列名 | 物理名 | データ型 | 必須 | キー | 初期値 | 参照先 | 備考 |
|---:|---|---|---|:-:|:-:|---|---|---|
| 1 | ユーザーID | `user_id` | BIGINT | ○ | PK・FK |  | [ユーザー](#users).ユーザーID |  |
| 2 | 通知種別 | `notification_kind` | INTEGER | ○ | PK |  |  | 1〜9(1=いいね、2=共有、3=返信、4=フォロー、5=新しい投稿・イベント、6=イベントへの参加・取り消し、7=イベントチャット、8=前日のお知らせ、9=DM) |

[一覧へ戻る](table-list.md)

<a id="notifications"></a>

### 14. 通知(`notifications`)

ユーザーに届いた通知。

| No. | 列名 | 物理名 | データ型 | 必須 | キー | 初期値 | 参照先 | 備考 |
|---:|---|---|---|:-:|:-:|---|---|---|
| 1 | 通知ID | `notification_id` | BIGINT | ○ | PK | 自動採番 |  |  |
| 2 | 宛先ユーザーID | `to_user_id` | BIGINT | ○ | FK |  | [ユーザー](#users).ユーザーID |  |
| 3 | 起こした人ID | `actor_user_id` | BIGINT |  | FK |  | [ユーザー](#users).ユーザーID |  |
| 4 | 投稿ID | `post_id` | BIGINT |  | FK |  | [投稿](#posts).投稿ID |  |
| 5 | イベントID | `event_id` | BIGINT |  | FK |  | [イベント](#events).イベントID |  |
| 6 | 通知種類 | `notification_kind` | INTEGER | ○ |  |  |  | 1〜12(1〜9 は通知種別設定と同じ。10=イベントの中止、11=イベントの日時・場所の変更、12=管理者によるイベントの削除。10〜12 は常に届く) |
| 7 | 通知内容 | `notification_detail` | VARCHAR(500) | ○ |  |  |  | 前後の空白(半角・全角スペース、タブ、改行)を除いて 1 文字以上 |
| 8 | 通知既読 | `is_read` | BOOLEAN | ○ |  | FALSE |  |  |
| 9 | 発生日時 | `created_at` | TIMESTAMPTZ | ○ |  |  |  |  |

**列どうしの決まり**

- 投稿ID と イベントID の **両方は入らない**(どちらも空はよい)

[一覧へ戻る](table-list.md)

<a id="search_histories"></a>

### 15. 検索履歴(`search_histories`)

ユーザーが検索した言葉の履歴。

| No. | 列名 | 物理名 | データ型 | 必須 | キー | 初期値 | 参照先 | 備考 |
|---:|---|---|---|:-:|:-:|---|---|---|
| 1 | ユーザーID | `user_id` | BIGINT | ○ | PK・FK |  | [ユーザー](#users).ユーザーID |  |
| 2 | キーワード | `keyword` | VARCHAR(255) | ○ | PK |  |  |  |
| 3 | 検索日時 | `searched_at` | TIMESTAMPTZ | ○ |  |  |  |  |

**列どうしの決まり**

- キーワード は前後に空白(半角・全角スペース)が無く、空でない

[一覧へ戻る](table-list.md)

<a id="user_schedules"></a>

### 16. ユーザー予定(`user_schedules`)

ユーザーが自分で登録したカレンダーの予定。

| No. | 列名 | 物理名 | データ型 | 必須 | キー | 初期値 | 参照先 | 備考 |
|---:|---|---|---|:-:|:-:|---|---|---|
| 1 | 予定ID | `schedule_id` | BIGINT | ○ | PK | 自動採番 |  |  |
| 2 | ユーザーID | `user_id` | BIGINT | ○ | FK |  | [ユーザー](#users).ユーザーID |  |
| 3 | タイトル | `schedule_title` | VARCHAR(255) | ○ |  |  |  | 前後の空白(半角・全角スペース、タブ、改行)を除いて 1 文字以上 |
| 4 | カテゴリ | `category` | INTEGER | ○ |  |  |  | 1〜6（1=授業、2=課題・試験、3=イベント、4=バイト、5=プライベート、6=その他） |
| 5 | 開始日時 | `starts_at` | TIMESTAMPTZ | ○ |  |  |  |  |
| 6 | 終了日時 | `ends_at` | TIMESTAMPTZ | ○ |  |  |  |  |
| 7 | 終日 | `all_day` | BOOLEAN | ○ |  |  |  |  |
| 8 | 予定場所 | `schedule_place` | VARCHAR(255) |  |  |  |  |  |
| 9 | メモ | `memo` | VARCHAR(200) |  |  |  |  |  |
| 10 | 削除フラグ | `is_deleted` | BOOLEAN | ○ |  | FALSE |  |  |
| 11 | 削除日時 | `deleted_at` | TIMESTAMPTZ |  |  |  |  |  |

**列どうしの決まり**

- 終了日時 は 開始日時 より後。終日なら同じでもよい
- 削除フラグが真なら 削除日時 が入り、偽なら空

[一覧へ戻る](table-list.md)

## ダイレクトメッセージ

<a id="direct_message_rooms"></a>

### 17. ダイレクトメッセージルーム(`direct_message_rooms`)

2人で行うダイレクトメッセージの部屋。

| No. | 列名 | 物理名 | データ型 | 必須 | キー | 初期値 | 参照先 | 備考 |
|---:|---|---|---|:-:|:-:|---|---|---|
| 1 | ダイレクトメッセージルームID | `direct_message_room_id` | BIGINT | ○ | PK | 自動採番 |  |  |
| 2 | 参加者1ID | `member1_id` | BIGINT | ○ | FK |  | [ユーザー](#users).ユーザーID |  |
| 3 | 参加者2ID | `member2_id` | BIGINT | ○ | FK |  | [ユーザー](#users).ユーザーID |  |
| 4 | 作成日時 | `created_at` | TIMESTAMPTZ | ○ |  |  |  |  |
| 5 | 最新メッセージ日時 | `last_message_at` | TIMESTAMPTZ |  |  |  |  |  |

**重複禁止(主キーのほか)**

- 参加者1ID・参加者2ID(`ak_direct_message_rooms_members`)

**列どうしの決まり**

- 参加者1ID < 参加者2ID

**このテーブルを参照しているテーブル**: [ダイレクトメッセージ](#direct_messages)

[一覧へ戻る](table-list.md)

<a id="direct_messages"></a>

### 18. ダイレクトメッセージ(`direct_messages`)

部屋の中で送られたメッセージ。

| No. | 列名 | 物理名 | データ型 | 必須 | キー | 初期値 | 参照先 | 備考 |
|---:|---|---|---|:-:|:-:|---|---|---|
| 1 | ダイレクトメッセージID | `direct_message_id` | BIGINT | ○ | PK | 自動採番 |  |  |
| 2 | ダイレクトメッセージルームID | `direct_message_room_id` | BIGINT | ○ | FK |  | [ダイレクトメッセージルーム](#direct_message_rooms).ダイレクトメッセージルームID |  |
| 3 | 送信者ID | `sender_id` | BIGINT | ○ | FK |  | [ユーザー](#users).ユーザーID |  |
| 4 | メッセージ本文 | `message_body` | VARCHAR(300) |  |  |  |  |  |
| 5 | 送信日時 | `sent_at` | TIMESTAMPTZ | ○ |  |  |  |  |
| 6 | メッセージ既読 | `is_read` | BOOLEAN | ○ |  | FALSE |  |  |
| 7 | 削除フラグ | `is_deleted` | BOOLEAN | ○ |  | FALSE |  |  |
| 8 | 削除日時 | `deleted_at` | TIMESTAMPTZ |  |  |  |  |  |

**列どうしの決まり**

- 削除フラグが真なら 削除日時 が入り、偽なら空

**このテーブルを参照しているテーブル**: [ダイレクトメッセージの写真・動画](#direct_message_media_files)、[ダイレクトメッセージ通報](#direct_message_reports)

[一覧へ戻る](table-list.md)

<a id="direct_message_media_files"></a>

### 19. ダイレクトメッセージの写真・動画(`direct_message_media_files`)

メッセージに付けた写真・動画。

| No. | 列名 | 物理名 | データ型 | 必須 | キー | 初期値 | 参照先 | 備考 |
|---:|---|---|---|:-:|:-:|---|---|---|
| 1 | ダイレクトメッセージID | `direct_message_id` | BIGINT | ○ | PK・FK |  | [ダイレクトメッセージ](#direct_messages).ダイレクトメッセージID |  |
| 2 | ファイル表示順 | `sort_order` | INTEGER | ○ | PK |  |  | 1〜4(動画は 1 だけ) |
| 3 | ファイル種類 | `file_kind` | INTEGER | ○ |  |  |  | 1=写真、2=動画 |
| 4 | ファイルアドレス | `file_url` | VARCHAR(500) | ○ |  |  |  |  |

[一覧へ戻る](table-list.md)

## 投稿

<a id="posts"></a>

### 20. 投稿(`posts`)

ユーザーの投稿。返信と下書きも含む。

| No. | 列名 | 物理名 | データ型 | 必須 | キー | 初期値 | 参照先 | 備考 |
|---:|---|---|---|:-:|:-:|---|---|---|
| 1 | 投稿ID | `post_id` | BIGINT | ○ | PK | 自動採番 |  |  |
| 2 | 投稿者ID | `author_id` | BIGINT | ○ | FK |  | [ユーザー](#users).ユーザーID |  |
| 3 | 返信先投稿ID | `reply_to_id` | BIGINT |  | FK |  | [投稿](#posts).投稿ID |  |
| 4 | 投稿本文 | `post_body` | VARCHAR(300) | ○ |  |  |  | 前後の空白(半角・全角スペース、タブ、改行)を除いて 1 文字以上。下書きなら空でもよい |
| 5 | 投稿日時 | `posted_at` | TIMESTAMPTZ | ○ |  |  |  |  |
| 6 | 更新日時 | `updated_at` | TIMESTAMPTZ |  |  |  |  |  |
| 7 | いいね数 | `like_count` | INTEGER | ○ |  | 0 |  | 0 以上 |
| 8 | 共有数 | `share_count` | INTEGER | ○ |  | 0 |  | 0 以上 |
| 9 | 公開範囲 | `visibility` | INTEGER | ○ |  |  |  | 1=学内全体、2=選んだ学科だけ(投稿公開先・イベント公開先に学科を持つ) |
| 10 | 下書きフラグ | `is_draft` | BOOLEAN | ○ |  |  |  |  |
| 11 | 固定フラグ | `is_pinned` | BOOLEAN | ○ |  |  |  |  |
| 12 | 投稿場所 | `post_place` | VARCHAR(255) |  |  |  |  |  |
| 13 | 削除フラグ | `is_deleted` | BOOLEAN | ○ |  | FALSE |  |  |
| 14 | 削除日時 | `deleted_at` | TIMESTAMPTZ |  |  |  |  |  |

**列どうしの決まり**

- 削除フラグが真なら 削除日時 が入り、偽なら空

**このテーブルを参照しているテーブル**: [通知](#notifications)、[投稿](#posts)、[投稿の写真・動画](#post_media_files)、[アンケート選択肢](#poll_options)、[投稿いいね](#post_likes)、[投稿共有](#post_shares)、[投稿公開先](#post_visibility_targets)、[投稿通報](#post_reports)

[一覧へ戻る](table-list.md)

<a id="post_media_files"></a>

### 21. 投稿の写真・動画(`post_media_files`)

投稿に付けた写真・動画。

| No. | 列名 | 物理名 | データ型 | 必須 | キー | 初期値 | 参照先 | 備考 |
|---:|---|---|---|:-:|:-:|---|---|---|
| 1 | 投稿ID | `post_id` | BIGINT | ○ | PK・FK |  | [投稿](#posts).投稿ID |  |
| 2 | ファイル表示順 | `sort_order` | INTEGER | ○ | PK |  |  | 1〜4(動画は 1 だけ) |
| 3 | ファイル種類 | `file_kind` | INTEGER | ○ |  |  |  | 1=写真、2=動画 |
| 4 | ファイルアドレス | `file_url` | VARCHAR(500) | ○ |  |  |  |  |

[一覧へ戻る](table-list.md)

<a id="poll_options"></a>

### 22. アンケート選択肢(`poll_options`)

投稿に付けたアンケートの選択肢。

| No. | 列名 | 物理名 | データ型 | 必須 | キー | 初期値 | 参照先 | 備考 |
|---:|---|---|---|:-:|:-:|---|---|---|
| 1 | 投稿ID | `post_id` | BIGINT | ○ | PK・FK |  | [投稿](#posts).投稿ID |  |
| 2 | 選択肢表示順 | `sort_order` | INTEGER | ○ | PK |  |  | 1〜4(選択肢は 2〜4 個) |
| 3 | 選択肢 | `option_text` | VARCHAR(30) | ○ |  |  |  | 前後の空白(半角・全角スペース、タブ、改行)を除いて 1 文字以上 |

**このテーブルを参照しているテーブル**: [アンケート投票](#poll_votes)

[一覧へ戻る](table-list.md)

<a id="poll_votes"></a>

### 23. アンケート投票(`poll_votes`)

アンケートへの投票。

| No. | 列名 | 物理名 | データ型 | 必須 | キー | 初期値 | 参照先 | 備考 |
|---:|---|---|---|:-:|:-:|---|---|---|
| 1 | ユーザーID | `user_id` | BIGINT | ○ | PK・FK |  | [ユーザー](#users).ユーザーID |  |
| 2 | 投稿ID | `post_id` | BIGINT | ○ | PK・FK |  | [アンケート選択肢](#poll_options).投稿ID |  |
| 3 | 選択肢表示順 | `sort_order` | INTEGER | ○ | FK |  | [アンケート選択肢](#poll_options).選択肢表示順 |  |
| 4 | 投票日時 | `voted_at` | TIMESTAMPTZ | ○ |  |  |  |  |
| 5 | 削除フラグ | `is_deleted` | BOOLEAN | ○ |  | FALSE |  |  |
| 6 | 削除日時 | `deleted_at` | TIMESTAMPTZ |  |  |  |  |  |

[一覧へ戻る](table-list.md)

<a id="post_likes"></a>

### 24. 投稿いいね(`post_likes`)

投稿に付けられたいいね。

| No. | 列名 | 物理名 | データ型 | 必須 | キー | 初期値 | 参照先 | 備考 |
|---:|---|---|---|:-:|:-:|---|---|---|
| 1 | ユーザーID | `user_id` | BIGINT | ○ | PK・FK |  | [ユーザー](#users).ユーザーID |  |
| 2 | 投稿ID | `post_id` | BIGINT | ○ | PK・FK |  | [投稿](#posts).投稿ID |  |
| 3 | いいね日時 | `liked_at` | TIMESTAMPTZ | ○ |  |  |  |  |
| 4 | 削除フラグ | `is_deleted` | BOOLEAN | ○ |  | FALSE |  |  |
| 5 | 削除日時 | `deleted_at` | TIMESTAMPTZ |  |  |  |  |  |

**列どうしの決まり**

- 削除フラグが真なら 削除日時 が入り、偽なら空

[一覧へ戻る](table-list.md)

<a id="post_shares"></a>

### 25. 投稿共有(`post_shares`)

投稿の共有。

| No. | 列名 | 物理名 | データ型 | 必須 | キー | 初期値 | 参照先 | 備考 |
|---:|---|---|---|:-:|:-:|---|---|---|
| 1 | ユーザーID | `user_id` | BIGINT | ○ | PK・FK |  | [ユーザー](#users).ユーザーID |  |
| 2 | 投稿ID | `post_id` | BIGINT | ○ | PK・FK |  | [投稿](#posts).投稿ID |  |
| 3 | 共有日時 | `shared_at` | TIMESTAMPTZ | ○ |  |  |  |  |
| 4 | 削除フラグ | `is_deleted` | BOOLEAN | ○ |  | FALSE |  |  |
| 5 | 削除日時 | `deleted_at` | TIMESTAMPTZ |  |  |  |  |  |

**列どうしの決まり**

- 削除フラグが真なら 削除日時 が入り、偽なら空

[一覧へ戻る](table-list.md)

<a id="post_visibility_targets"></a>

### 26. 投稿公開先(`post_visibility_targets`)

投稿を「選んだ学科だけ」に公開するときの学科。

| No. | 列名 | 物理名 | データ型 | 必須 | キー | 初期値 | 参照先 | 備考 |
|---:|---|---|---|:-:|:-:|---|---|---|
| 1 | 投稿ID | `post_id` | BIGINT | ○ | PK・FK |  | [投稿](#posts).投稿ID |  |
| 2 | 学科ID | `department_id` | BIGINT | ○ | PK・FK |  | [所属学科](#departments).学科ID |  |

[一覧へ戻る](table-list.md)

## イベント

<a id="events"></a>

### 27. イベント(`events`)

ユーザーが主催するイベント。

| No. | 列名 | 物理名 | データ型 | 必須 | キー | 初期値 | 参照先 | 備考 |
|---:|---|---|---|:-:|:-:|---|---|---|
| 1 | イベントID | `event_id` | BIGINT | ○ | PK | 自動採番 |  |  |
| 2 | 主催者ID | `organizer_id` | BIGINT | ○ | FK |  | [ユーザー](#users).ユーザーID |  |
| 3 | 施設ID | `facility_id` | BIGINT |  | FK |  | [施設](#facilities).施設ID |  |
| 4 | イベント名 | `event_title` | VARCHAR(255) | ○ |  |  |  | 前後の空白(半角・全角スペース、タブ、改行)を除いて 1 文字以上 |
| 5 | 主催者の表示名 | `organizer_display_name` | VARCHAR(100) | ○ |  |  |  | 前後の空白(半角・全角スペース、タブ、改行)を除いて 1 文字以上 |
| 6 | カバー画像アドレス | `cover_image_url` | VARCHAR(500) |  |  |  |  |  |
| 7 | 開始日時 | `starts_at` | TIMESTAMPTZ | ○ |  |  |  |  |
| 8 | 終了日時 | `ends_at` | TIMESTAMPTZ | ○ |  |  |  |  |
| 9 | 開場時刻 | `doors_open_at` | TIMESTAMPTZ |  |  |  |  |  |
| 10 | 開催形式 | `venue_type` | INTEGER | ○ |  |  |  | 1=学内、2=学外、3=オンライン |
| 11 | 開催場所 | `event_place` | VARCHAR(500) |  |  |  |  |  |
| 12 | 公開範囲 | `visibility` | INTEGER | ○ |  |  |  | 1=学内全体、2=選んだ学科だけ(投稿公開先・イベント公開先に学科を持つ) |
| 13 | 人数制限 | `has_capacity` | BOOLEAN | ○ |  |  |  |  |
| 14 | 定員 | `capacity` | INTEGER |  |  |  |  | 1 以上(人数制限なしなら空) |
| 15 | 申込締切 | `entry_deadline` | TIMESTAMPTZ |  |  |  |  |  |
| 16 | 説明 | `description` | VARCHAR(800) |  |  |  |  |  |
| 17 | イベント状態 | `event_status` | INTEGER | ○ |  |  |  | 1=開催予定、2=中止 |
| 18 | 中止理由 | `cancel_reason` | VARCHAR(500) |  |  |  |  |  |
| 19 | 中止日時 | `canceled_at` | TIMESTAMPTZ |  |  |  |  |  |
| 20 | いいね数 | `like_count` | INTEGER | ○ |  | 0 |  | 0 以上 |
| 21 | 共有数 | `share_count` | INTEGER | ○ |  | 0 |  | 0 以上 |
| 22 | 投稿日時 | `posted_at` | TIMESTAMPTZ | ○ |  |  |  |  |
| 23 | 削除フラグ | `is_deleted` | BOOLEAN | ○ |  | FALSE |  |  |
| 24 | 削除日時 | `deleted_at` | TIMESTAMPTZ |  |  |  |  |  |

**列どうしの決まり**

- 終了日時 は 開始日時 より後。開場時刻 と 申込締切 は(入っていれば)開始日時 より前
- イベント状態が 2(中止)なら 中止理由 と 中止日時 が入り、1(開催予定)なら空
- 学内なら 施設ID だけ、学外・オンラインなら 開催場所 だけが入る
- 人数制限ありなら 定員 が入り、なしなら空
- 削除フラグが真なら 削除日時 が入り、偽なら空

**このテーブルを参照しているテーブル**: [通知](#notifications)、[イベント参加](#event_participations)、[イベントお知らせ](#event_announcements)、[イベント質問](#event_questions)、[イベントいいね](#event_likes)、[イベント共有](#event_shares)、[イベント公開先](#event_visibility_targets)、[イベント通報](#event_reports)

[一覧へ戻る](table-list.md)

<a id="event_participations"></a>

### 28. イベント参加(`event_participations`)

イベントへの参加・取り消し。

| No. | 列名 | 物理名 | データ型 | 必須 | キー | 初期値 | 参照先 | 備考 |
|---:|---|---|---|:-:|:-:|---|---|---|
| 1 | ユーザーID | `user_id` | BIGINT | ○ | PK・FK |  | [ユーザー](#users).ユーザーID |  |
| 2 | イベントID | `event_id` | BIGINT | ○ | PK・FK |  | [イベント](#events).イベントID |  |
| 3 | 参加状態 | `participation_status` | INTEGER | ○ |  |  |  | 1=参加、2=取消 |
| 4 | 参加申請日時 | `applied_at` | TIMESTAMPTZ | ○ |  |  |  |  |
| 5 | 削除フラグ | `is_deleted` | BOOLEAN | ○ |  | FALSE |  |  |
| 6 | 削除日時 | `deleted_at` | TIMESTAMPTZ |  |  |  |  |  |

**列どうしの決まり**

- 削除フラグが真なら 削除日時 が入り、偽なら空

[一覧へ戻る](table-list.md)

<a id="event_announcements"></a>

### 29. イベントお知らせ(`event_announcements`)

イベントについて出されたお知らせ。

| No. | 列名 | 物理名 | データ型 | 必須 | キー | 初期値 | 参照先 | 備考 |
|---:|---|---|---|:-:|:-:|---|---|---|
| 1 | お知らせID | `announcement_id` | BIGINT | ○ | PK | 自動採番 |  |  |
| 2 | イベントID | `event_id` | BIGINT | ○ | FK |  | [イベント](#events).イベントID |  |
| 3 | 投稿者ID | `author_id` | BIGINT | ○ | FK |  | [ユーザー](#users).ユーザーID |  |
| 4 | お知らせ本文 | `announcement_body` | VARCHAR(300) | ○ |  |  |  | 前後の空白(半角・全角スペース、タブ、改行)を除いて 1 文字以上 |
| 5 | 投稿日時 | `posted_at` | TIMESTAMPTZ | ○ |  |  |  |  |
| 6 | 削除フラグ | `is_deleted` | BOOLEAN | ○ |  | FALSE |  |  |
| 7 | 削除日時 | `deleted_at` | TIMESTAMPTZ |  |  |  |  |  |

**列どうしの決まり**

- 削除フラグが真なら 削除日時 が入り、偽なら空

[一覧へ戻る](table-list.md)

<a id="event_questions"></a>

### 30. イベント質問(`event_questions`)

イベントへの質問と、その返信。

| No. | 列名 | 物理名 | データ型 | 必須 | キー | 初期値 | 参照先 | 備考 |
|---:|---|---|---|:-:|:-:|---|---|---|
| 1 | 質問ID | `question_id` | BIGINT | ○ | PK | 自動採番 |  |  |
| 2 | イベントID | `event_id` | BIGINT | ○ | FK |  | [イベント](#events).イベントID |  |
| 3 | 投稿者ID | `author_id` | BIGINT | ○ | FK |  | [ユーザー](#users).ユーザーID |  |
| 4 | 返信先質問ID | `reply_to_id` | BIGINT |  | FK |  | [イベント質問](#event_questions).質問ID |  |
| 5 | 質問本文 | `question_body` | VARCHAR(300) | ○ |  |  |  | 前後の空白(半角・全角スペース、タブ、改行)を除いて 1 文字以上 |
| 6 | 投稿日時 | `posted_at` | TIMESTAMPTZ | ○ |  |  |  |  |
| 7 | 削除フラグ | `is_deleted` | BOOLEAN | ○ |  | FALSE |  |  |
| 8 | 削除日時 | `deleted_at` | TIMESTAMPTZ |  |  |  |  |  |

**列どうしの決まり**

- 削除フラグが真なら 削除日時 が入り、偽なら空

**このテーブルを参照しているテーブル**: [イベント質問](#event_questions)、[質問通報](#question_reports)

[一覧へ戻る](table-list.md)

<a id="event_likes"></a>

### 31. イベントいいね(`event_likes`)

イベントに付けられたいいね。

| No. | 列名 | 物理名 | データ型 | 必須 | キー | 初期値 | 参照先 | 備考 |
|---:|---|---|---|:-:|:-:|---|---|---|
| 1 | ユーザーID | `user_id` | BIGINT | ○ | PK・FK |  | [ユーザー](#users).ユーザーID |  |
| 2 | イベントID | `event_id` | BIGINT | ○ | PK・FK |  | [イベント](#events).イベントID |  |
| 3 | いいね日時 | `liked_at` | TIMESTAMPTZ | ○ |  |  |  |  |
| 4 | 削除フラグ | `is_deleted` | BOOLEAN | ○ |  | FALSE |  |  |
| 5 | 削除日時 | `deleted_at` | TIMESTAMPTZ |  |  |  |  |  |

**列どうしの決まり**

- 削除フラグが真なら 削除日時 が入り、偽なら空

[一覧へ戻る](table-list.md)

<a id="event_shares"></a>

### 32. イベント共有(`event_shares`)

イベントの共有。

| No. | 列名 | 物理名 | データ型 | 必須 | キー | 初期値 | 参照先 | 備考 |
|---:|---|---|---|:-:|:-:|---|---|---|
| 1 | ユーザーID | `user_id` | BIGINT | ○ | PK・FK |  | [ユーザー](#users).ユーザーID |  |
| 2 | イベントID | `event_id` | BIGINT | ○ | PK・FK |  | [イベント](#events).イベントID |  |
| 3 | 共有日時 | `shared_at` | TIMESTAMPTZ | ○ |  |  |  |  |
| 4 | 削除フラグ | `is_deleted` | BOOLEAN | ○ |  | FALSE |  |  |
| 5 | 削除日時 | `deleted_at` | TIMESTAMPTZ |  |  |  |  |  |

**列どうしの決まり**

- 削除フラグが真なら 削除日時 が入り、偽なら空

[一覧へ戻る](table-list.md)

<a id="event_visibility_targets"></a>

### 33. イベント公開先(`event_visibility_targets`)

イベントを「選んだ学科だけ」に公開するときの学科。

| No. | 列名 | 物理名 | データ型 | 必須 | キー | 初期値 | 参照先 | 備考 |
|---:|---|---|---|:-:|:-:|---|---|---|
| 1 | イベントID | `event_id` | BIGINT | ○ | PK・FK |  | [イベント](#events).イベントID |  |
| 2 | 学科ID | `department_id` | BIGINT | ○ | PK・FK |  | [所属学科](#departments).学科ID |  |

[一覧へ戻る](table-list.md)

## 施設

<a id="buildings"></a>

### 34. 建物(`buildings`)

学内の建物。

| No. | 列名 | 物理名 | データ型 | 必須 | キー | 初期値 | 参照先 | 備考 |
|---:|---|---|---|:-:|:-:|---|---|---|
| 1 | 建物ID | `building_id` | BIGINT | ○ | PK | 自動採番 |  |  |
| 2 | 建物名 | `building_name` | VARCHAR(100) | ○ |  |  |  | 前後の空白(半角・全角スペース、タブ、改行)を除いて 1 文字以上 |
| 3 | マップ上の位置 | `map_position` | VARCHAR(100) | ○ |  |  |  | 前後の空白(半角・全角スペース、タブ、改行)を除いて 1 文字以上 |

**重複禁止(主キーのほか)**

- 建物名(`ak_buildings_name`)

**このテーブルを参照しているテーブル**: [階](#floors)

[一覧へ戻る](table-list.md)

<a id="floors"></a>

### 35. 階(`floors`)

建物ごとの階。

| No. | 列名 | 物理名 | データ型 | 必須 | キー | 初期値 | 参照先 | 備考 |
|---:|---|---|---|:-:|:-:|---|---|---|
| 1 | 建物ID | `building_id` | BIGINT | ○ | PK・FK |  | [建物](#buildings).建物ID |  |
| 2 | 階数 | `floor_number` | INTEGER | ○ | PK |  |  |  |

**このテーブルを参照しているテーブル**: [施設](#facilities)

[一覧へ戻る](table-list.md)

<a id="facilities"></a>

### 36. 施設(`facilities`)

部屋・屋外の場所・共有施設など、学内の場所。

| No. | 列名 | 物理名 | データ型 | 必須 | キー | 初期値 | 参照先 | 備考 |
|---:|---|---|---|:-:|:-:|---|---|---|
| 1 | 施設ID | `facility_id` | BIGINT | ○ | PK | 自動採番 |  |  |
| 2 | 建物ID | `building_id` | BIGINT |  | FK |  | [階](#floors).建物ID |  |
| 3 | 階数 | `floor_number` | INTEGER |  | FK |  | [階](#floors).階数 |  |
| 4 | 施設名 | `facility_name` | VARCHAR(100) | ○ |  |  |  | 前後の空白(半角・全角スペース、タブ、改行)を除いて 1 文字以上 |
| 5 | 施設種類 | `facility_kind` | INTEGER | ○ |  |  |  | 1=利用予定を書く場所(部屋・屋外。屋外は建物ID が空)、2=共有施設(図書館・ラウンジなど、混雑度を選ぶ場所) |

**重複禁止(主キーのほか)**

- 建物ID・階数・施設名(`ak_facilities_floor_name`)
- 施設名(屋外の場所 = 建物ID が空の行だけ)(`ak_facilities_outdoor_name`)

**列どうしの決まり**

- 建物ID と 階数 は、両方入るか両方空

**このテーブルを参照しているテーブル**: [イベント](#events)、[施設利用予定](#facility_use_plans)、[混雑度状況](#congestion_statuses)

[一覧へ戻る](table-list.md)

<a id="facility_use_plans"></a>

### 37. 施設利用予定(`facility_use_plans`)

部屋や屋外の場所を、いつ使うかの予定。

| No. | 列名 | 物理名 | データ型 | 必須 | キー | 初期値 | 参照先 | 備考 |
|---:|---|---|---|:-:|:-:|---|---|---|
| 1 | 施設利用予定ID | `use_plan_id` | BIGINT | ○ | PK | 自動採番 |  |  |
| 2 | 投稿者ID | `author_id` | BIGINT | ○ | FK |  | [ユーザー](#users).ユーザーID |  |
| 3 | 施設ID | `facility_id` | BIGINT | ○ | FK |  | [施設](#facilities).施設ID |  |
| 4 | 開始日時 | `starts_at` | TIMESTAMPTZ | ○ |  |  |  |  |
| 5 | 終了日時 | `ends_at` | TIMESTAMPTZ | ○ |  |  |  |  |
| 6 | ひとこと | `comment` | VARCHAR(50) | ○ |  |  |  | 前後の空白(半角・全角スペース、タブ、改行)を除いて 1 文字以上 |
| 7 | 投稿日時 | `posted_at` | TIMESTAMPTZ | ○ |  |  |  |  |
| 8 | 削除フラグ | `is_deleted` | BOOLEAN | ○ |  | FALSE |  |  |
| 9 | 削除日時 | `deleted_at` | TIMESTAMPTZ |  |  |  |  |  |

**列どうしの決まり**

- 終了日時 は 開始日時 より後(同じ時刻は不可)
- 削除フラグが真なら 削除日時 が入り、偽なら空

[一覧へ戻る](table-list.md)

<a id="congestion_statuses"></a>

### 38. 混雑度状況(`congestion_statuses`)

共有施設の混み具合(ユーザーが選んだもの)。

| No. | 列名 | 物理名 | データ型 | 必須 | キー | 初期値 | 参照先 | 備考 |
|---:|---|---|---|:-:|:-:|---|---|---|
| 1 | 施設ID | `facility_id` | BIGINT | ○ | PK・FK |  | [施設](#facilities).施設ID |  |
| 2 | ユーザーID | `user_id` | BIGINT | ○ | PK・FK |  | [ユーザー](#users).ユーザーID |  |
| 3 | 混雑度 | `level` | INTEGER | ○ |  |  |  | 1=空いている、2=やや混雑、3=混雑 |
| 4 | 選択日時 | `selected_at` | TIMESTAMPTZ | ○ |  |  |  |  |
| 5 | 削除フラグ | `is_deleted` | BOOLEAN | ○ |  | FALSE |  |  |
| 6 | 削除日時 | `deleted_at` | TIMESTAMPTZ |  |  |  |  |  |

**列どうしの決まり**

- 削除フラグが真なら 削除日時 が入り、偽なら空

[一覧へ戻る](table-list.md)

## 通報

<a id="reports"></a>

### 39. 通報(`reports`)

通報に共通する内容(通報者・理由・処理状況)。

| No. | 列名 | 物理名 | データ型 | 必須 | キー | 初期値 | 参照先 | 備考 |
|---:|---|---|---|:-:|:-:|---|---|---|
| 1 | 通報ID | `report_id` | BIGINT | ○ | PK | 自動採番 |  |  |
| 2 | 通報者ID | `reporter_id` | BIGINT | ○ | FK |  | [ユーザー](#users).ユーザーID |  |
| 3 | 通報理由 | `report_reason` | INTEGER | ○ |  |  |  | 1〜7(1=嫌がらせ・誹謗中傷、2=個人情報の晒し、3=不適切な表現、4=性的なコンテンツ、5=なりすまし、6=スパム、7=その他) |
| 4 | 詳細 | `report_detail` | VARCHAR(500) |  |  |  |  |  |
| 5 | 通報日時 | `reported_at` | TIMESTAMPTZ | ○ |  |  |  |  |
| 6 | 処理状況 | `report_status` | INTEGER | ○ |  |  |  | 1=未対応、2=対応済み |
| 7 | 対応内容 | `action_detail` | VARCHAR(500) |  |  |  |  |  |

**列どうしの決まり**

- 通報理由が 7(その他)なら 詳細 が入る(空白・改行だけも不可)

**このテーブルを参照しているテーブル**: [投稿通報](#post_reports)、[イベント通報](#event_reports)、[ユーザー通報](#user_reports)、[質問通報](#question_reports)、[ダイレクトメッセージ通報](#direct_message_reports)

[一覧へ戻る](table-list.md)

<a id="post_reports"></a>

### 40. 投稿通報(`post_reports`)

どの投稿への通報か。

| No. | 列名 | 物理名 | データ型 | 必須 | キー | 初期値 | 参照先 | 備考 |
|---:|---|---|---|:-:|:-:|---|---|---|
| 1 | 通報ID | `report_id` | BIGINT | ○ | PK・FK |  | [通報](#reports).通報ID |  |
| 2 | 投稿ID | `post_id` | BIGINT | ○ | FK |  | [投稿](#posts).投稿ID |  |

[一覧へ戻る](table-list.md)

<a id="event_reports"></a>

### 41. イベント通報(`event_reports`)

どのイベントへの通報か。

| No. | 列名 | 物理名 | データ型 | 必須 | キー | 初期値 | 参照先 | 備考 |
|---:|---|---|---|:-:|:-:|---|---|---|
| 1 | 通報ID | `report_id` | BIGINT | ○ | PK・FK |  | [通報](#reports).通報ID |  |
| 2 | イベントID | `event_id` | BIGINT | ○ | FK |  | [イベント](#events).イベントID |  |

[一覧へ戻る](table-list.md)

<a id="user_reports"></a>

### 42. ユーザー通報(`user_reports`)

どのユーザーへの通報か。

| No. | 列名 | 物理名 | データ型 | 必須 | キー | 初期値 | 参照先 | 備考 |
|---:|---|---|---|:-:|:-:|---|---|---|
| 1 | 通報ID | `report_id` | BIGINT | ○ | PK・FK |  | [通報](#reports).通報ID |  |
| 2 | 通報されたユーザーID | `reported_user_id` | BIGINT | ○ | FK |  | [ユーザー](#users).ユーザーID |  |

[一覧へ戻る](table-list.md)

<a id="question_reports"></a>

### 43. 質問通報(`question_reports`)

どのイベント質問への通報か。

| No. | 列名 | 物理名 | データ型 | 必須 | キー | 初期値 | 参照先 | 備考 |
|---:|---|---|---|:-:|:-:|---|---|---|
| 1 | 通報ID | `report_id` | BIGINT | ○ | PK・FK |  | [通報](#reports).通報ID |  |
| 2 | 質問ID | `question_id` | BIGINT | ○ | FK |  | [イベント質問](#event_questions).質問ID |  |

[一覧へ戻る](table-list.md)

<a id="direct_message_reports"></a>

### 44. ダイレクトメッセージ通報(`direct_message_reports`)

どのダイレクトメッセージへの通報か。

| No. | 列名 | 物理名 | データ型 | 必須 | キー | 初期値 | 参照先 | 備考 |
|---:|---|---|---|:-:|:-:|---|---|---|
| 1 | 通報ID | `report_id` | BIGINT | ○ | PK・FK |  | [通報](#reports).通報ID |  |
| 2 | ダイレクトメッセージID | `direct_message_id` | BIGINT | ○ | FK |  | [ダイレクトメッセージ](#direct_messages).ダイレクトメッセージID |  |

[一覧へ戻る](table-list.md)
