# 計画: Issue #152 の backend 整理とイベント絞り込み件数(sd10)

- 日付: 2026-12-20
- 関係する ADR / 仕様: ADR-0038、ADR-0085、ADR-0086、ADR-0096(今回作成)、`docs/product-specs/アカウントと設定.md`、`docs/product-specs/イベント.md`、`docs/references/seqdiag/sd10-絞り込み画面.md`
- 見積り: 半日〜1 日

## 目的(1 行)
Issue #152 に溜まった backend 整理 5 件と sd10 イベント絞り込み件数(backend + アプリ)を実装し、全検査を通す。

## 完了条件(チェックできる形で)
- [x] 1. イベント読み取りリポジトリ統合(`FacilityEventRepo`・`AdminEventQueryRepo`・`CalendarEventRepo`・`SearchEventQueryRepo` を `domain::event::EventQueryRepo` + `domain::calendar::UserScheduleRepo::list_upcoming` へ統合し、`PgEventRepo`・`PgUserScheduleRepo` が実装、`pg_admin_events.rs` を削除。ADR-0096 と `docs/design-docs/index.md` を追記。既存テストの期待値変更なしで全通過)
- [x] 2. 通報の共通型統合(`ReportId`・`ReportReason`・`ReportTargetType` を `domain::report` の 1 定義に統一し `domain::social` 側の重複を削除、`ReportReason::from_input` 等を整理して両方から利用)
- [x] 3. 投稿(sd04・sd41)・施設の投稿(sd14)の書き込みと操作ログを 1 トランザクション化(ADR-0086 形 1)。`backend/tests/infra_db.rs` に操作ログ INSERT 失敗で本体がロールバックされる実 DB テスト 2 本を追加
- [x] 4. `PORT` に数字以外・0・負数・範囲外・非 UTF-8 が指定されたら黙って 8080 にせず起動時にエラーで止める(`entry::parse_port`)。単体テストを追加
- [x] 5. アカウント復元(sd02)で削除済み投稿へのコメント・アンケート投票と削除済みユーザー相手との DM を戻さないように `PgAccountLifecycleRepo::restore_user_data` を修正し、実 DB テストを追加。`docs/product-specs/アカウントと設定.md` に仕様を 1 行追記
- [x] 6. sd10 イベント絞り込み件数エンドポイント `GET /events/count` を追加し、アプリの `EventApi` / `FilterPresenter` / `FilterScreen` / `App.kt` から呼んで件数を表示(Presenter テスト・統合テスト・実 DB テストを追加)
- [x] 検査が全部通る: `make check`・`cd android && ./gradlew :androidApp:assembleDebug`
- [x] 文書更新: `docs/design-docs/adr/0096-イベントの他機能向け読み取りをEventQueryRepoにまとめる.md`、`docs/design-docs/index.md`、`docs/product-specs/アカウントと設定.md`、`backend/AGENTS.md`

