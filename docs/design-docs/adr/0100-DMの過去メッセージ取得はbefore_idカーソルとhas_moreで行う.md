# ADR-0100: DM の過去メッセージ取得は before_id カーソルと has_more で行う

- 状態: 採用
- 日付: 2026-12-20
- 関係する計画: 2026-12-20-アプリと管理Webの仕上げ(DM過去取得・日時ピッカー・文字数・管理者画像)

## 背景
ADR-0092 で sd18 DM トーク画面の新着取得を `after_id` の 5 秒ポーリングで実装したが、初期表示の最新 50 件より前のメッセージを読む手段が無かった(#152)。
メッセージが増え続けるチャット履歴で `OFFSET` ページングを使うと、新着送信のたびにオフセットがずれて重複や抜けが起き、履歴が長くなるほど検索コストも増える。

## 決めたこと
- 既存の `GET /dm/rooms/{room_id}/messages` にクエリパラメータ `before_id`(1 以上のメッセージ ID)を追加し、応答 JSON に `has_more: bool` を追加する
- `after_id` と `before_id` の同時指定は 400 で断る
- 初期取得(カーソルなし)と `before_id` 指定時は `direct_message_id DESC` で `limit + 1` 件を取得し、超過分の有無を `has_more` としたうえで先頭 `limit` 件をチャット表示順(`direct_message_id ASC`)に反転して返す。`after_id` 指定時は `direct_message_id > after_id` の `direct_message_id ASC` で `limit + 1` 件を取得して `has_more` と先頭 `limit` 件を返す
- `before_id` 指定時は相手の未読メッセージの既読化(`mark_partner_messages_read`)を行わない(初期取得時点で既読化済みであり、末尾へ届いた未読新着を過去閲覧で意図せず既読にしないため)
- `before_id` 指定時は `after_id` ポーリングと同様に相手アイコン(`partner.icon_url`)を再署名せず `None` を返す(過去メッセージ内の添付メディアのみ一括署名する)。アプリ側は同じ有効な相手の既存 `iconUrl` を維持し、退会・停止になった場合のみ消去する
- アプリ(`DmChatPresenter`・`DmChatScreen`)は最古メッセージの `message_id` を `before_id` に渡して過去ページを取得し、`pollCursor`(`after_id`)は動かさない。既存メッセージとの合成は `message_id` 単位で重複排除・昇順ソートし、先頭へ追加する前に閲覧していたメッセージ ID へスクロール位置を合わせる

## 検討した選択肢
| 選択肢 | 利点 | 欠点 |
|---|---|---|
| `before_id` カーソル + `limit + 1` による `has_more` 判定(採用) | 新着メッセージが増えてもページ境界がずれず、重複・抜けが起きない。既存の `after_id` ポーリングと対称で実装が小さい | 任意の過去ページへ直接ジャンプはできない(チャット画面では不要) |
| `OFFSET` / `LIMIT` ページング | 実装が単純 | 新着メッセージが 1 件届くたびにオフセットがずれて重複・欠落が生じる |
| ページ情報に総件数 `total_count` を返す | 残り件数を表示できる | ページ取得ごとに `COUNT(*)` が必要になり、チャット画面では残り件数を表示しない |

## 結果・影響
- 良くなること: 最新 50 件より前の会話履歴をスクロール位置を保ったままさかのぼって閲覧でき、5 秒ポーリングや自分の送信と競合しても重複・欠落が起きない
- 悪くなること: 応答に `has_more` フィールドが増え、`limit + 1` 件の読み取りになる(1 行増のみで負荷影響は無視できる)
- 変わるファイル・文書: `backend/src/domain/dm.rs`、`backend/src/app/dm.rs`、`backend/src/infra/pg_dm.rs`、`backend/src/entry/routes.rs`、`android/shared/src/commonMain/kotlin/jp/kamatta/app/data/DmModels.kt`、`android/shared/src/commonMain/kotlin/jp/kamatta/app/data/DmApi.kt`、`android/shared/src/commonMain/kotlin/jp/kamatta/app/ui/DmChatPresenter.kt`、`android/shared/src/commonMain/kotlin/jp/kamatta/app/ui/DmChatScreen.kt`、`docs/product-specs/投稿とDM.md`、`docs/design-docs/index.md`
