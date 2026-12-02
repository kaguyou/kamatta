# ADR-0005: API は Cloud Run、DB は Supabase に置く

- 状態: 採用
- 日付: 2026-12-02
- 関係する計画: docs/exec-plans/completed/2026-12-02-デプロイ構成.md

## 背景
骨組みと検査は揃った(ADR-0003 / 0004)が、本番の置き場所が無かった。
シーケンス図は Google 認証と Supabase ストレージを前提にしており、置き場所はこれらに寄せるのが自然。
学校課題なので、無料枠に収まり、構成要素が少ないことを優先する。

## 決めたこと
- **API(Rust)は Google Cloud Run** で動かす。コンテナは `backend/Dockerfile`、デプロイは GitHub Actions(`deploy.yml`)から
- **DB は Supabase の PostgreSQL**。写真・動画も同じ Supabase プロジェクトのストレージに置く(鍵と請求を 1 か所にする)
- 認証は Google 認証のまま(GCP に寄せたので OAuth クライアントも同じプロジェクト)
- 本番の秘密情報は Cloud Run の環境変数(Secret Manager 参照)に置く。リポジトリには `.env.example` の一覧だけ
- ローカルの DB は `compose.yaml` の PostgreSQL。Supabase と同じメジャー版(17)を使う
- ドメインは当面 Cloud Run の既定(`*.run.app`)。独自ドメインは必要になってから(Cloudflare を想定)

## 検討した選択肢
| 選択肢 | 利点 | 欠点 |
|---|---|---|
| Cloud Run + Supabase(採用) | Google 認証と同じ GCP。0 台までスケールダウンで無料枠。Supabase に DB とストレージが同居 | コールドスタートが数百 ms。Cloud Run → Supabase は pooler 経由(IPv4)が必要 |
| Fly.io + Supabase | 設定が最も少ない。常時起動で遅延なし | GCP と別アカウント。無料枠が縮小傾向 |
| Supabase だけ(Edge Functions) | 1 サービスで済む | Rust が動かない(ADR-0003 と矛盾) |
| VPS 1 台 | 自由度が高い | OS の面倒を見る。課題の規模に合わない |

## まだ決めていないこと(決めたら新しい ADR か本 ADR の追記)
- 管理 Web の置き場所: Cloudflare Pages か、backend が静的配信するか
- Android の配布: APK 直渡しか Play 内部テストか。署名用 keystore の作成と保管場所
- プッシュ通知の有無(FCM を使うか、アプリ内の通知一覧だけか)
- DM / イベントチャットの即時性(ポーリング / WebSocket / Supabase Realtime)
- 学内アカウントの判定: 大学が Google Workspace を使っているか未確認。使っていなければ sd01 / 02 / 24 が変わる

## 結果・影響
- 良くなること: ローカル(compose)・CI(サービスコンテナ)・本番(Supabase)が同じ PostgreSQL 17 で揃う。デプロイが main への push だけになる
- 悪くなること・引き受ける負債: Supabase の直結は IPv6 のみなので Cloud Run からは Session pooler を使う(sqlx のプリペアドステートメントは Transaction pooler では動かない)。詳細は `docs/references/supabase.md`
- 変わるファイル・文書: backend/Dockerfile、compose.yaml、.github/workflows/deploy.yml、docs/references/deploy-cloud-run.md、supabase.md、ARCHITECTURE.md §1、AGENTS.md §6
