# backend/src/infra — 外部(インフラ)

> 親: [../../AGENTS.md](../../AGENTS.md)。ARCHITECTURE.md §3 の `backend/src/infra/` 行と一致させる。

## 責務
`domain` の trait の実装。シーケンス図の「○○DM」(データ管理)がここ。
PostgreSQL(sqlx)、Google 認証(ID トークン検証)、Supabase ストレージ(写真・動画)。

## 依存
- 依存してよい: `domain`、各外部クライアント crate
- 依存してはいけない: `app` `entry`

## ルール
- 業務判断を書かない(「停止中なら拒否」は `app` / `domain` の仕事)
- SQL はここだけ。取り消し・解除は物理削除、アカウント削除などは論理削除(削除フラグ)で書く(ADR-0009)
- 外部サービスや API の癖は `docs/runbooks/` に書く(コードのコメントに埋めない。`docs/references/` は写しだけ)
- DB を使うテストは `DATABASE_URL` が無ければスキップではなく **失敗** させる(黙って成功しない: ADR-0002)。CI では Postgres をサービスで立てる
