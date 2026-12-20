# ADR-0096: イベントの他機能向け読み取りを EventQueryRepo にまとめる

- 状態: 採用
- 日付: 2026-12-20
- 関係する計画: 2026-12-20-Issue152のbackend整理とイベント絞り込み件数

## 背景
イベント機能本体(sd07〜09・40・42)と並行して他機能を実装した際、イベントを読み取る trait が機能ごとに 4 つに分かれていた(#152):
- 学内マップ(sd13): `domain::facility::FacilityEventRepo`(`infra::pg_facilities::PgFacilityEventRepo`)
- 管理者イベント照会(sd36・sd38): `domain::admin_event::AdminEventQueryRepo`(`infra::pg_admin_events::PgAdminEventQueryRepo`)
- カレンダー(sd11): `domain::calendar::CalendarEventRepo`(`infra::pg_calendar::PgCalendarEventRepo`)
- 検索(sd15): `domain::search::SearchEventQueryRepo`(`infra::pg_search::PgSearchRepo`)

イベント本体(`domain::event::EventRepo`、`infra::pg_events::PgEventRepo`)が揃ったため、イベント読み取りの置き場所を整理する方針を決める必要がある。

## 決めたこと
- 他機能からイベントを読み取るメソッドは、`domain::event::EventQueryRepo` の 1 つの読み取り専用 trait にまとめ、イベント本体(`EventRepo`)と並べて `domain::event` に置く
- PostgreSQL 実装は `infra::pg_events::PgEventRepo` に 1 本化し、`entry/mod.rs` では `PgEventRepo` 1 インスタンスを `EventRepo` と `EventQueryRepo` の両方として各機能へ差し込む(`impl EventQueryRepo for PgEventRepo` のコードは `backend/src/infra/pg_event_queries.rs` に分ける)
- `SearchEventQueryRepo` に同居していたユーザー予定の読み取り(`list_upcoming_user_schedules`)はイベントではないため、`domain::calendar::UserScheduleRepo::list_upcoming`(`PgUserScheduleRepo`)へ移す
- どの `app` モジュールも引き続き `domain` だけに依存する(`ARCHITECTURE.md` §2)

## 検討した選択肢
| 選択肢 | 利点 | 欠点 |
|---|---|---|
| `EventRepo`(本体) + `EventQueryRepo`(他機能向け読み取り)の 2 trait を `domain::event` に置き、実装は `PgEventRepo` 1 つにする(採用) | イベント読み取りが `domain::event` と `PgEventRepo` に集約され、配線も 1 インスタンスになる。読み取り専用機能(`campus_map`・`calendar`・`search`・`admin_events`)のモックに書き込み・排他ロック(`EventJoinTx`/`EventEditTx`)を実装させずに済む | `domain::event` に trait が 2 つ並ぶ |
| すべてを `EventRepo` 1 つに統合する | trait が 1 つで済む | `EventRepo` が 30 メソッド超に肥大化し、イベントを読み取るだけの機能の単体テストや統合テストでも参加ロック・編集ロック・削除などの書き込み系メソッドを全部スタブ実装する必要がある |
| 4 つの読み取り trait を機能ごとのドメインに残す | 各機能の trait が小さい | 同じ `events` 表の読み取り実装と配線が 4 ファイル・4 構造体に散らばり続け、保守時に見落としやすい |

## 結果・影響
- 良くなること: `events` 表の読み取り実装が `PgEventRepo` に集約され、4 つの個別 trait と 3 つの個別 struct(`PgFacilityEventRepo`・`PgAdminEventQueryRepo`・`PgCalendarEventRepo`)が消える。`user_schedules` の読み取りも `PgUserScheduleRepo` に揃う
- 悪くなること: `EventQueryRepo` をモックするテストは他機能分の読み取りメソッド(11 本)の空スタブを持つ
- 変わるファイル・文書: `backend/src/domain/event.rs`、`backend/src/domain/calendar.rs`、`backend/src/domain/facility.rs`、`backend/src/domain/admin_event.rs`、`backend/src/domain/search.rs`、`backend/src/infra/pg_events.rs`、`backend/src/infra/pg_event_queries.rs`、`backend/src/infra/pg_calendar.rs`、`backend/src/infra/pg_facilities.rs`、`backend/src/infra/pg_search.rs`、`backend/src/infra/mod.rs`、`pg_admin_events.rs`(削除)、`backend/src/app/admin_events.rs`、`backend/src/app/calendar.rs`、`backend/src/app/campus_map.rs`、`backend/src/app/schedule_editor.rs`、`backend/src/app/search.rs`、`backend/src/entry/mod.rs`、`backend/tests/common/mod.rs`、`backend/tests/accounts.rs`、`backend/tests/admin_accounts.rs`、`backend/tests/admin_reports.rs`、`backend/tests/calendar.rs`、`backend/tests/facilities.rs`、`backend/tests/search_dm.rs`、`backend/tests/infra_db.rs`、`docs/design-docs/index.md`
