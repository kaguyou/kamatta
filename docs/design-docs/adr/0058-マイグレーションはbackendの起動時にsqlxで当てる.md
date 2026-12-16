# ADR-0058: マイグレーションは backend の起動時に sqlx で当てる

- 状態: 採用
- 日付: 2026-12-17
- 関係する計画: docs/exec-plans/completed/2026-12-17-sd01ログインのbackend.md

## 背景
sd01 で backend が初めて DB につなぐ。これまでマイグレーションは、使い捨ての DB で検査する `make test-db`(psql で流す)にしか使っておらず、
手元の DB(`make db-up`)にも本番(Supabase)にも当てる仕組みが無かった。runbooks/supabase.md は「本番は当面、手元から `sqlx migrate run`。自動化は DB を足す計画で決める」としていた。

## 決めたこと
- backend は起動時に、つないだ DB へ `backend/migrations/` の未適用分を当ててから待ち受ける(`sqlx::migrate!`。適用済みかは `_sqlx_migrations` 表で見る)
- 当てられなければ起動を止める(古い表のまま動かさない)
- 本番も同じ。Cloud Run のインスタンスが同時に起動しても、sqlx が PostgreSQL のアドバイザリロックで 1 つずつ当てる。Supabase は Session pooler でつなぐので、ロックはそのまま効く(Transaction pooler では効かず、sqlx も動かない: runbooks/supabase.md)
- `make test-db` の制約の検査は、これまでどおり psql で流す(sqlx を入れなくても回るように)

## 検討した選択肢
| 選択肢 | 利点 | 欠点 |
|---|---|---|
| 起動時に当てる(採用) | 手元は `make db-up` → `make run-backend` だけで表ができる。本番の当て忘れが無い | backend の DB ユーザーに表を作る権限が要る。失敗したマイグレーションはデプロイを止める |
| 手元から `sqlx migrate run`(今までの書き方) | 当てる時を人が選べる | sqlx-cli を各自入れる。当て忘れると、新しいコードが古い表で落ちる |
| deploy.yml の中で当てる | デプロイと同じ時に当たる | CI に本番 DB の接続文字列を渡すことになる。手元の DB は別の手段が要る |

## 結果・影響
- 良くなること: 手元と本番で、表を当てる手順が 1 つになる
- 悪くなること: `DATABASE_URL` が無いと backend が起動しない(コンテナの `/health` の確認にも DB が要る)。マイグレーションに失敗すると新しい版が起動せず、Cloud Run は前の版のまま残る
- 変わるファイル・文書: `backend/src/infra/db.rs`、`backend/src/entry/mod.rs`、`docs/runbooks/supabase.md`
