# backend/src/app — 用途(ユースケース)

> 親: [../../AGENTS.md](../../AGENTS.md)。ARCHITECTURE.md §3 の `backend/src/app/` 行と一致させる。

## 責務
1 ユースケース = 1 関数。シーケンス図の「○○画面ctl」が受けるメッセージ 1 本がここの 1 関数。
DM への呼び出し順(図の ctl → DM)をそのまま書く。

## 依存
- 依存してよい: `domain`
- 依存してはいけない: `infra` `entry`。外部は `domain` の trait を引数(ジェネリクス or `Arc<dyn Trait>`)で受け取る
- 別のユースケース(`crate::app::…`)も import しない(「依存してよい: `domain`」のとおり)。2 画面以上で使う業務ルール(集計の窓などの定数)は `domain` に置く。`scripts/check-deps.sh` が落とす

## ルール
- SQL・HTTP・ファイルパスを書かない
- 監査ログ(ユーザー操作ログ / 管理者操作ログ)は図に「記録する()」がある箇所で trait 経由で呼ぶ
- 単体テストは `#[cfg(test)]` で、trait のモックを渡して書く
