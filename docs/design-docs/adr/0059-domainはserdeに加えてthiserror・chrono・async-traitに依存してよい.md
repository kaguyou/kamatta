# ADR-0059: domain は serde に加えて thiserror・chrono・async-trait に依存してよい

- 状態: 採用
- 日付: 2026-12-17
- 関係する計画: docs/exec-plans/completed/2026-12-17-sd01ログインのbackend.md

## 背景
ARCHITECTURE.md §2 は「domain は標準ライブラリと serde のみ」、`backend/src/domain/AGENTS.md` は「標準ライブラリ・serde・thiserror」としていた。
sd01 で domain に初めて業務の型と DM の trait(GoogleアカウントDM など)を置いたところ、次の 3 つが要った。
- 日時(トークンの有効期限・操作日時): 標準ライブラリには暦の日時が無い
- DM の trait の非同期メソッドを `Arc<dyn …>` で差し替える(テストで偽物を入れる): 標準の `async fn` を持つ trait は、今の Rust では `dyn` にできない
- エラー型: AGENTS.md では許していたが、ARCHITECTURE.md に無かった

## 決めたこと
- domain が依存してよい crate は、標準ライブラリ・serde・thiserror・chrono・async-trait の 5 つにする
- どれも型と trait の形を決めるだけで、I/O をしない。時刻の取得はこれまでどおり `Clock` の trait で注入し、domain の中で `Utc::now()` を呼ばない
- これ以外を domain で使うときは、同じ PR で ADR と ARCHITECTURE.md §2・domain/AGENTS.md を直す

## 検討した選択肢
| 選択肢 | 利点 | 欠点 |
|---|---|---|
| 5 つを許す(採用) | 期限や日時を型で持てる。DM を trait で差し替えてテストできる | 決まりが少し広がる |
| 日時を i64(UNIX 時刻)で持ち、trait は手で `Pin<Box<dyn Future>>` を返す | 標準ライブラリだけで済む | 期限の計算や DB・JSON との変換を自前で書く。trait が読みにくい |
| DM の trait を app に置く | domain は小さいまま | ARCHITECTURE.md の「trait は domain、実装は infra」と食い違う |

## 結果・影響
- 良くなること: 図の「○○」と「○○DM」を、そのまま domain の型と trait にできる
- 悪くなること: domain が外の crate の版の上げ下げに付き合う(どれも広く使われていて、変わりにくい)
- 変わるファイル・文書: ARCHITECTURE.md §2、`backend/src/domain/AGENTS.md`
