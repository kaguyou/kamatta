# ADR-0081: イベント前日のお知らせ(sd42)は Cloud Scheduler から共有シークレット認証の内部エンドポイントで実行する

- 状態: 採用
- 日付: 2026-12-17
- 関係する計画: `docs/exec-plans/completed/2026-12-17-イベント(sd07〜09・40・42).md`
- 関係する ADR / Issue: ADR-0013(定期実行のしくみ・認証・二重送信の防ぎ方を「まだ決めていない」とした。それをこの ADR で決める)、#150「イベント前日のお知らせの定期実行のしくみと認証、二重送信の防ぎ方」

## 背景
イベント前日のお知らせ(sd42)には画面がなく、定期実行(スケジューラー)から呼び出され、翌日(日本時間)に開催される未削除・未中止のイベントの参加者へ通知を登録する。
API サーバ(`kamatta-backend`)は Cloud Run 上で `--allow-unauthenticated` として公開され(ADR-0005・`docs/runbooks/deploy-cloud-run.md`)、利用者・管理者は独自の自動ログイントークン(`Authorization: Bearer ...`)で認証する(ADR-0010)。
そのため、sd42 の起動口を Cloud Run 上の HTTP エンドポイントとして置く場合、一般利用者や管理者、外部の第三者が勝手に呼び出せない保護方式と、再実行しても二重通知にならない仕組みを技術判断として決める必要がある。

## 決めたこと
- 起動口は `kamatta-backend` の内部エンドポイント `POST /internal/jobs/events/day-before-reminders` とし、本番では GCP の Cloud Scheduler から 1 日 1 回呼び出す(具体的な実行時刻・ジョブ作成は GCP 側の運用設定 #153)
- 認証は共有シークレット方式とする
  - 環境変数 `SCHEDULER_SECRET`(Secret Manager から Cloud Run へ注入、`.env.example` に記載)を `entry` 起動時に 1 回だけ読む
  - リクエストヘッダ `X-Scheduler-Secret` の値を定数時間比較で照合し、一致しない場合および `SCHEDULER_SECRET` が未設定・空の場合は常に `401 Unauthorized` で拒否する(fail-closed)。利用者・管理者の自動ログイントークン(`Authorization: Bearer ...`)では呼び出せない
- 「翌日」の判定はキャンパス所在地の日本時間(`Asia/Tokyo`, UTC+9)の日付を基準とする(`(starts_at AT TIME ZONE 'Asia/Tokyo')::date = ((now AT TIME ZONE 'Asia/Tokyo')::date + 1)`)
- 再実行や Cloud Scheduler のリトライでも二重に通知しないよう(sd42-11)、対象イベントごとにトランザクション内でイベント行をロック(`FOR UPDATE`)し、同一 `(to_user_id, event_id, notification_kind = 8)` の通知がまだ存在しない宛先だけに INSERT する

## 検討した選択肢
| 選択肢 | 利点 | 欠点 |
|---|---|---|
| Cloud Scheduler → 共有シークレット(`X-Scheduler-Secret`)認証の内部エンドポイント(採用) | `--allow-unauthenticated` の Cloud Run 構成にそのまま乗る。単体・統合・ローカルテストが容易で、追加のデプロイ基盤が要らない | 漏洩時は Secret Manager と Cloud Scheduler の両方でシークレットをローテーションする必要がある(#153) |
| Cloud Scheduler の OIDC ID トークンを `backend` で検証する | 共有シークレットの管理が不要 | サービスアカウント email・audience の設定と Google OIDC 検証コードが別途増え、ローカル開発やテストの組み立ても重くなる |
| Cloud Run Jobs として別バイナリ・別コンテナで動かす | HTTP エンドポイントを公開せずに済む | Dockerfile・デプロイ手順・CI 構成が二重化し、小規模な定期処理に対して運用負荷が大きい |

## 結果・影響
- 良くなること: 一般ユーザー・管理者の認証経路と完全に分離された状態で sd42 を安全に定期実行でき、リトライしても二重通知が起きない
- 悪くなること: 本番稼働前に Secret Manager への `SCHEDULER_SECRET` 登録と Cloud Scheduler ジョブ作成が必要になる(#153)
- 変わるファイル・文書: `.env.example`、`docs/runbooks/deploy-cloud-run.md`、`docs/design-docs/index.md`、`backend/src/entry/mod.rs`、`backend/src/entry/routes.rs`、`backend/src/entry/state.rs`
