# backend — このフォルダの目次

> 親: [../AGENTS.md](../AGENTS.md)。ここには backend 固有のことだけ書く。

## 責務
kamatta の API サーバ(Rust、axum + tokio)。業務ルールはすべてここに置く。アプリと管理 Web は表示だけ。

## 中身
| ファイル/フォルダ | 役割 |
|---|---|
| `src/main.rs` | 起動点。`entry::run()` を呼ぶだけ |
| `src/lib.rs` | 4 層のモジュール宣言。テストから `kamatta_backend::` で使う |
| `src/entry/` | ルータ(`/health`・`/auth/{login,session,logout,register,register/check,register/choice}`・`/settings`・`/settings/notifications`・`/settings/notifications/kinds/{kind}`・`/account`・`/departments`・`/posts*`・`/events*`・`/profile/me/events`・`/users/{id}/events`・`/internal/jobs/events/day-before-reminders`(sd42、`X-Scheduler-Secret`: ADR-0081)・`/dev/media/*`・`/admin/*`)、Bearer 認証 extractor(`Authenticated`・`AuthenticatedAdmin`)、環境変数の読み込み、配線 → [entry/AGENTS.md](src/entry/AGENTS.md)。施設(sd13・14・37): `/facilities/*`・`/admin/facilities/*`。管理の通報と閲覧(sd25〜28・36・38): `/admin/reports*`・`/admin/search/*`・`/admin/posts*`・`/admin/events*`。交流(sd19〜22・16・06): `/profile/me*`・`/users/{id}/{profile,follows,follow,notification}`・`/notifications`・`/reports*`・`PATCH /posts/{id}`・`/posts/{id}/pin`。カレンダー(sd11・12): `/calendar/*`。検索(sd15): `/search`・`/search/discover`。DM(sd17・18): `/dm/rooms*`・`/dm/media/upload-urls` |
| `src/app/` | ユースケース(図の「○○画面ctl」: `health`・sd01 `auth`・sd02 `register`・sd03/04/05/10/39/41 `posts`・sd23 `settings`・sd24 `admin_auth`・sd29 `admin_logs`・sd30/31 `admin_accounts`・sd32 `admin_suspended_users`・sd33 `admin_permission_requests`・sd34/35 `admin_profile`) → [app/AGENTS.md](src/app/AGENTS.md)・sd13 `campus_map`・sd14 `facility_posts`・sd37 `admin_facilities`・sd25/26 `admin_reports`・sd27/28 `admin_browsing`・sd36/38 `admin_events`・sd19/20/21/22/16/06 `social`・sd11 `calendar`・sd12 `schedule_editor`・sd07/08/09/10/40/42 `events`・sd15 `search`・sd17/18 `dm` |
| `src/domain/` | 型・不変条件・リポジトリ trait(`health`・`error`・`clock`・`auth`・`google_account`・`user`・`admin`・`department`・`profile`・`notification_setting`・`settings`・`account_lifecycle`・`auto_login_token`・`user_operation_log`・`admin_operation_log`・`permission_request`・`media`・`post`) → [domain/AGENTS.md](src/domain/AGENTS.md)・`facility`・`report`・`admin_browsing`・`admin_event`・`social`・`calendar`・`event`・`search`・`dm` |
| `src/infra/` | DB(sqlx の DM 実装)・Google 認証・開発用認証・Supabase / 開発用ローカルストレージ(ADR-0069)・CSPRNG/SHA-256/時刻 → [infra/AGENTS.md](src/infra/AGENTS.md) |
| `tests/` | 入口から通す統合テスト(`router()` / `router_with_deps()` / `app_router()` / `posts_router()` / `events_router()` / `admin_reports_router()` / `calendar_router()` / `search_dm_router()` / `social_router()` を `tower::ServiceExt::oneshot` で叩く: `health.rs`・`auth.rs`・`accounts.rs`・`admin_accounts.rs`・`admin_reports.rs`・`facilities.rs`・`posts.rs`・`social.rs`・`calendar.rs`・`events.rs`・`search_dm.rs`)と、`make test-db` で回す PostgreSQL の DM テスト(`infra_db.rs`) |
| `seed/` | ローカル開発用の初期データ(`dev.sql`、マイグレーションではない)。利用中の管理者 3 名(`dev-admin@g.neec.ac.jp` ほか 2 名)と停止済みサンプルユーザー 1 名を冪等に投入する(`make db-seed`)。開発用の建物・階・共有施設・部屋・屋外施設も入れる |
| `migrations/` | sqlx のマイグレーション。1 本ずつの中身は下の「マイグレーション」。適用後は書き換えず、次の番号で足す。表を足すときは同じファイルで RLS も有効にする(ADR-0036) |
| `db-tests/` | マイグレーションを全部流した DB に対する SQL のテスト(`make test-db`)。RLS が無効な表が無いこと、CHECK・重複禁止ごとに違反する書き込みがその制約で弾かれること。制約を足したら `constraints.sql` に違反の例を足す(足さないと落ちる)。表を足したら「正しい行」も足す |
| `rustfmt.toml` | 整形設定(幅 100) |
| `build.rs` | `migrations/` を見張らせるだけ(`sqlx::migrate!` はコンパイル時に埋め込むので、足しただけでは作り直されない) |