## やらないこと(範囲外)
- `backend/src/app/dm.rs`・DM ルート・`admin-web/`・アプリの DM / イベント編集 / 投稿作成画面(並行スライス `wt-u1` の担当領域のため触らない)
- 操作ログ 15(投稿編集)・16(プロフィール編集)・18(相手別通知)のトランザクション統合(#150 で判断待ち)
- 2 人ともアカウントを削除して両方が復活したときの扱い(#149)
- 手動 `curl` 検証・`make db-up` / `run-backend` 起動・`git push` / Issue / PR 操作(別担当)

## Issue(#149・#150・#152)から拾う項目と残す項目
### #152 から拾う項目
- 学内マップのイベント読み取り(`FacilityEventRepo`)、管理者のイベント照会(`AdminEventQueryRepo`)、カレンダー・検索のイベント読み取り(`CalendarEventRepo`・`SearchEventQueryRepo`)をイベントドメインへ統合
- 通報の型(`ReportId`・`ReportReason`・`ReportTargetType`)の 2 か所重複を 1 か所に統合
- 投稿(sd04・sd41)・施設の投稿(sd14)の書き込みと操作ログを 1 トランザクション化(ADR-0086 形 1)
- `PORT` が数字として読めないときの起動時エラー化(台帳 20)
- アカウント復元(sd02)で削除済み投稿へのコメント・投票と削除済みユーザーへの DM を戻さない修正(台帳 23)
- 絞り込み(sd10)をイベント一覧から開いたときの件数表示と件数 API

### 残す項目
- #149: 2 人ともアカウントを削除して両方が復活したときのフォロー・参加・コメント・投票・DM の扱い
- #150: 操作ログ 15(投稿の編集)・16(プロフィール編集)・18(相手別通知)を本体と同じトランザクションに入れるか
- #152: 本ブランチの 6 件以外の項目(DM 過去読み込み・画像表示・ピッカー・UTF-16 文字数・iOS 関連など)

## 既存挙動の変更と理由
- **sd04・sd41・sd14 の操作ログ(ADR-0086 形 1)**: 図では投稿DM/施設利用予定DM と操作ログDM が別オブジェクトだが、本体書き込み成功後にログ書き込みだけ失敗して不整合になるのを防ぐため、`PostRepo::publish_new_post`・`publish_draft_post`・`soft_delete_post` と `FacilityUsePlanRepo::create` の 1 トランザクション内に操作ログ INSERT を組み込む。
- **`PORT` 環境変数**: 不正値で黙って 8080 に落ちる挙動は設定ミスを見逃すため、未設定・空以外は `1..=65535` の整数のみ許可し、不正値なら起動時エラーにする(#152 台帳 20)。
- **アカウント復元(sd02)**: 削除済みの親投稿に対するコメント・投票と、削除済み相手への DM は #146 のいいね・共有・フォロー・参加・お知らせ・質問と同じく削除のまま残す(#152 台帳 23)。

## 追加するエンドポイント
| メソッド | パス | 認証 | リクエスト | レスポンス | 状態コード |
|---|---|---|---|---|---|
| `GET` | `/events/count` | Bearer(利用者) | query: `participating`(bool, 既定 false), `college`(string), `department_id`(i64), `grade`(i32, 1〜4) | `{"count": 3}` (`EventCountOutcome`) | `200`, `400`(範囲外パラメータ), `401`(未認証), `403`(管理者トークン) |

## 手順
1. 計画ファイルをコミットする
2. 項目 1: `domain::event::EventQueryRepo` と `domain::calendar::UserScheduleRepo::list_upcoming` を定義し、`PgEventRepo`・`PgUserScheduleRepo` へ実装を移して 4 つの旧 trait を削除。ADR-0096 と `docs/design-docs/index.md` を追加
3. 項目 2: `ReportId`・`ReportReason`・`ReportTargetType` を `domain::report` へ統合し、`domain::social` 側の重複定義を削除
4. 項目 3: sd04・sd41・sd14 の書き込みと操作ログを 1 トランザクション化し、`backend/tests/infra_db.rs` にロールバック検証テストを追加
5. 項目 4: `backend/src/entry/mod.rs` に `parse_port` を実装し、単体テストを追加
6. 項目 5: `PgAccountLifecycleRepo::restore_user_data` でコメント・投票・DM の相手未削除チェックを追加し、実 DB テストと `docs/product-specs/アカウントと設定.md` の記述を追加
7. 項目 6: `GET /events/count` の domain/app/infra/entry・統合テスト・実 DB テストを実装し、アプリの `EventApi`・`FilterPresenter`・`FilterScreen`・`App.kt` と `EventPresentersTest` を更新
8. `backend/AGENTS.md` など関連文書を更新し、`make check` と `:androidApp:assembleDebug` を通して振り返りを記入し、`completed/` へ移す

## 検証方法
- `flock /home/kaguyou/notes/.kamatta-build.lock sh -c 'PATH="/tmp/claude-1000/s/985306749379/scratchpad/sc-venv/bin:$PATH" make check'` が全通過する(lint-repo / lint-backend / lint-admin-web / lint-android / deps / test-backend / test-db / test-admin-web / test-android)
- `flock /home/kaguyou/notes/.kamatta-build.lock sh -c 'cd android && ./gradlew :androidApp:assembleDebug'` が成功する

## 振り返り(完了時に書く)
- 見積りとの差: 予定どおり半日以内で 6 項目すべてを実装し、`make check`(実 DB テスト `test-db` 含む)と `:androidApp:assembleDebug` を通せた。項目 1 のモック更新範囲は統合テスト・app テストに広く及んだが、既存テストの期待値変更なしで差し替えられた。項目 2 では `domain::report` の DB 復元用 `TryFrom<i32>`(`Internal`)と `domain::social` の入力検証(`Invalid`)のエラー種別の違いに気付き、`ReportReason::from_input` を分けて挙動を保てた。
- 残したこと:
  - #149: 2 人ともアカウントを削除して両方が復活したときのフォロー・参加・コメント・投票・DM の扱い
  - #150: 操作ログ 15(投稿の編集 sd19)・16(プロフィール編集)・18(相手別通知)を本体と同じトランザクションに入れるか
  - #152: 本ブランチの 6 件以外の項目(DM 過去読み込み・画像表示・ピッカー・UTF-16 文字数・iOS 関連など)
  - 手動 `curl` 検証(`GET /events/count`・`PORT` 不正値起動エラー・sd04/sd41/sd14・sd02 復活の実サーバ動作確認): 並行作業の制約により `db-up` / `run-backend` を使えないため、Claude 側で実施する(#152)
