# ER 図

学内SNS(kamatta)のデータベースの論理設計。**ここが正**(元: 学内SNS_ER図_v7.asta の仕様 `er_spec`)。
2026-12-07 に、シーケンス図 修正版20 と ADR-0017〜0031・0033 の決定を入れて作り直した。
2026-12-08 に、足りなかった重複禁止と CHECK を足した(ADR-0034、#33)。列と関連は変えていない。
同じ日に、通知の起こした人(ADR-0039)とダイレクトメッセージ通報(ADR-0037)を足した。
2026-12-09 に、所属クラスを所属学科に変え(#79)、施設利用予定の利用時間を開始・終了に分け(ADR-0040)、いいね・共有・フォローに削除フラグを戻した(ADR-0009)。
同じ日に、操作ログのユーザーID・管理者ID を NULL 不可にした(ログは必ず、誰かの操作として残す。シーケンス図に、誰か分からない操作を記録する手順は無い)。
2026-12-10 に、自動ログイントークンを期限つきのハッシュにし、権限申請に対象管理者ID を足した(ADR-0042、#34)。
同じ日に、混雑度状況の削除フラグの使い道を決めた(ADR-0043。列は変えない)。
2026-12-10 に、状態・種類などの番号の意味を「値の制約」に書いた(#34。通報理由・操作種別(ログ)を除く)。
同じ日に、公開範囲を「学内全体」か「選んだ学科だけ」にし、選んだ学科を持つ `公開先` を足した(#34)。
同じ日に、同じ表どうしの 2 本の線を 1 本にし、線の上の役割の名前を消した(先生のレビュー。列は変えない)。
同じ日に、同じ名前で意味があいまいな項目名(14 種類・42 か所)に表の名前を付けた(物理名は変えない)。
同じ日に、ER 図をマイグレーションと突き合わせ、仕様で決まっていた日時の順・中止理由・停止理由を行の制約に足し、検索履歴の主キーを ユーザーID + キーワード にした(ADR-0044)。
2026-12-12 に、いいね・共有・公開先・写真・動画を親ごとの表に分け、複合キーにした(ADR-0047。40 表 → 44 表)。
同じ日に、物理名を論理名に合わせ、意味が違うのに同じ名前だった列(`name`・`status` など 32 列)に表の名前を付けた(ADR-0048)。
2026-12-16 に、管理者の権限をなくした(ADR-0049。管理者に上下は無く、追加・停止は管理操作権限申請の承認で守る)。
同じ日に、ユーザーの利用停止(ユーザー状態・停止理由・停止日時)を `ユーザー` から `Googleアカウント` に移した(ADR-0050。停止は人への処分なので、作り直した世代にも続く)。
同じ日に、管理者操作ログの 対象(文字)を 対象ID(INT・空は不可)に変え、管理者操作種別を 1〜13 に決めた(ADR-0051)。
2026-12-17 に、ほかから分かる列・使い道の無い列(サークル・部活・プロフィールの削除フラグと削除日時・通知種別設定のオン・承認数)を消し、公開フラグを下書きフラグに変え、アンケート投票の主キーを ユーザーID + 投稿ID にした(ADR-0052)。
同じ日に、通報理由の番号(1〜7)を決め、「その他」なら詳細を必須にした(product-specs/通報.md。列は変えない)。
同じ日に、再参加のときの扱い(参加申請日時を新しくし、削除フラグを外す)を決め、イベント参加にも削除フラグと削除日時の CHECK を付けた(列は変えない)。
同じ日に、`Googleアカウント` の主キーを Google の sub から自前の番号に変え、sub は Google識別子 として別の列にした(ADR-0087。`ユーザー`・`管理者` の外部キーも番号になる)。
2026-12-21 に、学籍番号の形(英字 1・数字 3・英字 1・数字 4)と、区分との組み合わせを制約に足した(列は変えない)。
同じ日に、必須の文字列を空や空白だけにできないようにし、メールアドレスを小文字の形にそろえる制約を足した(列は変えない)。
実装のテーブル定義(`backend/migrations/`、#28)はこの図から作る。表を変えるときは、先にこの文書と詳細クラス図(`classdiag/entities.puml`)を直す。

## この版で入れた決定
| 決定 | 変えたところ |
|---|---|
| ADR-0019 通知を種類ごとに設定 | `通知種別設定` を追加(主キー: ユーザーID + 通知種別)。`ユーザー.通知オン` は全体のスイッチとして残す |
| ADR-0022 設定画面から公開範囲をなくす | `ユーザー.公開範囲` を削除 |
| ADR-0023 お知らせと質問に分ける | `イベントチャット` を `イベントお知らせ` と `イベント質問`(返信先つき)に分けた |
| ADR-0024 エンティティ名 | `イベント参加申請` → `イベント参加`(物理名は `event_participations` のまま) |
| ADR-0025 イベントの入力項目 | `イベント` に 主催者の表示名・カバー画像・終了日時・開場時刻・部屋・公開範囲・申込締切 を追加、`日時` を `開始日時` に、`概要` を `説明` に、`カテゴリ` を削除 |
| ADR-0026 教職員 | `ユーザー.区分` を追加、`学籍番号` を NULL 可に(教職員は空) |
| ADR-0025 申込締切 | `イベント.申込締切` は NULL 可。空なら開始日時まで受け付ける(保存時に開始日時を入れない。開始日時を変えても締切がずれない) |
| ADR-0029 予定のカテゴリ | `ユーザー予定.カテゴリ` を 1〜6 に制限 |
| ADR-0030 イベントの中止 | `イベント` に 状態・中止理由・中止日時 を追加 |
| ADR-0009 取り消し・解除は物理削除、アカウント削除などは論理削除 | `いいね`・`共有`・`フォロー` は、取り消し・解除なら行を消し(DELETE)、アカウントや投稿・イベントの削除なら 削除フラグ・削除日時 を入れて残す(30 日以内の復元のため。sd02・sd23)。2026-12-07 の版で誤って 2 列を外していたので戻した |
| ADR-0040 施設利用予定の時間 | `利用日`・`利用時間` を `開始日時`・`終了日時` に変えた |
| 所属(product-specs/アカウントと設定.md、#79) | `所属クラス` を `所属学科`(カレッジ・学科)に変え、`学年` を `プロフィール` に移した |
| 施設の選択(product-specs/施設.md) | 部屋も屋外の場所も `施設` に持つ。屋外の場所は 建物ID・階数 が空。`イベント`・`施設利用予定` の `部屋` を外し、`施設利用予定.ひとこと` を NULL 不可にした |
| 写真・動画の数(product-specs/投稿とDM.md) | `写真・動画.種類` を追加。投稿にも DM にも、写真 4 枚まで か 動画 1 つ |
| イベントの開催形式(product-specs/イベント.md、#86) | `イベント` に 開催形式・場所 を追加し、施設ID を NULL 可に。学内は施設、学外・オンラインは場所が入る |
| 権限申請の承認 | `申請承認記録.判定` を外した(却下が無く、行があれば承認。sd33) |
| ADR-0033 多重度の直し | `質問通報` を追加(通報された質問・回答の質問ID)。Googleアカウントにユーザーがいなくてもよい(管理者だけのアカウント)。写真・動画は投稿か DM のどちらか片方に属し、投稿 1 つに 4 枚まで |
| ADR-0034 足りない制約 | 重複禁止を 8 本、行の制約(CHECK)を足した。「片方だけ値が入る外部キー」「DM ルームの重複」「管理者メールの重複」を「まだ決めていないこと」から外した |
| ADR-0037 DM の通報 | `ダイレクトメッセージ通報` を追加 |
| ADR-0039 通知の起こした人 | `通知.起こした人ID` を追加(NULL 可。前日のお知らせなどには起こした人がいない) |
| ADR-0042 トークンと権限申請(#34) | `自動ログイントークン` を トークンそのものから `トークンのハッシュ`(SHA-256)に変え、`有効期限`(ログインから 30 日)を追加。`管理操作権限申請` に `対象管理者ID`(NULL 可。停止の申請で停止する管理者)を追加 |
| ADR-0043 混雑度状況の選び直し | 列は変えない。`削除フラグ` は管理者が消す(sd37)ときに立て、本人が選び直す(sd13)ときに外して上書きする。履歴は持たない |
| 公開範囲(product-specs/アカウントと設定.md、#34) | `公開先` を追加。公開範囲は 1=学内全体、2=選んだ学科だけ。カレッジを選んだら、その学科を全部入れる |
| 関係の読み方(先生のレビュー) | 図の下に「関係の読み方」を足した。記号の読み方と、1 対 1 の一覧、多対多の一覧(間の表と、結ぶキー)。図と表は変えない |
| ADR-0051 管理者操作ログの対象 | `管理者操作ログ.対象`(VARCHAR・空でもよい)を `対象ID`(INT・空は不可、外部キーなし)に変えた。管理者操作種別(1〜13)ごとに対象の表が決まる(admin-operation-log-targets.md) |
| ADR-0048 物理名を論理名に合わせる | `name` → `building_name`・`facility_name` など、`status` → `user_status`・`participation_status` など、32 列の物理名に表の名前を付けた。一覧は ADR-0048 |
| ADR-0047 どちらか片方を指す表を分ける | `いいね` → `投稿いいね`・`イベントいいね`、`共有` → `投稿共有`・`イベント共有`、`公開先` → `投稿公開先`・`イベント公開先`、`写真・動画` → `投稿の写真・動画`・`ダイレクトメッセージの写真・動画`。いいねID・共有ID・公開先ID・ファイルID をなくし、親のキーを使った複合キーにした。「どちらか片方」の CHECK はなくなった |
| 施設の意味(product-specs/施設.md、#113、先生のレビュー) | 名前は変えず、`施設` の表に「部屋・屋外の場所・共有施設を入れる、建物 → 階 → 施設 の順」という説明を足した。列は変えない |
| ADR-0087 Googleアカウントの主キー | `Googleアカウント` の GoogleアカウントID を自前の番号(自動採番)にし、Google の sub は Google識別子(重複禁止)を足して入れる。`ユーザー`・`管理者` の GoogleアカウントID も番号になる |
| ADR-0053 通報は 6 表のまま | 表・列は変えない。共通の `通報` と対象ごとの 5 表に分ける理由を ADR に書いた(#115) |
| ADR-0052 使わない列をなくす | `プロフィール` の サークル・部活・削除フラグ・削除日時、`通知種別設定` の オン、`管理操作権限申請` の 承認数 を削除。`投稿` の 公開フラグ を 下書きフラグ に変えた(真偽は逆)。`アンケート投票` の主キーから 選択肢表示順 を外した(1 人 1 票) |
| ADR-0050 利用停止を人に持たせる | `ユーザー` の ユーザー状態・停止理由・停止日時 を `Googleアカウント` に移した。停止は人(Googleアカウント)への処分で、アカウントを削除して作り直しても(次の世代でも)続く。削除フラグ・削除日時 は世代ごとのことなので `ユーザー` に残す |
| ADR-0049 管理者の権限をなくす | `管理者.権限`(1=全権限、2=閲覧のみ)を削除。権限で止める画面・処理が無く、管理者の追加・停止は 2 名の承認(sd33)で守っているため。管理者どうしに上下は無い |
| ADR-0046 ユーザーと管理者の表 | 先生のレビュー(2 表なのは方針があるのか)を受けて、2 表のままにする理由(やることが違う・外部キーで守れる・権限を分ける)を ADR に書いた。共通部分が Googleアカウント 表にまとめてあることは 管理者 の表の説明に書いた。班で合意。表は変えない |
| 図の線(2026-12-10、先生のレビュー) | 同じ表どうしの 2 本の線(フォロー・相手別通知設定・通知・ダイレクトメッセージルーム・管理操作権限申請)を 1 本にし、線の上の役割の名前を消した。列は変えない |
| ADR-0045 項目名の区別 | 名称 → 建物名・施設名・イベント名、日時 → いいね日時・承認日時など、状態 → ユーザー状態・参加状態など、あいまいな論理名 42 か所に表の名前を付けた。物理名・外部キーの名前は変えない |
| ADR-0044 主キーの選び方 | `検索履歴` の 検索履歴ID をなくし、主キーを ユーザーID + キーワード にした。行の制約に、イベントの日時の順と中止理由、予定の日時の順、ユーザーの停止理由を足した |
| ADR-0031 再参加 | `イベント参加` の主キーはそのまま。状態は 参加・取消。参加者・参加人数を数えるときは状態が参加の行だけ |

## 図
実線 = 識別関係(親のキーが子の主キーに入る)、点線 = 非識別関係。表の中身(型・NULL)は下の「表の定義」に書いた。
線の上には役割を書かない。どの列がどの表を指すかは「表の定義」の「FK→」で見る。1 つの表が同じ表を 2 回指すとき(例: フォローの フォローする人ID と フォローされる人ID)も、線は 1 本にする。そのときの多重度は強いほう(必須)に合わせる。通知の 起こした人ID や権限申請の 対象管理者ID のように、もう片方の列は空でもよいことがあるので、空を許すかは表の定義の NULL を見る。

```mermaid
erDiagram
    google_accounts["Googleアカウント"] {
        INT google_account_id PK "GoogleアカウントID"
        VARCHAR(255) google_sub "Google識別子"
        VARCHAR(255) google_email "Googleメールアドレス"
        INT user_status "ユーザー状態"
        VARCHAR(500) suspend_reason "停止理由"
        TIMESTAMP suspended_at "停止日時"
    }
    users["ユーザー"] {
        INT user_id PK "ユーザーID"
        INT google_account_id FK "GoogleアカウントID"
        INT generation "世代番号"
        INT user_type "区分"
        VARCHAR(20) student_number "学籍番号"
        BOOLEAN notify_on "通知オン"
        TIMESTAMP created_at "ユーザー登録日時"
        BOOLEAN is_deleted "削除フラグ"
        TIMESTAMP deleted_at "削除日時"
    }
    admins["管理者"] {
        INT admin_id PK "管理者ID"
        INT google_account_id FK "GoogleアカウントID"
        VARCHAR(255) admin_email "管理者メールアドレス"
        VARCHAR(100) admin_name "名前"
        VARCHAR(500) image_url "画像アドレス"
        INT admin_status "管理者状態"
        TIMESTAMP created_at "管理者登録日時"
        TIMESTAMP last_login_at "最終ログイン日時"
    }
    auto_login_tokens["自動ログイントークン"] {
        CHAR(64) token_hash PK "トークンのハッシュ"
        INT user_id FK "ユーザーID"
        INT admin_id FK "管理者ID"
        TIMESTAMP logged_in_at "ログイン日時"
        TIMESTAMP expires_at "有効期限"
    }
    user_operation_logs["ユーザー操作ログ"] {
        INT log_id PK "ユーザー操作ログID"
        INT user_id FK "ユーザーID"
        TIMESTAMP logged_at "ユーザー操作日時"
        INT operation "ユーザー操作種別"
        VARCHAR(2000) operation_detail "ユーザー操作内容"
    }
    admin_operation_logs["管理者操作ログ"] {
        INT log_id PK "管理者操作ログID"
        INT admin_id FK "管理者ID"
        TIMESTAMP logged_at "管理者操作日時"
        INT operation "管理者操作種別"
        INT target_id "対象ID"
        VARCHAR(2000) operation_detail "管理者操作内容"
    }
    admin_operation_permission_requests["管理操作権限申請"] {
        INT request_id PK "申請ID"
        INT requester_id FK "申請者ID"
        INT target_admin_id FK "対象管理者ID"
        INT requested_operation "申請操作種別"
        VARCHAR(500) target_detail "対象の内容"
        VARCHAR(500) request_reason "申請理由"
        TIMESTAMP requested_at "権限申請日時"
        INT request_status "ステータス"
    }
    request_approvals["申請承認記録"] {
        INT approver_id PK,FK "承認者ID"
        INT request_id PK,FK "申請ID"
        TIMESTAMP decided_at "承認日時"
    }
    departments["所属学科"] {
        INT department_id PK "学科ID"
        VARCHAR(100) college "カレッジ"
        VARCHAR(100) department_name "学科"
    }
    profiles["プロフィール"] {
        INT user_id PK,FK "ユーザーID"
        INT department_id FK "学科ID"
        VARCHAR(100) display_name "表示名"
        INT grade "学年"
        VARCHAR(200) bio "自己紹介"
        VARCHAR(500) icon_url "アイコン画像アドレス"
        VARCHAR(500) header_url "ヘッダー画像アドレス"
        INT following_count "フォロー数"
        INT follower_count "フォロワー数"
    }
    user_notification_settings["相手別通知設定"] {
        INT target_user_id PK,FK "通知対象ユーザーID"
        INT setter_id PK,FK "設定した人ID"
        TIMESTAMP created_at "設定登録日時"
    }
    notification_type_settings["通知種別設定"] {
        INT user_id PK,FK "ユーザーID"
        INT notification_kind PK "通知種別"
    }
    follows["フォロー"] {
        INT followee_id PK,FK "フォローされる人ID"
        INT follower_id PK,FK "フォローする人ID"
        TIMESTAMP followed_at "フォロー日時"
        BOOLEAN is_deleted "削除フラグ"
        TIMESTAMP deleted_at "削除日時"
    }
    notifications["通知"] {
        INT notification_id PK "通知ID"
        INT to_user_id FK "宛先ユーザーID"
        INT actor_user_id FK "起こした人ID"
        INT post_id FK "投稿ID"
        INT event_id FK "イベントID"
        INT notification_kind "通知種類"
        VARCHAR(500) notification_detail "通知内容"
        BOOLEAN is_read "通知既読"
        TIMESTAMP created_at "発生日時"
    }
    search_histories["検索履歴"] {
        INT user_id PK,FK "ユーザーID"
        VARCHAR(255) keyword PK "キーワード"
        TIMESTAMP searched_at "検索日時"
    }
    user_schedules["ユーザー予定"] {
        INT schedule_id PK "予定ID"
        INT user_id FK "ユーザーID"
        VARCHAR(255) schedule_title "タイトル"
        INT category "カテゴリ"
        TIMESTAMP starts_at "開始日時"
        TIMESTAMP ends_at "終了日時"
        BOOLEAN all_day "終日"
        VARCHAR(255) schedule_place "予定場所"
        VARCHAR(200) memo "メモ"
        BOOLEAN is_deleted "削除フラグ"
        TIMESTAMP deleted_at "削除日時"
    }
    direct_message_rooms["ダイレクトメッセージルーム"] {
        INT direct_message_room_id PK "ダイレクトメッセージルームID"
        INT member1_id FK "参加者1ID"
        INT member2_id FK "参加者2ID"
        TIMESTAMP created_at "作成日時"
        TIMESTAMP last_message_at "最新メッセージ日時"
    }
    direct_messages["ダイレクトメッセージ"] {
        INT direct_message_id PK "ダイレクトメッセージID"
        INT direct_message_room_id FK "ダイレクトメッセージルームID"
        INT sender_id FK "送信者ID"
        VARCHAR(300) message_body "メッセージ本文"
        TIMESTAMP sent_at "送信日時"
        BOOLEAN is_read "メッセージ既読"
        BOOLEAN is_deleted "削除フラグ"
        TIMESTAMP deleted_at "削除日時"
    }
    posts["投稿"] {
        INT post_id PK "投稿ID"
        INT author_id FK "投稿者ID"
        INT reply_to_id FK "返信先投稿ID"
        VARCHAR(300) post_body "投稿本文"
        TIMESTAMP posted_at "投稿日時"
        TIMESTAMP updated_at "更新日時"
        INT like_count "いいね数"
        INT share_count "共有数"
        INT visibility "公開範囲"
        BOOLEAN is_draft "下書きフラグ"
        BOOLEAN is_pinned "固定フラグ"
        VARCHAR(255) post_place "投稿場所"
        BOOLEAN is_deleted "削除フラグ"
        TIMESTAMP deleted_at "削除日時"
    }
    post_media_files["投稿の写真・動画"] {
        INT post_id PK,FK "投稿ID"
        INT sort_order PK "ファイル表示順"
        INT file_kind "ファイル種類"
        VARCHAR(500) file_url "ファイルアドレス"
    }
    direct_message_media_files["ダイレクトメッセージの写真・動画"] {
        INT direct_message_id PK,FK "ダイレクトメッセージID"
        INT sort_order PK "ファイル表示順"
        INT file_kind "ファイル種類"
        VARCHAR(500) file_url "ファイルアドレス"
    }
    poll_options["アンケート選択肢"] {
        INT post_id PK,FK "投稿ID"
        INT sort_order PK "選択肢表示順"
        VARCHAR(30) option_text "選択肢"
    }
    poll_votes["アンケート投票"] {
        INT user_id PK,FK "ユーザーID"
        INT post_id PK,FK "投稿ID"
        INT sort_order FK "選択肢表示順"
        TIMESTAMP voted_at "投票日時"
        BOOLEAN is_deleted "削除フラグ"
        TIMESTAMP deleted_at "削除日時"
    }
    post_likes["投稿いいね"] {
        INT user_id PK,FK "ユーザーID"
        INT post_id PK,FK "投稿ID"
        TIMESTAMP liked_at "いいね日時"
        BOOLEAN is_deleted "削除フラグ"
        TIMESTAMP deleted_at "削除日時"
    }
    event_likes["イベントいいね"] {
        INT user_id PK,FK "ユーザーID"
        INT event_id PK,FK "イベントID"
        TIMESTAMP liked_at "いいね日時"
        BOOLEAN is_deleted "削除フラグ"
        TIMESTAMP deleted_at "削除日時"
    }
    post_shares["投稿共有"] {
        INT user_id PK,FK "ユーザーID"
        INT post_id PK,FK "投稿ID"
        TIMESTAMP shared_at "共有日時"
        BOOLEAN is_deleted "削除フラグ"
        TIMESTAMP deleted_at "削除日時"
    }
    event_shares["イベント共有"] {
        INT user_id PK,FK "ユーザーID"
        INT event_id PK,FK "イベントID"
        TIMESTAMP shared_at "共有日時"
        BOOLEAN is_deleted "削除フラグ"
        TIMESTAMP deleted_at "削除日時"
    }
    post_visibility_targets["投稿公開先"] {
        INT post_id PK,FK "投稿ID"
        INT department_id PK,FK "学科ID"
    }
    event_visibility_targets["イベント公開先"] {
        INT event_id PK,FK "イベントID"
        INT department_id PK,FK "学科ID"
    }
    reports["通報"] {
        INT report_id PK "通報ID"
        INT reporter_id FK "通報者ID"
        INT report_reason "通報理由"
        VARCHAR(500) report_detail "詳細"
        TIMESTAMP reported_at "通報日時"
        INT report_status "処理状況"
        VARCHAR(500) action_detail "対応内容"
    }
    post_reports["投稿通報"] {
        INT report_id PK,FK "通報ID"
        INT post_id FK "投稿ID"
    }
    event_reports["イベント通報"] {
        INT report_id PK,FK "通報ID"
        INT event_id FK "イベントID"
    }
    user_reports["ユーザー通報"] {
        INT report_id PK,FK "通報ID"
        INT reported_user_id FK "通報されたユーザーID"
    }
    question_reports["質問通報"] {
        INT report_id PK,FK "通報ID"
        INT question_id FK "質問ID"
    }
    direct_message_reports["ダイレクトメッセージ通報"] {
        INT report_id PK,FK "通報ID"
        INT direct_message_id FK "ダイレクトメッセージID"
    }
    events["イベント"] {
        INT event_id PK "イベントID"
        INT organizer_id FK "主催者ID"
        INT facility_id FK "施設ID"
        VARCHAR(255) event_title "イベント名"
        VARCHAR(100) organizer_display_name "主催者の表示名"
        VARCHAR(500) cover_image_url "カバー画像アドレス"
        TIMESTAMP starts_at "開始日時"
        TIMESTAMP ends_at "終了日時"
        TIMESTAMP doors_open_at "開場時刻"
        INT venue_type "開催形式"
        VARCHAR(500) event_place "開催場所"
        INT visibility "公開範囲"
        BOOLEAN has_capacity "人数制限"
        INT capacity "定員"
        TIMESTAMP entry_deadline "申込締切"
        VARCHAR(800) description "説明"
        INT event_status "イベント状態"
        VARCHAR(500) cancel_reason "中止理由"
        TIMESTAMP canceled_at "中止日時"
        INT like_count "いいね数"
        INT share_count "共有数"
        TIMESTAMP posted_at "投稿日時"
        BOOLEAN is_deleted "削除フラグ"
        TIMESTAMP deleted_at "削除日時"
    }
    event_participations["イベント参加"] {
        INT user_id PK,FK "ユーザーID"
        INT event_id PK,FK "イベントID"
        INT participation_status "参加状態"
        TIMESTAMP applied_at "参加申請日時"
        BOOLEAN is_deleted "削除フラグ"
        TIMESTAMP deleted_at "削除日時"
    }
    event_announcements["イベントお知らせ"] {
        INT announcement_id PK "お知らせID"
        INT event_id FK "イベントID"
        INT author_id FK "投稿者ID"
        VARCHAR(300) announcement_body "お知らせ本文"
        TIMESTAMP posted_at "投稿日時"
        BOOLEAN is_deleted "削除フラグ"
        TIMESTAMP deleted_at "削除日時"
    }
    event_questions["イベント質問"] {
        INT question_id PK "質問ID"
        INT event_id FK "イベントID"
        INT author_id FK "投稿者ID"
        INT reply_to_id FK "返信先質問ID"
        VARCHAR(300) question_body "質問本文"
        TIMESTAMP posted_at "投稿日時"
        BOOLEAN is_deleted "削除フラグ"
        TIMESTAMP deleted_at "削除日時"
    }
    facility_use_plans["施設利用予定"] {
        INT use_plan_id PK "施設利用予定ID"
        INT author_id FK "投稿者ID"
        INT facility_id FK "施設ID"
        TIMESTAMP starts_at "開始日時"
        TIMESTAMP ends_at "終了日時"
        VARCHAR(50) comment "ひとこと"
        TIMESTAMP posted_at "投稿日時"
        BOOLEAN is_deleted "削除フラグ"
        TIMESTAMP deleted_at "削除日時"
    }
    congestion_statuses["混雑度状況"] {
        INT facility_id PK,FK "施設ID"
        INT user_id PK,FK "ユーザーID"
        INT level "混雑度"
        TIMESTAMP selected_at "選択日時"
        BOOLEAN is_deleted "削除フラグ"
        TIMESTAMP deleted_at "削除日時"
    }
    buildings["建物"] {
        INT building_id PK "建物ID"
        VARCHAR(100) building_name "建物名"
        VARCHAR(100) map_position "マップ上の位置"
    }
    floors["階"] {
        INT building_id PK,FK "建物ID"
        INT floor_number PK "階数"
    }
    facilities["施設"] {
        INT facility_id PK "施設ID"
        INT building_id FK "建物ID"
        INT floor_number FK "階数"
        VARCHAR(100) facility_name "施設名"
        INT facility_kind "施設種類"
    }
    google_accounts ||..o{ users : ""
    google_accounts |o..o| admins : ""
    users |o..o{ auto_login_tokens : ""
    admins |o..o{ auto_login_tokens : ""
    users ||..o{ user_operation_logs : ""
    admins ||..o{ admin_operation_logs : ""
    admins ||..o{ admin_operation_permission_requests : ""
    admin_operation_permission_requests ||--o{ request_approvals : ""
    admins ||--o{ request_approvals : ""
    users ||--|| profiles : ""
    departments |o..o{ profiles : ""
    users ||--o{ user_notification_settings : ""
    users ||--o{ notification_type_settings : ""
    users ||--o{ follows : ""
    users ||..o{ notifications : ""
    posts |o..o{ notifications : ""
    events |o..o{ notifications : ""
    users ||--o{ search_histories : ""
    users ||..o{ user_schedules : ""
    users ||..o{ direct_message_rooms : ""
    direct_message_rooms ||..o{ direct_messages : ""
    users ||..o{ direct_messages : ""
    users ||..o{ posts : ""
    posts |o..o{ posts : ""
    posts ||--o{ post_media_files : ""
    posts ||--o{ poll_options : ""
    poll_options ||..o{ poll_votes : ""
    users ||--o{ poll_votes : ""
    direct_messages ||--o{ direct_message_media_files : ""
    users ||--o{ post_likes : ""
    posts ||--o{ post_likes : ""
    users ||--o{ event_likes : ""
    events ||--o{ event_likes : ""
    posts ||--o{ post_visibility_targets : ""
    departments ||--o{ post_visibility_targets : ""
    events ||--o{ event_visibility_targets : ""
    departments ||--o{ event_visibility_targets : ""
    users ||--o{ post_shares : ""
    posts ||--o{ post_shares : ""
    users ||--o{ event_shares : ""
    events ||--o{ event_shares : ""
    users ||..o{ reports : ""
    posts ||..o{ post_reports : ""
    events ||..o{ event_reports : ""
    users ||..o{ user_reports : ""
    event_questions ||..o{ question_reports : ""
    direct_messages ||..o{ direct_message_reports : ""
    users ||..o{ events : ""
    facilities |o..o{ events : ""
    events ||--o{ event_participations : ""
    users ||--o{ event_participations : ""
    events ||..o{ event_announcements : ""
    users ||..o{ event_announcements : ""
    events ||..o{ event_questions : ""
    users ||..o{ event_questions : ""
    event_questions |o..o{ event_questions : ""
    users ||..o{ facility_use_plans : ""
    facilities ||..o{ facility_use_plans : ""
    users ||--o{ congestion_statuses : ""
    facilities ||--o{ congestion_statuses : ""
    buildings ||--|{ floors : ""
    floors |o..o{ facilities : ""
    reports ||--o| post_reports : ""
    reports ||--o| event_reports : ""
    reports ||--o| user_reports : ""
    reports ||--o| question_reports : ""
    reports ||--o| direct_message_reports : ""
```

## 関係の読み方
線のほとんどは 1 対多。1 対 1 と多対多は、下の一覧にまとめた。

### 記号
記号は線の両端に付き、**その端の表が、相手の 1 行に対していくつ対応するか**を表す。左の端では向きが逆に書かれる(左の `|o` と右の `o|` は同じ「0 か 1 つ」)。
例: `users ||..o{ posts` は、users 側の `||` が「投稿 1 つに対してユーザーはちょうど 1 人」、posts 側の `o{` が「ユーザー 1 人に対して投稿は 0 個以上」。

| 図の記号 | 読み方 | この図の例 |
|---|---|---|
| `\|\|` | ちょうど 1 つ | ユーザー → プロフィール |
| `o\|`(左の端では `\|o`) | 0 か 1 つ | 通報 → 投稿通報 |
| `o{` | 0 個以上 | ユーザー → 投稿 |
| `\|{` | 1 個以上 | 建物 → 階 |
| 実線 | 親のキーが、子の主キーに入る | 投稿 → アンケート選択肢 |
| 点線 | 親のキーは、子のふつうの列 | ユーザー → 投稿 |

「この図の例」の矢印は、左が線の左の端の表、右が右の端の表。記号は、右の端の表(矢印の先)に付いているもの。

### 1 対 1
| 関係 | 図の記号 | 2 つの表の分け方 |
|---|---|---|
| ユーザー ― プロフィール | `\|\|--\|\|` | ユーザー はアカウントの情報(世代・区分・削除など)、プロフィール は画面に出す情報(表示名・学科・学年など)を持つ |
| Googleアカウント ― 管理者 | `\|o..o\|` | 管理者は、まだ Google でログインしていなければ Googleアカウント とつながらない(0 か 1 つ)。Googleアカウント の多くは学生のもので、管理者とはつながらない(ADR-0046) |
| 通報 ― 投稿通報・イベント通報・ユーザー通報・質問通報・ダイレクトメッセージ通報 | `\|\|--o\|` | 共通の部分(通報者・理由・状態など)を親の 通報 に、対象ごとの部分を子に持つ。子の主キーは親の通報ID と同じ。分ける理由は ADR-0053。1 件の通報が子のどれか 1 つだけを持つかは、まだ DB で守っていない(ADR-0034 で未決定) |

建物 → 階 は 1 対多だが、建物には階が必ず 1 つ以上あるので、記号が `\|\|--\|{`(1 個以上)になっている。

### 多対多
多対多を直接つなぐ線は無い。間に表をはさみ、1 対多の線 2 本にほどいている(ユーザー × ユーザー の 3 組は、同じ表どうしの線を 1 本にまとめる決まりなので、図では ユーザー から間の表への線が 1 本だけ)。どのキーとどのキーで結ぶかは、間の表の主キーで表す(ダイレクトメッセージルーム は、主キーが自前の ID なので、重複禁止の列で表す)。
| 多対多 | 間の表 | 主キー(結ぶキー) |
|---|---|---|
| ユーザー × ユーザー | フォロー | フォローされる人ID + フォローする人ID |
| ユーザー × ユーザー | 相手別通知設定(ベル) | 通知対象ユーザーID + 設定した人ID |
| ユーザー × 投稿 | 投稿いいね | ユーザーID + 投稿ID |
| ユーザー × 投稿 | 投稿共有 | ユーザーID + 投稿ID |
| ユーザー × イベント | イベントいいね | ユーザーID + イベントID |
| ユーザー × イベント | イベント共有 | ユーザーID + イベントID |
| ユーザー × イベント | イベント参加 | ユーザーID + イベントID |
| ユーザー × アンケート選択肢 | アンケート投票 | ユーザーID + 投稿ID(1 人 1 票なので、選択肢表示順 は主キーに入れない。投稿ID + 選択肢表示順 で アンケート選択肢 を指す。ADR-0052) |
| ユーザー × 施設 | 混雑度状況 | 施設ID + ユーザーID |
| 投稿 × 所属学科 | 投稿公開先 | 投稿ID + 学科ID |
| イベント × 所属学科 | イベント公開先 | イベントID + 学科ID |
| 管理者 × 管理者操作権限申請 | 申請承認記録 | 承認者ID + 申請ID |
| ユーザー × ユーザー | ダイレクトメッセージルーム | 参加者1ID + 参加者2ID(主キーではなく重複禁止 `ak_direct_message_rooms_members`。主キーは ダイレクトメッセージルームID) |

主キーが複合キーでも、多対多をほどく表ではないもの(親 1 つに子が並ぶ表)は、上の一覧に入れていない。2 つの表を指していても、同じ組が何度出てもよい記録の表(施設利用予定 = ユーザー × 施設、投稿 など)も入れていない。
例: 階(建物ID + 階数)、アンケート選択肢(投稿ID + 選択肢表示順)、投稿の写真・動画(投稿ID + ファイル表示順)、検索履歴(ユーザーID + キーワード)、通知種別設定(ユーザーID + 通知種別)。

## 表の定義
キー: PK = 主キー、FK = 外部キー(参照先の表)。NULL: 「不可」は NOT NULL。
型の読み替え(#28。マイグレーション 0001): この図の TIMESTAMP は、DB では時差つきの TIMESTAMPTZ にする。主キーの INT(自動採番)とそれを指す外部キーは BIGINT、それ以外の INT は INTEGER にする。
主キー: 行が 1 つに決まる自然な列の組があれば複合キー、なければ ID(どの表がどちらかと理由は ADR-0044)。「投稿かイベントのどちらか片方」のような、どちらか片方を指す外部キーは持たず、親ごとに表を分ける(ADR-0047)。
項目名(論理名、ADR-0045): ほかの表と同じ名前で意味があいまいなもの(名称・日時・状態・本文など)は、表の名前を付けて区別する(例: 建物名・施設名・イベント名)。外部キーは、指している表の主キーと同じ名前にする(役割を表したいときや、同じ表を 2 回以上指すときは 投稿者ID・主催者ID のように役割の名前を付ける)。削除フラグ・削除日時・投稿日時・開始日時・終了日時・いいね数・共有数・公開範囲は、どの表でも意味が同じなのでそのままにする。
物理名(英語の列名、ADR-0048): 論理名に合わせる。論理名に表の名前を付けた列は、物理名にも付ける(例: 建物名 = `building_name`、参加状態 = `participation_status`)。表をつないで読んだときに列名がぶつからないようにするため。どの表でも意味が同じ列(`is_deleted`・`deleted_at`・`created_at`・`is_read` など)は短いままにする。ユーザー操作ログ と 管理者操作ログ は対になる表なので、`logged_at`・`operation`・`operation_detail` を同じ名前にする(論理名は表ごと。`operation` の番号の一覧も表ごとに違う)。

### Googleアカウント(`google_accounts`)
人(学校の Google アカウント)1 人に 1 行。ユーザーの利用停止はここに持つ(ADR-0050)。停止は人への処分なので、アカウントを削除して作り直しても(ユーザーが次の世代になっても)続く。
ユーザー状態は **ユーザーとしての** 状態で、管理者としての状態は `管理者.管理者状態` に別に持つ(SNS で停止された先生も、管理画面には入れる)。
GoogleアカウントID は自前の番号。Google が人ごとに付ける変わらない値(ID トークンの sub)は Google識別子 に入れ、ログインのときはこれで探す(ADR-0087)。
| 論理名 | 物理名 | 型 | NULL | キー |
|---|---|---|---|---|
| GoogleアカウントID | `google_account_id` | INT | 不可 | PK |
| Google識別子 | `google_sub` | VARCHAR(255) | 不可 |  |
| Googleメールアドレス | `google_email` | VARCHAR(255) | 不可 |  |
| ユーザー状態 | `user_status` | INT | 不可 |  |
| 停止理由 | `suspend_reason` | VARCHAR(500) | 可 |  |
| 停止日時 | `suspended_at` | TIMESTAMP | 可 |  |

### ユーザー(`users`)
| 論理名 | 物理名 | 型 | NULL | キー |
|---|---|---|---|---|
| ユーザーID | `user_id` | INT | 不可 | PK |
| GoogleアカウントID | `google_account_id` | INT | 不可 | FK→Googleアカウント |
| 世代番号 | `generation` | INT | 不可 |  |
| 区分 | `user_type` | INT | 不可 |  |
| 学籍番号 | `student_number` | VARCHAR(20) | 可 |  |
| 通知オン | `notify_on` | BOOLEAN | 不可 |  |
| ユーザー登録日時 | `created_at` | TIMESTAMP | 不可 |  |
| 削除フラグ | `is_deleted` | BOOLEAN | 不可 |  |
| 削除日時 | `deleted_at` | TIMESTAMP | 可 |  |

### 管理者(`admins`)
ユーザーと別の表にしている理由は ADR-0046(やることが違う・ユーザーだけを指す外部キーで守れる・権限を分ける)。共通の「アカウント」部分(GoogleアカウントID・メールアドレス)は `Googleアカウント` 表に 1 つにまとめてあり、分けているのは役割ごとの列だけ。管理者はほかの管理者が先にメールアドレスで登録し、初めてログインするまで GoogleアカウントID が空なので、メールアドレスを管理者の表にも持つ。同じメールアドレスでユーザーと管理者の両方に登録できる。
| 論理名 | 物理名 | 型 | NULL | キー |
|---|---|---|---|---|
| 管理者ID | `admin_id` | INT | 不可 | PK |
| GoogleアカウントID | `google_account_id` | INT | 可 | FK→Googleアカウント |
| 管理者メールアドレス | `admin_email` | VARCHAR(255) | 不可 |  |
| 名前 | `admin_name` | VARCHAR(100) | 不可 |  |
| 画像アドレス | `image_url` | VARCHAR(500) | 可 |  |
| 管理者状態 | `admin_status` | INT | 不可 |  |
| 管理者登録日時 | `created_at` | TIMESTAMP | 不可 |  |
| 最終ログイン日時 | `last_login_at` | TIMESTAMP | 可 |  |

### 自動ログイントークン(`auto_login_tokens`)
| 論理名 | 物理名 | 型 | NULL | キー |
|---|---|---|---|---|
| トークンのハッシュ | `token_hash` | CHAR(64) | 不可 | PK |
| ユーザーID | `user_id` | INT | 可 | FK→ユーザー |
| 管理者ID | `admin_id` | INT | 可 | FK→管理者 |
| ログイン日時 | `logged_in_at` | TIMESTAMP | 不可 |  |
| 有効期限 | `expires_at` | TIMESTAMP | 不可 |  |

### ユーザー操作ログ(`user_operation_logs`)
対象の列は持たず、何に対する操作かは ユーザー操作内容 に書く。ログ閲覧(sd29)の「対象」にも、これを出す。
| 論理名 | 物理名 | 型 | NULL | キー |
|---|---|---|---|---|
| ユーザー操作ログID | `log_id` | INT | 不可 | PK |
| ユーザーID | `user_id` | INT | 不可 | FK→ユーザー |
| ユーザー操作日時 | `logged_at` | TIMESTAMP | 不可 |  |
| ユーザー操作種別 | `operation` | INT | 不可 |  |
| ユーザー操作内容 | `operation_detail` | VARCHAR(2000) | 可 |  |

### 管理者操作ログ(`admin_operation_logs`)
対象ID に入れるのは、管理者操作種別で決まる表の ID(一覧は [admin-operation-log-targets.md](admin-operation-log-targets.md))。いくつもの表を指し、ログは対象が消えても残すので、外部キーは付けない(ADR-0051)。
| 論理名 | 物理名 | 型 | NULL | キー |
|---|---|---|---|---|
| 管理者操作ログID | `log_id` | INT | 不可 | PK |
| 管理者ID | `admin_id` | INT | 不可 | FK→管理者 |
| 管理者操作日時 | `logged_at` | TIMESTAMP | 不可 |  |
| 管理者操作種別 | `operation` | INT | 不可 |  |
| 対象ID | `target_id` | INT | 不可 |  |
| 管理者操作内容 | `operation_detail` | VARCHAR(2000) | 可 |  |

### 管理操作権限申請(`admin_operation_permission_requests`)
| 論理名 | 物理名 | 型 | NULL | キー |
|---|---|---|---|---|
| 申請ID | `request_id` | INT | 不可 | PK |
| 申請者ID | `requester_id` | INT | 不可 | FK→管理者 |
| 対象管理者ID | `target_admin_id` | INT | 可 | FK→管理者 |
| 申請操作種別 | `requested_operation` | INT | 不可 |  |
| 対象の内容 | `target_detail` | VARCHAR(500) | 不可 |  |
| 申請理由 | `request_reason` | VARCHAR(500) | 不可 |  |
| 権限申請日時 | `requested_at` | TIMESTAMP | 不可 |  |
| ステータス | `request_status` | INT | 不可 |  |

### 申請承認記録(`request_approvals`)
承認数は、この表の行を数える(ADR-0052)。
| 論理名 | 物理名 | 型 | NULL | キー |
|---|---|---|---|---|
| 承認者ID | `approver_id` | INT | 不可 | PK FK→管理者 |
| 申請ID | `request_id` | INT | 不可 | PK FK→管理操作権限申請 |
| 承認日時 | `decided_at` | TIMESTAMP | 不可 |  |

### 所属学科(`departments`)
| 論理名 | 物理名 | 型 | NULL | キー |
|---|---|---|---|---|
| 学科ID | `department_id` | INT | 不可 | PK |
| カレッジ | `college` | VARCHAR(100) | 不可 |  |
| 学科 | `department_name` | VARCHAR(100) | 不可 |  |

### プロフィール(`profiles`)
削除したかどうかは `ユーザー` の削除フラグで見る(ADR-0052)。
| 論理名 | 物理名 | 型 | NULL | キー |
|---|---|---|---|---|
| ユーザーID | `user_id` | INT | 不可 | PK FK→ユーザー |
| 学科ID | `department_id` | INT | 可 | FK→所属学科 |
| 表示名 | `display_name` | VARCHAR(100) | 不可 |  |
| 学年 | `grade` | INT | 可 |  |
| 自己紹介 | `bio` | VARCHAR(200) | 可 |  |
| アイコン画像アドレス | `icon_url` | VARCHAR(500) | 可 |  |
| ヘッダー画像アドレス | `header_url` | VARCHAR(500) | 可 |  |
| フォロー数 | `following_count` | INT | 不可 |  |
| フォロワー数 | `follower_count` | INT | 不可 |  |

### 相手別通知設定(`user_notification_settings`)
| 論理名 | 物理名 | 型 | NULL | キー |
|---|---|---|---|---|
| 通知対象ユーザーID | `target_user_id` | INT | 不可 | PK FK→ユーザー |
| 設定した人ID | `setter_id` | INT | 不可 | PK FK→ユーザー |
| 設定登録日時 | `created_at` | TIMESTAMP | 不可 |  |

### 通知種別設定(`notification_type_settings`)
オフにした種別だけ行を作る。行があればオフ、無ければオン(ADR-0019・ADR-0052)。
| 論理名 | 物理名 | 型 | NULL | キー |
|---|---|---|---|---|
| ユーザーID | `user_id` | INT | 不可 | PK FK→ユーザー |
| 通知種別 | `notification_kind` | INT | 不可 | PK |

### フォロー(`follows`)
| 論理名 | 物理名 | 型 | NULL | キー |
|---|---|---|---|---|
| フォローされる人ID | `followee_id` | INT | 不可 | PK FK→ユーザー |
| フォローする人ID | `follower_id` | INT | 不可 | PK FK→ユーザー |
| フォロー日時 | `followed_at` | TIMESTAMP | 不可 |  |
| 削除フラグ | `is_deleted` | BOOLEAN | 不可 |  |
| 削除日時 | `deleted_at` | TIMESTAMP | 可 |  |

### 通知(`notifications`)
| 論理名 | 物理名 | 型 | NULL | キー |
|---|---|---|---|---|
| 通知ID | `notification_id` | INT | 不可 | PK |
| 宛先ユーザーID | `to_user_id` | INT | 不可 | FK→ユーザー |
| 起こした人ID | `actor_user_id` | INT | 可 | FK→ユーザー |
| 投稿ID | `post_id` | INT | 可 | FK→投稿 |
| イベントID | `event_id` | INT | 可 | FK→イベント |
| 通知種類 | `notification_kind` | INT | 不可 |  |
| 通知内容 | `notification_detail` | VARCHAR(500) | 不可 |  |
| 通知既読 | `is_read` | BOOLEAN | 不可 |  |
| 発生日時 | `created_at` | TIMESTAMP | 不可 |  |

### 検索履歴(`search_histories`)
同じ言葉で検索し直したら、検索日時だけを上書きする(ADR-0044。「同じ言葉」は product-specs/検索.md)。
| 論理名 | 物理名 | 型 | NULL | キー |
|---|---|---|---|---|
| ユーザーID | `user_id` | INT | 不可 | PK、FK→ユーザー |
| キーワード | `keyword` | VARCHAR(255) | 不可 | PK |
| 検索日時 | `searched_at` | TIMESTAMP | 不可 |  |

### ユーザー予定(`user_schedules`)
| 論理名 | 物理名 | 型 | NULL | キー |
|---|---|---|---|---|
| 予定ID | `schedule_id` | INT | 不可 | PK |
| ユーザーID | `user_id` | INT | 不可 | FK→ユーザー |
| タイトル | `schedule_title` | VARCHAR(255) | 不可 |  |
| カテゴリ | `category` | INT | 不可 |  |
| 開始日時 | `starts_at` | TIMESTAMP | 不可 |  |
| 終了日時 | `ends_at` | TIMESTAMP | 不可 |  |
| 終日 | `all_day` | BOOLEAN | 不可 |  |
| 予定場所 | `schedule_place` | VARCHAR(255) | 可 |  |
| メモ | `memo` | VARCHAR(200) | 可 |  |
| 削除フラグ | `is_deleted` | BOOLEAN | 不可 |  |
| 削除日時 | `deleted_at` | TIMESTAMP | 可 |  |

### ダイレクトメッセージルーム(`direct_message_rooms`)
| 論理名 | 物理名 | 型 | NULL | キー |
|---|---|---|---|---|
| ダイレクトメッセージルームID | `direct_message_room_id` | INT | 不可 | PK |
| 参加者1ID | `member1_id` | INT | 不可 | FK→ユーザー |
| 参加者2ID | `member2_id` | INT | 不可 | FK→ユーザー |
| 作成日時 | `created_at` | TIMESTAMP | 不可 |  |
| 最新メッセージ日時 | `last_message_at` | TIMESTAMP | 可 |  |

### ダイレクトメッセージ(`direct_messages`)
| 論理名 | 物理名 | 型 | NULL | キー |
|---|---|---|---|---|
| ダイレクトメッセージID | `direct_message_id` | INT | 不可 | PK |
| ダイレクトメッセージルームID | `direct_message_room_id` | INT | 不可 | FK→ダイレクトメッセージルーム |
| 送信者ID | `sender_id` | INT | 不可 | FK→ユーザー |
| メッセージ本文 | `message_body` | VARCHAR(300) | 可 |  |
| 送信日時 | `sent_at` | TIMESTAMP | 不可 |  |
| メッセージ既読 | `is_read` | BOOLEAN | 不可 |  |
| 削除フラグ | `is_deleted` | BOOLEAN | 不可 |  |
| 削除日時 | `deleted_at` | TIMESTAMP | 可 |  |

### 投稿(`posts`)
更新日時は、公開した投稿の本文を直したときだけ入れる。入っていれば「編集済み」と表示する(product-specs/投稿とDM.md)。
| 論理名 | 物理名 | 型 | NULL | キー |
|---|---|---|---|---|
| 投稿ID | `post_id` | INT | 不可 | PK |
| 投稿者ID | `author_id` | INT | 不可 | FK→ユーザー |
| 返信先投稿ID | `reply_to_id` | INT | 可 | FK→投稿 |
| 投稿本文 | `post_body` | VARCHAR(300) | 不可 |  |
| 投稿日時 | `posted_at` | TIMESTAMP | 不可 |  |
| 更新日時 | `updated_at` | TIMESTAMP | 可 |  |
| いいね数 | `like_count` | INT | 不可 |  |
| 共有数 | `share_count` | INT | 不可 |  |
| 公開範囲 | `visibility` | INT | 不可 |  |
| 下書きフラグ | `is_draft` | BOOLEAN | 不可 |  |
| 固定フラグ | `is_pinned` | BOOLEAN | 不可 |  |
| 投稿場所 | `post_place` | VARCHAR(255) | 可 |  |
| 削除フラグ | `is_deleted` | BOOLEAN | 不可 |  |
| 削除日時 | `deleted_at` | TIMESTAMP | 可 |  |

### 投稿の写真・動画(`post_media_files`)
写真 4 枚まで か 動画 1 つ(ADR-0033・ADR-0047)。
| 論理名 | 物理名 | 型 | NULL | キー |
|---|---|---|---|---|
| 投稿ID | `post_id` | INT | 不可 | PK FK→投稿 |
| ファイル表示順 | `sort_order` | INT | 不可 | PK |
| ファイル種類 | `file_kind` | INT | 不可 |  |
| ファイルアドレス | `file_url` | VARCHAR(500) | 不可 |  |

### ダイレクトメッセージの写真・動画(`direct_message_media_files`)
写真 4 枚まで か 動画 1 つ(ADR-0033・ADR-0047)。
| 論理名 | 物理名 | 型 | NULL | キー |
|---|---|---|---|---|
| ダイレクトメッセージID | `direct_message_id` | INT | 不可 | PK FK→ダイレクトメッセージ |
| ファイル表示順 | `sort_order` | INT | 不可 | PK |
| ファイル種類 | `file_kind` | INT | 不可 |  |
| ファイルアドレス | `file_url` | VARCHAR(500) | 不可 |  |

### アンケート選択肢(`poll_options`)
| 論理名 | 物理名 | 型 | NULL | キー |
|---|---|---|---|---|
| 投稿ID | `post_id` | INT | 不可 | PK FK→投稿 |
| 選択肢表示順 | `sort_order` | INT | 不可 | PK |
| 選択肢 | `option_text` | VARCHAR(30) | 不可 |  |

### アンケート投票(`poll_votes`)
| 論理名 | 物理名 | 型 | NULL | キー |
|---|---|---|---|---|
| ユーザーID | `user_id` | INT | 不可 | PK FK→ユーザー |
| 投稿ID | `post_id` | INT | 不可 | PK FK→アンケート選択肢 |
| 選択肢表示順 | `sort_order` | INT | 不可 | FK→アンケート選択肢 |
| 投票日時 | `voted_at` | TIMESTAMP | 不可 |  |
| 削除フラグ | `is_deleted` | BOOLEAN | 不可 |  |
| 削除日時 | `deleted_at` | TIMESTAMP | 可 |  |

### 投稿公開先(`post_visibility_targets`)
公開範囲が「選んだ学科だけ」の投稿を見られる学科。カレッジを選んだときは、そのカレッジの学科を全部入れる。
| 論理名 | 物理名 | 型 | NULL | キー |
|---|---|---|---|---|
| 投稿ID | `post_id` | INT | 不可 | PK FK→投稿 |
| 学科ID | `department_id` | INT | 不可 | PK FK→所属学科 |

### イベント公開先(`event_visibility_targets`)
公開範囲が「選んだ学科だけ」のイベントを見られる学科。カレッジを選んだときは、そのカレッジの学科を全部入れる。
| 論理名 | 物理名 | 型 | NULL | キー |
|---|---|---|---|---|
| イベントID | `event_id` | INT | 不可 | PK FK→イベント |
| 学科ID | `department_id` | INT | 不可 | PK FK→所属学科 |

### 投稿いいね(`post_likes`)
| 論理名 | 物理名 | 型 | NULL | キー |
|---|---|---|---|---|
| ユーザーID | `user_id` | INT | 不可 | PK FK→ユーザー |
| 投稿ID | `post_id` | INT | 不可 | PK FK→投稿 |
| いいね日時 | `liked_at` | TIMESTAMP | 不可 |  |
| 削除フラグ | `is_deleted` | BOOLEAN | 不可 |  |
| 削除日時 | `deleted_at` | TIMESTAMP | 可 |  |

### イベントいいね(`event_likes`)
| 論理名 | 物理名 | 型 | NULL | キー |
|---|---|---|---|---|
| ユーザーID | `user_id` | INT | 不可 | PK FK→ユーザー |
| イベントID | `event_id` | INT | 不可 | PK FK→イベント |
| いいね日時 | `liked_at` | TIMESTAMP | 不可 |  |
| 削除フラグ | `is_deleted` | BOOLEAN | 不可 |  |
| 削除日時 | `deleted_at` | TIMESTAMP | 可 |  |

### 投稿共有(`post_shares`)
| 論理名 | 物理名 | 型 | NULL | キー |
|---|---|---|---|---|
| ユーザーID | `user_id` | INT | 不可 | PK FK→ユーザー |
| 投稿ID | `post_id` | INT | 不可 | PK FK→投稿 |
| 共有日時 | `shared_at` | TIMESTAMP | 不可 |  |
| 削除フラグ | `is_deleted` | BOOLEAN | 不可 |  |
| 削除日時 | `deleted_at` | TIMESTAMP | 可 |  |

### イベント共有(`event_shares`)
| 論理名 | 物理名 | 型 | NULL | キー |
|---|---|---|---|---|
| ユーザーID | `user_id` | INT | 不可 | PK FK→ユーザー |
| イベントID | `event_id` | INT | 不可 | PK FK→イベント |
| 共有日時 | `shared_at` | TIMESTAMP | 不可 |  |
| 削除フラグ | `is_deleted` | BOOLEAN | 不可 |  |
| 削除日時 | `deleted_at` | TIMESTAMP | 可 |  |

### 通報(`reports`)
同じ人は、同じ対象への未対応の通報がある間、重ねて通報できない。対象は子の表にあり DB の制約では守れないので、ctl で確かめる(product-specs/通報.md)。
| 論理名 | 物理名 | 型 | NULL | キー |
|---|---|---|---|---|
| 通報ID | `report_id` | INT | 不可 | PK |
| 通報者ID | `reporter_id` | INT | 不可 | FK→ユーザー |
| 通報理由 | `report_reason` | INT | 不可 |  |
| 詳細 | `report_detail` | VARCHAR(500) | 可 |  |
| 通報日時 | `reported_at` | TIMESTAMP | 不可 |  |
| 処理状況 | `report_status` | INT | 不可 |  |
| 対応内容 | `action_detail` | VARCHAR(500) | 可 |  |

### 投稿通報(`post_reports`)
通報 のサブタイプ(主キーは 通報 と同じ)。

| 論理名 | 物理名 | 型 | NULL | キー |
|---|---|---|---|---|
| 通報ID | `report_id` | INT | 不可 | PK FK→通報 |
| 投稿ID | `post_id` | INT | 不可 | FK→投稿 |

### イベント通報(`event_reports`)
通報 のサブタイプ(主キーは 通報 と同じ)。

| 論理名 | 物理名 | 型 | NULL | キー |
|---|---|---|---|---|
| 通報ID | `report_id` | INT | 不可 | PK FK→通報 |
| イベントID | `event_id` | INT | 不可 | FK→イベント |

### ユーザー通報(`user_reports`)
通報 のサブタイプ(主キーは 通報 と同じ)。

| 論理名 | 物理名 | 型 | NULL | キー |
|---|---|---|---|---|
| 通報ID | `report_id` | INT | 不可 | PK FK→通報 |
| 通報されたユーザーID | `reported_user_id` | INT | 不可 | FK→ユーザー |

### 質問通報(`question_reports`)
通報 のサブタイプ(主キーは 通報 と同じ)。

| 論理名 | 物理名 | 型 | NULL | キー |
|---|---|---|---|---|
| 通報ID | `report_id` | INT | 不可 | PK FK→通報 |
| 質問ID | `question_id` | INT | 不可 | FK→イベント質問 |

### ダイレクトメッセージ通報(`direct_message_reports`)
通報 のサブタイプ(主キーは 通報 と同じ)。

| 論理名 | 物理名 | 型 | NULL | キー |
|---|---|---|---|---|
| 通報ID | `report_id` | INT | 不可 | PK FK→通報 |
| ダイレクトメッセージID | `direct_message_id` | INT | 不可 | FK→ダイレクトメッセージ |

### イベント(`events`)
| 論理名 | 物理名 | 型 | NULL | キー |
|---|---|---|---|---|
| イベントID | `event_id` | INT | 不可 | PK |
| 主催者ID | `organizer_id` | INT | 不可 | FK→ユーザー |
| 施設ID | `facility_id` | INT | 可 | FK→施設 |
| イベント名 | `event_title` | VARCHAR(255) | 不可 |  |
| 主催者の表示名 | `organizer_display_name` | VARCHAR(100) | 不可 |  |
| カバー画像アドレス | `cover_image_url` | VARCHAR(500) | 可 |  |
| 開始日時 | `starts_at` | TIMESTAMP | 不可 |  |
| 終了日時 | `ends_at` | TIMESTAMP | 不可 |  |
| 開場時刻 | `doors_open_at` | TIMESTAMP | 可 |  |
| 開催形式 | `venue_type` | INT | 不可 |  |
| 開催場所 | `event_place` | VARCHAR(500) | 可 |  |
| 公開範囲 | `visibility` | INT | 不可 |  |
| 人数制限 | `has_capacity` | BOOLEAN | 不可 |  |
| 定員 | `capacity` | INT | 可 |  |
| 申込締切 | `entry_deadline` | TIMESTAMP | 可 |  |
| 説明 | `description` | VARCHAR(800) | 可 |  |
| イベント状態 | `event_status` | INT | 不可 |  |
| 中止理由 | `cancel_reason` | VARCHAR(500) | 可 |  |
| 中止日時 | `canceled_at` | TIMESTAMP | 可 |  |
| いいね数 | `like_count` | INT | 不可 |  |
| 共有数 | `share_count` | INT | 不可 |  |
| 投稿日時 | `posted_at` | TIMESTAMP | 不可 |  |
| 削除フラグ | `is_deleted` | BOOLEAN | 不可 |  |
| 削除日時 | `deleted_at` | TIMESTAMP | 可 |  |

### イベント参加(`event_participations`)
| 論理名 | 物理名 | 型 | NULL | キー |
|---|---|---|---|---|
| ユーザーID | `user_id` | INT | 不可 | PK FK→ユーザー |
| イベントID | `event_id` | INT | 不可 | PK FK→イベント |
| 参加状態 | `participation_status` | INT | 不可 |  |
| 参加申請日時 | `applied_at` | TIMESTAMP | 不可 |  |
| 削除フラグ | `is_deleted` | BOOLEAN | 不可 |  |
| 削除日時 | `deleted_at` | TIMESTAMP | 可 |  |

### イベントお知らせ(`event_announcements`)
| 論理名 | 物理名 | 型 | NULL | キー |
|---|---|---|---|---|
| お知らせID | `announcement_id` | INT | 不可 | PK |
| イベントID | `event_id` | INT | 不可 | FK→イベント |
| 投稿者ID | `author_id` | INT | 不可 | FK→ユーザー |
| お知らせ本文 | `announcement_body` | VARCHAR(300) | 不可 |  |
| 投稿日時 | `posted_at` | TIMESTAMP | 不可 |  |
| 削除フラグ | `is_deleted` | BOOLEAN | 不可 |  |
| 削除日時 | `deleted_at` | TIMESTAMP | 可 |  |

### イベント質問(`event_questions`)
| 論理名 | 物理名 | 型 | NULL | キー |
|---|---|---|---|---|
| 質問ID | `question_id` | INT | 不可 | PK |
| イベントID | `event_id` | INT | 不可 | FK→イベント |
| 投稿者ID | `author_id` | INT | 不可 | FK→ユーザー |
| 返信先質問ID | `reply_to_id` | INT | 可 | FK→イベント質問 |
| 質問本文 | `question_body` | VARCHAR(300) | 不可 |  |
| 投稿日時 | `posted_at` | TIMESTAMP | 不可 |  |
| 削除フラグ | `is_deleted` | BOOLEAN | 不可 |  |
| 削除日時 | `deleted_at` | TIMESTAMP | 可 |  |

### 施設利用予定(`facility_use_plans`)
| 論理名 | 物理名 | 型 | NULL | キー |
|---|---|---|---|---|
| 施設利用予定ID | `use_plan_id` | INT | 不可 | PK |
| 投稿者ID | `author_id` | INT | 不可 | FK→ユーザー |
| 施設ID | `facility_id` | INT | 不可 | FK→施設 |
| 開始日時 | `starts_at` | TIMESTAMP | 不可 |  |
| 終了日時 | `ends_at` | TIMESTAMP | 不可 |  |
| ひとこと | `comment` | VARCHAR(50) | 不可 |  |
| 投稿日時 | `posted_at` | TIMESTAMP | 不可 |  |
| 削除フラグ | `is_deleted` | BOOLEAN | 不可 |  |
| 削除日時 | `deleted_at` | TIMESTAMP | 可 |  |

### 混雑度状況(`congestion_statuses`)
| 論理名 | 物理名 | 型 | NULL | キー |
|---|---|---|---|---|
| 施設ID | `facility_id` | INT | 不可 | PK FK→施設 |
| ユーザーID | `user_id` | INT | 不可 | PK FK→ユーザー |
| 混雑度 | `level` | INT | 不可 |  |
| 選択日時 | `selected_at` | TIMESTAMP | 不可 |  |
| 削除フラグ | `is_deleted` | BOOLEAN | 不可 |  |
| 削除日時 | `deleted_at` | TIMESTAMP | 可 |  |

### 建物(`buildings`)
| 論理名 | 物理名 | 型 | NULL | キー |
|---|---|---|---|---|
| 建物ID | `building_id` | INT | 不可 | PK |
| 建物名 | `building_name` | VARCHAR(100) | 不可 |  |
| マップ上の位置 | `map_position` | VARCHAR(100) | 不可 |  |

### 階(`floors`)
| 論理名 | 物理名 | 型 | NULL | キー |
|---|---|---|---|---|
| 建物ID | `building_id` | INT | 不可 | PK FK→建物 |
| 階数 | `floor_number` | INT | 不可 | PK |

### 施設(`facilities`)
学内で場所として選ぶもの。部屋(305 教室など)・屋外の場所(グラウンド・広場など)・共有施設(図書館・ラウンジなど)を入れる。施設種類の意味は「値の制約」のとおり(1=利用予定を書く場所、2=混雑度を選ぶ共有施設)。建物の中にあるものは、建物ID・階数で どの建物の何階か を持ち、建物 → 階 → 施設 の順に選ぶ。屋外の場所は建物ID・階数が空(product-specs/施設.md)。
| 論理名 | 物理名 | 型 | NULL | キー |
|---|---|---|---|---|
| 施設ID | `facility_id` | INT | 不可 | PK |
| 建物ID | `building_id` | INT | 可 | FK→階 |
| 階数 | `floor_number` | INT | 可 | FK→階 |
| 施設名 | `facility_name` | VARCHAR(100) | 不可 |  |
| 施設種類 | `facility_kind` | INT | 不可 |  |

## 重複禁止(代替キー)
| 表 | 制約名 | 列 |
|---|---|---|
| Googleアカウント | `ak_google_accounts_sub` | Google識別子 |
| ユーザー | `ak_users_google_account_generation` | GoogleアカウントID・世代番号 |
| アンケート投票 | (主キー) | ユーザーID・投稿ID |
| 通知種別設定 | (主キー) | ユーザーID・通知種別 |
| 管理者 | `ak_admins_email` | 管理者メールアドレス |
| 管理者 | `ak_admins_google_account` | GoogleアカウントID(空の行どうしは重複にしない) |
| ダイレクトメッセージルーム | `ak_direct_message_rooms_members` | 参加者1ID・参加者2ID |
| 所属学科 | `ak_departments_name` | カレッジ・学科 |
| 建物 | `ak_buildings_name` | 建物名 |
| 施設 | `ak_facilities_floor_name` | 建物ID・階数・施設名 |
| 施設 | `ak_facilities_outdoor_name` | 施設名(屋外の場所 = 建物ID が空の行だけ) |

いいね・共有・公開先・写真・動画は、親ごとに表を分けて複合キーにしたので、重複禁止は主キーが兼ねる(ADR-0047)。
投稿の写真・動画 と ダイレクトメッセージの写真・動画 の主キーは DEFERRABLE(文の終わりかコミット時に検査)にする。即時に検査すると、ファイル表示順を入れ替える UPDATE が途中の重複で失敗するため。

## 値の制約(CHECK)
| 表 | 列 | とりうる値 | 根拠 |
|---|---|---|---|
| ユーザー | 区分 | 1=学生、2=教職員 | ADR-0026 |
| Googleアカウント | Google識別子 | 前後の空白(半角・全角スペース、タブ、改行)を除いて 1 文字以上 | マイグレーション 0023 |
| Googleアカウント | Googleメールアドレス | 小文字で @ を 1 つ含む(ドメインはログインで決めるので固定しない: ADR-0008) | マイグレーション 0023 |
| プロフィール | 表示名 | 前後の空白(半角・全角スペース、タブ、改行)を除いて 1 文字以上 | マイグレーション 0023 |
| 所属学科 | カレッジ・学科 | 前後の空白(半角・全角スペース、タブ、改行)を除いて 1 文字以上 | マイグレーション 0023 |
| 管理者 | 名前 | 前後の空白(半角・全角スペース、タブ、改行)を除いて 1 文字以上 | マイグレーション 0023 |
| 管理者 | 管理者メールアドレス | 小文字で @ を 1 つ含む(ドメインはログインで決めるので固定しない: ADR-0008) | マイグレーション 0023 |
| 管理操作権限申請 | 対象の内容・申請理由 | 前後の空白(半角・全角スペース、タブ、改行)を除いて 1 文字以上 | マイグレーション 0023 |
| 通知 | 通知内容 | 前後の空白(半角・全角スペース、タブ、改行)を除いて 1 文字以上 | マイグレーション 0023 |
| ユーザー予定 | タイトル | 前後の空白(半角・全角スペース、タブ、改行)を除いて 1 文字以上 | マイグレーション 0023 |
| 投稿 | 投稿本文 | 前後の空白(半角・全角スペース、タブ、改行)を除いて 1 文字以上。下書きなら空でもよい | マイグレーション 0023 |
| アンケート選択肢 | 選択肢 | 前後の空白(半角・全角スペース、タブ、改行)を除いて 1 文字以上 | マイグレーション 0023 |
| イベント | イベント名・主催者の表示名 | 前後の空白(半角・全角スペース、タブ、改行)を除いて 1 文字以上 | マイグレーション 0023 |
| イベントお知らせ | お知らせ本文 | 前後の空白(半角・全角スペース、タブ、改行)を除いて 1 文字以上 | マイグレーション 0023 |
| イベント質問 | 質問本文 | 前後の空白(半角・全角スペース、タブ、改行)を除いて 1 文字以上 | マイグレーション 0023 |
| 建物 | 建物名・マップ上の位置 | 前後の空白(半角・全角スペース、タブ、改行)を除いて 1 文字以上 | マイグレーション 0023 |
| 施設 | 施設名 | 前後の空白(半角・全角スペース、タブ、改行)を除いて 1 文字以上 | マイグレーション 0023 |
| 施設利用予定 | ひとこと | 前後の空白(半角・全角スペース、タブ、改行)を除いて 1 文字以上 | マイグレーション 0023 |
| ユーザー | 学籍番号 | 英小文字 1 文字・数字 3 文字・英小文字 1 文字・数字 4 文字(例 a024c0001)。メールアドレスの @ より前から取る | ADR-0017、product-specs/アカウントと設定.md |
| ユーザー予定 | カテゴリ | 1〜6（1=授業、2=課題・試験、3=イベント、4=バイト、5=プライベート、6=その他） | ADR-0029 |
| Googleアカウント | ユーザー状態 | 1=利用中、2=利用停止中(削除は ユーザー の削除フラグで持つ) | sd01、#34、ADR-0050 |
| 管理者 | 管理者状態 | 1=利用中、2=停止中 | sd30・sd35、#34 |
| 投稿・イベント | 公開範囲 | 1=学内全体、2=選んだ学科だけ(投稿公開先・イベント公開先に学科を持つ) | product-specs/アカウントと設定.md、#34 |
| 管理操作権限申請 | 申請操作種別 | 1=管理者アカウント作成、2=管理者アカウント停止 | sd30・sd31、#34 |
| 管理者操作ログ | 管理者操作種別 | 1〜13(1=ログイン、2=ログアウト、3=プロフィールの編集、4=管理者の追加申請、5=管理者の停止申請、6=申請の承認と操作の実行、7=アカウントの停止、8=アカウントの停止解除、9=通報の対応、10=投稿の削除、11=イベントの削除、12=施設利用予定の削除、13=混雑度の削除) | admin-operation-log-targets.md、ADR-0051 |
| 管理操作権限申請 | ステータス | 1=承認待ち、2=実行済み(却下は無い) | sd33、#34 |
| 通知種別設定 | 通知種別 | 1〜9(1=いいね、2=共有、3=返信、4=フォロー、5=新しい投稿・イベント、6=イベントへの参加・取り消し、7=イベントチャット、8=前日のお知らせ、9=DM) | product-specs/通知.md、#34 |
| 通知 | 通知種類 | 1〜12(1〜9 は通知種別設定と同じ。10=イベントの中止、11=イベントの日時・場所の変更、12=管理者によるイベントの削除。10〜12 は常に届く) | 同上 |
| 通報 | 通報理由 | 1〜7(1=嫌がらせ・誹謗中傷、2=個人情報の晒し、3=不適切な表現、4=性的なコンテンツ、5=なりすまし、6=スパム、7=その他) | product-specs/通報.md、通報画面のレイアウト |
| 通報 | 処理状況 | 1=未対応、2=対応済み | sd25・sd26、#34 |
| 混雑度状況 | 混雑度 | 1=空いている、2=やや混雑、3=混雑 | sd13、#34 |
| 施設 | 施設種類 | 1=利用予定を書く場所(部屋・屋外。屋外は建物ID が空)、2=共有施設(図書館・ラウンジなど、混雑度を選ぶ場所) | sd13、#34 |
| イベント | イベント状態 | 1=開催予定、2=中止 | ADR-0030 |
| イベント参加 | 参加状態 | 1=参加、2=取消 | ADR-0014・ADR-0031 |
| イベント | 開催形式 | 1=学内、2=学外、3=オンライン | product-specs/イベント.md |
| イベント | 定員 | 1 以上(人数制限なしなら空) | product-specs/イベント.md |
| アンケート選択肢 | 選択肢表示順 | 1〜4(選択肢は 2〜4 個) | 詳細クラス図の多重度 |
| 投稿・イベント | いいね数・共有数 | 0 以上 | ADR-0011 |
| プロフィール | フォロー数・フォロワー数 | 0 以上 | ADR-0011 |
| 投稿の写真・動画・ダイレクトメッセージの写真・動画 | ファイル種類 | 1=写真、2=動画 | product-specs/投稿とDM.md |
| 投稿の写真・動画・ダイレクトメッセージの写真・動画 | ファイル表示順 | 1〜4(動画は 1 だけ) | 同上 |
| プロフィール | 学年 | 1 以上(教職員と、まだ選んでいない人は空) | product-specs/アカウントと設定.md |

## 行の制約(CHECK)
1 行の中で、列どうしの組み合わせを制限する(ADR-0034)。

| 表 | 制約 | 理由 |
|---|---|---|
| 施設 | 建物ID と 階数 は、両方入るか両方空 | 屋外の場所は両方空 |
| ユーザー | 区分が 1(学生)なら 学籍番号 が入り、2(教職員)なら空 | 学籍番号の形かどうかで学生と教職員を見分けるため(product-specs/アカウントと設定.md) |
| 自動ログイントークン | ユーザーID と 管理者ID の **どちらか片方だけ** が入る | トークンの持ち主は 1 人 |
| 管理操作権限申請 | 申請操作種別が 2(停止)なら 対象管理者ID が入り、1(作成)なら空 | ADR-0042、#34 |
| イベント | 終了日時 は 開始日時 より後。開場時刻 と 申込締切 は(入っていれば)開始日時 より前 | product-specs/イベント.md |
| イベント | イベント状態が 2(中止)なら 中止理由 と 中止日時 が入り、1(開催予定)なら空 | 中止理由は必須(product-specs/イベント.md) |
| 施設利用予定 | 終了日時 は 開始日時 より後(同じ時刻は不可) | product-specs/施設.md |
| ユーザー予定 | 終了日時 は 開始日時 より後。終日なら同じでもよい | 終日は時刻を入れないので、1 日だけなら開始と終了が同じ(product-specs/予定.md) |
| 通報 | 通報理由が 7(その他)なら 詳細 が入る(空白・改行だけも不可) | 何の通報か分からなくなるため(sd06、product-specs/通報.md) |
| 検索履歴 | キーワード は前後に空白(半角・全角スペース)が無く、空でない | 同じ言葉を 1 行にまとめるため(product-specs/検索.md)。全角スペースはマイグレーション 0012 から |
| Googleアカウント | ユーザー状態が 2(利用停止中)なら 停止理由 と 停止日時 が入り、1(利用中)なら空 | 停止を解いたら消す。いつ誰が止めたかは管理者操作ログに残る(product-specs/通報.md)。ADR-0050 で ユーザー から移した |
| 自動ログイントークン | 有効期限 は ログイン日時 より後 | ログインから 30 日(ADR-0042) |
| 自動ログイントークン | トークンのハッシュ は 16 進(小文字の 0〜9・a〜f)64 文字 | SHA-256 のハッシュだけを持ち、トークンそのものは持たない(ADR-0042) |
| イベント | 学内なら 施設ID だけ、学外・オンラインなら 開催場所 だけが入る | 開催形式と場所が食い違わないようにする |
| イベント | 人数制限ありなら 定員 が入り、なしなら空 | 2 列が食い違わないようにする |
| 通知 | 投稿ID と イベントID の **両方は入らない**(どちらも空はよい) | フォローの通知(sd21-35・sd22-31)は投稿もイベントも指さない |
| ダイレクトメッセージルーム | 参加者1ID < 参加者2ID | 小さいほうの ID を 参加者1ID に入れる。A-B と B-A の 2 部屋、自分 1 人の部屋を作れなくする |
| フォロー | フォローする人ID ≠ フォローされる人ID | 自分はフォローできない |
| 相手別通知設定 | 設定した人ID ≠ 通知対象ユーザーID | 自分は対象にできない |
| 削除フラグ・削除日時 を持つ表(アンケート投票 を除く) | 削除フラグが真なら 削除日時 が入り、偽なら空 | 2 列が食い違わないようにする。除いた アンケート投票 は、再投票のときの削除フラグの扱いが未決定(ADR-0034)なので、決まってから足す |

行をまたぐので CHECK にできない決まり: 同じ人の、同じ対象への未対応の通報は 1 件まで。公開範囲が 2(選んだ学科だけ)なら投稿公開先・イベント公開先が 1 行以上あり、1(学内全体)なら無い。写真・動画は、写真と動画を混ぜない。どれも ctl で確かめる。

## まだ決めていないこと
- ユーザー操作ログの操作種別は数が多いので、DB では縛らず、実装で一覧を持つ(管理者操作ログの操作種別は ADR-0051 で 1〜13 に決めた)
- プッシュ通知の端末トークンの持ち方(#29・ADR-0019)
- 動画の長さ・容量の上限(ADR-0016)
- 学籍番号と学科の対応をどこに持つか(対応表を確かめてから。#79)
- 教職員のカレッジ欄・所属・担当欄(ADR-0026)