## マイグレーション(`migrations/`。1 本 = 1 行、足したら末尾に 1 行)
- 0001 ER 図(`docs/design-docs/er-diagram.md`)の 38 表
- 0002 通知の起こした人(ADR-0039)とダイレクトメッセージ通報(ADR-0037)
- 0003 人数制限と定員の CHECK
- 0004 所属学科(#79)・施設利用予定の開始と終了(ADR-0040)・いいねなどの削除フラグ
- 0005 操作ログの持ち主の NOT NULL
- 0006 施設の選択式・写真と動画の種類・承認の判定の削除
- 0007 イベントの開催形式
- 0008 自動ログイントークンの期限とハッシュ・権限申請の対象管理者ID(ADR-0042)
- 0009 状態・種類などの番号の CHECK(#34)
- 0010 公開範囲と公開先(#34)
- 0011 日時の順・中止理由・停止理由の CHECK と検索履歴の複合キー(ADR-0044)
- 0012 検索の言葉の全角スペース
- 0013 いいね・共有・公開先・写真・動画を親ごとの表に分ける(ADR-0047)
- 0014 物理名を論理名に合わせる(ADR-0048)
- 0015 管理者の権限をなくす(ADR-0049)
- 0016 ユーザーの利用停止を Googleアカウント に移す(ADR-0050)
- 0017 管理者操作ログの対象ID と操作種別(ADR-0051)
- 0018 使わない列の削除・下書きフラグ・アンケート投票の主キー(ADR-0052)
- 0019 通報理由の番号と「その他なら詳細が必須」の CHECK
- 0020 イベント参加の削除フラグと削除日時をそろえる CHECK
- 0021 Googleアカウント の主キーを自前の番号にして sub を別の列に分ける(ADR-0087)
- 0022 学籍番号の形と区分との組み合わせの CHECK
- 0023 必須の文字列の空白だけ禁止とメールアドレスの小文字の CHECK

## 依存
- 層の向きは [../ARCHITECTURE.md](../ARCHITECTURE.md) §2。`make deps` が `use` 文と `crate::<層>` のフルパスを見て違反を止める
- crate を足すときは `Cargo.toml` に 1 行コメントで「何のため」を書く

## このフォルダのルール
- `unwrap()` は warn(clippy)。本番経路では `?` か明示的なエラーにする
- 新しいエンドポイント = `domain` の型 → `app` の関数 → `entry` のルート → `tests/` に 1 本、の順
- テスト名は日本語でよい(`fn get_health_は_200_と_ok_を返す`)。読む人は未来の自分

## よくある作業
- 画面 sdNN を実装する: 1) `docs/references/seqdiag/sdNN-*.md` を開く 2) 「ctl → DM」の呼び出しを `app` の 1 関数にする 3) DM の trait を `domain` に、実装を `infra` に 4) `entry` にルートを足す(依存は `app::<機能>::<機能>Deps` にまとめ、`entry/state.rs` の `AppState` に 1 フィールドと `FromRef` を足す(ADR-0085)。認証が要るハンドラは引数に `Authenticated`。2 つ以上の表を変えるユースケースは 1 つのトランザクションにまとめる: ADR-0086) 5) `make check`
- 起動して叩く: `make run-backend` → `curl localhost:8080/health`
- 手元でログインが要る画面を動かす: `KAMATTA_DEV_AUTH=1 make run-backend`。ID トークンの代わりに `dev:<sub>:<email>`(例 `dev:u1:a024c0001@g.neec.ac.jp`、管理者なら `dev:admin1:dev-admin@g.neec.ac.jp`)を送る。Cloud Run では起動しない(ADR-0060)
- 手元 DB に開発用の初期管理者を入れる: `make db-up` → backend 起動(マイグレーション適用) → `make db-seed`(`backend/seed/dev.sql` を流し込む。何度流しても安全)

## 過去の失敗(backend だけのもの。ID は B。書き方は AGENTS.md §9、起きた記録は `docs/failure-log/`)
- B01 `pkill -f target/debug/...` でパス指定したら自分のシェルまで落ちた → `pkill -x kamatta-backend` のようにプロセス名で止める
- B02 Dockerfile の依存キャッシュで仮の `fn main() {}` が本番イメージに残った → COPY 後に `touch` と成果物削除を入れる(backend/Dockerfile のコメント参照)。コンテナは必ず `/health` を叩いて確かめる
- B03 コンパイル時にファイルを埋め込むマクロ(`sqlx::migrate!`)を、build.rs の `rerun-if-changed` なしで入れた → `include_*!`・`migrate!` を足すときは build.rs で埋め込み元を見張らせる
- B04 domain に外部 crate を足したのに、層ごとの「依存してよい」一覧を直さなかった → domain で新しい crate を use したら、ARCHITECTURE.md §2・domain/AGENTS.md と ADR を同じ PR で直す
- B05 表を消すテストが、本番と同じ名前の `DATABASE_URL` を読んでいた → 破壊的なテストは専用の環境変数(`KAMATTA_TEST_*`)だけを読み、つないだ先の DB 名を確かめてから消す
- B06 開発用の代わり(手元のディスク)が、本物(Supabase)なら失敗する場合(無いファイルの署名)を通してしまい、1 件の失敗で一覧全体が 500 になるのを見逃した → 外部サービスの代わりには本物と同じ失敗をさせ、一覧で外部サービスを呼ぶ所には 1 件だけ失敗する偽物のテストを足す
- B07 1 つのテストで複数のガードを順に試し、エラーの種類だけを見たため、締切のガードが定員のガードに隠れ、消しても落ちなかった → ガードごとに、ほかの条件をすべて満たした状態を作って断られることを見て、文言まで比べる。確かめ方: 図の Err ごとに、app の if を 1 つ消して `cargo test` が落ちるかを見る(機械にするなら cargo-mutants)
