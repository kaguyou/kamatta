# エンティティ一覧(シーケンス図の DM 名から抽出)

`make gen-seqdiag` で再生成する。手で直さない。テーブル定義は `docs/generated/db-schema.md`(別物)。

| エンティティ | 登場する図 | 図の数 |
|---|---|---|
| ユーザー操作ログ | sd01 sd02 sd04 sd05 sd06 sd07 sd08 sd09 sd11 sd12 sd13 sd14 sd18 sd19 sd20 sd21 sd22 sd23 sd29 sd39 sd40 sd41 | 22 |
| イベント | sd02 sd06 sd07 sd08 sd09 sd10 sd11 sd13 sd19 sd22 sd23 sd26 sd36 sd38 sd40 sd42 | 16 |
| 投稿 | sd02 sd03 sd04 sd05 sd06 sd10 sd15 sd19 sd22 sd23 sd26 sd27 sd28 sd39 sd41 | 15 |
| 管理者操作ログ | sd24 sd26 sd29 sd30 sd31 sd32 sd33 sd34 sd35 sd37 sd40 sd41 | 12 |
| 通知 | sd04 sd05 sd07 sd08 sd09 sd16 sd21 sd22 sd23 sd39 sd40 sd42 | 12 |
| イベント参加申請 | sd02 sd07 sd08 sd09 sd11 sd19 sd23 sd36 sd40 sd42 | 10 |
| ユーザー | sd01 sd02 sd06 sd23 sd25 sd26 sd27 sd32 | 8 |
| プロフィール | sd02 sd15 sd19 sd20 sd21 sd22 sd23 | 7 |
| 共有 | sd02 sd07 sd19 sd23 sd39 sd40 sd41 | 7 |
| いいね | sd02 sd07 sd23 sd39 sd40 sd41 | 6 |
| フォロー | sd02 sd03 sd10 sd21 sd22 sd23 | 6 |
| 管理者 | sd24 sd30 sd31 sd33 sd34 sd35 | 6 |
| イベント質問 | sd02 sd06 sd08 sd23 sd40 | 5 |
| ダイレクトメッセージ | sd02 sd03 sd17 sd18 sd23 | 5 |
| ユーザー予定 | sd02 sd11 sd12 sd15 sd23 | 5 |
| 施設 | sd09 sd13 sd14 sd15 sd37 | 5 |
| 自動ログイントークン | sd01 sd02 sd23 sd24 sd34 | 5 |
| 通報 | sd06 sd25 sd26 sd36 sd38 | 5 |
| Googleアカウント | sd01 sd02 sd23 sd24 | 4 |
| イベントお知らせ | sd02 sd08 sd23 sd40 | 4 |
| 管理操作権限申請 | sd25 sd30 sd31 sd33 | 4 |
| アンケート投票 | sd02 sd23 sd39 | 3 |
| 施設利用予定 | sd13 sd14 sd37 | 3 |
| 混雑度状況 | sd13 sd15 sd37 | 3 |
| 相手別通知設定 | sd04 sd09 sd22 | 3 |
| ダイレクトメッセージルーム | sd17 sd18 | 2 |
| 写真・動画 | sd04 sd18 | 2 |
| 所属クラス | sd10 sd20 | 2 |
| アンケート選択肢 | sd04 | 1 |
| 検索履歴 | sd15 | 1 |
| 申請承認記録 | sd33 | 1 |
| 通知種別設定 | sd23 | 1 |

## 外部システム

| 名前 | 登場する図 |
|---|---|
| Google認証 | sd01 sd02 sd24 |
| Supabaseストレージ | sd04 sd09 sd18 sd20 sd35 |
