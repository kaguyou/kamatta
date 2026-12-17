# Supabase の使い方と癖(ADR-0005)

DB(PostgreSQL 17)と、写真・動画の保存(ストレージ)に使う。1 プロジェクトにまとめる。

## プロジェクト作成
1. https://supabase.com でプロジェクトを作る。リージョンは Tokyo(`ap-northeast-1`)。Cloud Run と同じ東京に置く
2. DB パスワードは生成された強いものを使い、Secret Manager にだけ保存する(ADR-0005 §4)
3. ストレージでバケット `kamatta-media` を作る。公開バケットにはしない(署名付き URL で配る)

## 接続文字列(ここでつまずく)
Supabase には接続の口が 3 つある。**Cloud Run からは Session pooler を使う**。

| 口 | ポート | 用途 | 注意 |
|---|---|---|---|
| Direct connection | 5432 | 常駐サーバ | **IPv6 のみ**(無料枠)。Cloud Run の外向きは IPv4 なのでつながらない |
| Session pooler(Supavisor) | 5432 | **Cloud Run の backend** | IPv4 可。プリペアドステートメント可。sqlx はこれ |
| Transaction pooler | 6543 | サーバレス関数など短命な接続 | プリペアドステートメント不可。**sqlx は動かない** |

`DATABASE_URL` の形(ダッシュボードの Connect → Session pooler からコピー):
```
postgresql://postgres.<project-ref>:<password>@aws-0-ap-northeast-1.pooler.supabase.com:5432/postgres
```
ローカルは `compose.yaml` の `postgresql://kamatta:kamatta@localhost:5432/kamatta`。

## マイグレーション
- sqlx のマイグレーション(`backend/migrations/*.sql`)を正とする。Supabase のダッシュボードでテーブルを手で作らない
- 本番にも手元にも、backend が起動時に未適用分を当てる(ADR-0058)。手で `sqlx migrate run` しなくてよい。当てられなければ backend は起動しない
- RLS(行レベルセキュリティ)は **全表で有効にし、ポリシーは置かない**(ADR-0036)。Supabase は public の表を Data API(PostgREST)に出すので、
  有効にしないと URL と公開用の鍵(publishable / anon key)だけで全表を読み書きできる。ポリシーが無ければ、公開用の鍵では Data API から 1 行も見えない(service role 鍵は RLS を通らないので、漏れると全表に触れる。下の「ストレージ」の注意と同じ)
- 認可は今までどおり `app` 層が行う(ARCHITECTURE.md)。RLS のポリシーで認可を書かない。backend は表の持ち主として直接つなぐので RLS の影響を受けない
- 表を足すマイグレーションには、その表の `ALTER TABLE ... ENABLE ROW LEVEL SECURITY;` も書く(`make lint-repo` が見る)。
  公開用の鍵はアプリに配らない(配る必要が無い)

## ストレージ
- backend が `SUPABASE_SERVICE_ROLE_KEY` でアップロードし、閲覧は有効期限付きの署名 URL を返す
- service role 鍵は RLS を無視できる。**Android / 管理 Web には絶対に埋め込まない**
- 論理削除された投稿の実ファイルは、当面は残す(消す方針を決めたら ADR)

## 無料枠の目安(2026 年時点、変わるので公式を見る)
- DB 500MB、ストレージ 1GB、転送 5GB/月
- **1 週間アクセスが無いとプロジェクトが一時停止**する。発表前に一度ダッシュボードを開いて復帰させる
