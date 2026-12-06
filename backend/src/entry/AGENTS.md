# backend/src/entry — 入口

> 親: [../../AGENTS.md](../../AGENTS.md)。ARCHITECTURE.md §3 の `backend/src/entry/` 行と一致させる。

## 責務
HTTP ルータの組み立て、認証ミドルウェア、環境変数の読み込み、`infra` の実装を `app` へ差し込む配線。

## 依存
- 依存してよい: `app` `domain` `infra`(ここだけが全部を知る)

## ルール
- 業務ルールを書かない。入力の JSON → `domain` の型への変換と、`Result` → HTTP 状態コードへの変換だけ
- 環境変数は `run()` で 1 回だけ読み、値として下へ渡す(`.env.example` に一覧)
- `router()` は起動と分けておく(統合テストが `oneshot` で叩く)
- 認証済みの ID と「ユーザーか管理者か」の区別はミドルウェアで取り出し、ハンドラはその 2 つだけを受け取る(ADR-0010)
