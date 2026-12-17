# backend/src/domain — 領域(ドメイン)

> 親: [../../AGENTS.md](../../AGENTS.md)。ARCHITECTURE.md §3 の `backend/src/domain/` 行と一致させる。

## 責務
型、不変条件、純粋な計算、リポジトリの trait。シーケンス図の「○○」(DM の付かないエンティティ)がここの型。

## 依存
- 依存してよい: 標準ライブラリ、serde(型の表現)、thiserror(エラー型)、chrono(日時の型。時刻の取得は `Clock` で注入)、async-trait(DM の trait)。これ以外を足すときは ADR と ARCHITECTURE.md §2 も直す(ADR-0059)
- 依存してはいけない: `app` `infra` `entry`、DB クライアント、HTTP、時刻の直接取得

## ルール
- I/O を書かない。外部が必要なら trait を定義し、実装は `infra` に置く
- 不変条件はコンストラクタで守る(不正な値の型を作らせない)
- 1 エンティティ = 1 ファイル(`health.rs` が見本)。`mod.rs` に列挙する
