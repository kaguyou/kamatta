# ADR-0085: ルータの状態は AppState 1 つにまとめ、機能ごとの依存を FromRef で取り出す

- 状態: 採用
- 日付: 2026-12-17
- 関係する計画: なし(ADR-0060 の開発用ログインと同じ PR #144 で入れた、配線の土台)

## 背景
sd01 のルータは、状態に認証の依存(`AuthDeps`)をそのまま渡していた(`router_with_deps`)。sd02 以降は機能ごとに依存(リポジトリ・時計など)が増え、利用者側と管理者側の画面を並行して足す。
1 つの状態の型を全員が書き換えると、並行した PR が同じ行を奪い合って競合する。認証の extractor(`Authenticated`)も、どの状態の下でも使える必要がある。

## 決めたこと
- ルータの状態は `entry/state.rs` の `AppState` 1 つにする。機能ごとに `app::<機能>::<機能>Deps` を作り、`AppState` にフィールドを 1 つ足して、`impl FromRef<AppState> for <機能>Deps` を 1 つ書く
- ハンドラは `State<<機能>Deps>` で自分の機能の依存だけを受け取る。ほかの機能の依存には触らない
- `Authenticated` は `AuthDeps: FromRef<S>` を満たす任意の状態 `S` で使える形にする
- 既存のテストが使う `router_with_deps(AuthDeps)` は、`AppState` を組んで `app_router` を呼ぶ包みとして残す

## 検討した選択肢
| 選択肢 | 利点 | 欠点 |
|---|---|---|
| `AppState` 1 つ + 機能ごとの Deps を `FromRef` で取り出す(採用) | 機能を足す変更が state.rs の 1 フィールド・1 impl に収まる。ハンドラが要らない依存を見ない | state.rs の同じ場所に並行して足すと、行の競合は起きる(中身は足し合わせるだけ) |
| 機能ごとに `Router<XxxDeps>` を作り、`with_state` してから `merge` する | 機能ごとに完全に分かれる | `Authenticated` のように機能をまたいで使う依存を、各 Deps に重ねて持たせることになる |
| 全部の依存を 1 つの大きな Deps 構造体にまとめる | 型が 1 つで単純 | ハンドラがすべての依存を見られ、テストで全部を用意する必要がある |

## 結果・影響
- 良くなること: 機能を足す PR は、自分の Deps と state.rs の 2 か所だけで配線できる。テストは機能の Deps だけを組めばよい
- 悪くなること: 並行した PR の state.rs・routes.rs は行で競合しうる。マージするときは両方のフィールドと impl を足し合わせる
- 変わるファイル・文書: `backend/src/entry/state.rs`、`backend/src/entry/routes.rs`、`backend/src/entry/auth.rs`、`backend/src/entry/mod.rs`、`backend/tests/auth.rs`、`ARCHITECTURE.md`(§2)、`backend/AGENTS.md`、`docs/design-docs/index.md`
