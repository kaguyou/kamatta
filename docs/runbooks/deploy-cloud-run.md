# Cloud Run へのデプロイ準備(ADR-0005)

GitHub Actions(`.github/workflows/deploy.yml`)が main への push で API を出すために、GCP 側で 1 回だけ行う準備。
ブラウザか `gcloud` CLI で行う。CLI は入っていないので、使うなら `sudo dnf install google-cloud-cli` か公式手順で入れる。

## 1. プロジェクトと API
```bash
gcloud projects create <PROJECT_ID> --name=kamatta
gcloud config set project <PROJECT_ID>
gcloud services enable run.googleapis.com artifactregistry.googleapis.com \
  iamcredentials.googleapis.com secretmanager.googleapis.com
```
リージョンは `asia-northeast1`(東京)を使う。

## 2. イメージ置き場(Artifact Registry)
```bash
gcloud artifacts repositories create kamatta --repository-format=docker --location=asia-northeast1
```

## 3. デプロイ用のサービスアカウントと Workload Identity Federation
GitHub Actions に鍵ファイルを渡さず、リポジトリの ID トークンで認証させる。
```bash
PROJECT_NUMBER=$(gcloud projects describe <PROJECT_ID> --format='value(projectNumber)')
gcloud iam service-accounts create github-deploy --display-name="GitHub Actions deploy"
SA=github-deploy@<PROJECT_ID>.iam.gserviceaccount.com
for role in roles/run.admin roles/artifactregistry.writer roles/iam.serviceAccountUser; do
  gcloud projects add-iam-policy-binding <PROJECT_ID> --member="serviceAccount:$SA" --role="$role"
done

gcloud iam workload-identity-pools create github --location=global --display-name=GitHub
gcloud iam workload-identity-pools providers create-oidc github \
  --location=global --workload-identity-pool=github \
  --issuer-uri=https://token.actions.githubusercontent.com \
  --attribute-mapping="google.subject=assertion.sub,attribute.repository=assertion.repository" \
  --attribute-condition="assertion.repository=='kaguyou/kamatta' && assertion.ref=='refs/heads/main' && assertion.workflow_ref=='kaguyou/kamatta/.github/workflows/deploy.yml@refs/heads/main'"
gcloud iam service-accounts add-iam-policy-binding "$SA" \
  --role=roles/iam.workloadIdentityUser \
  --member="principalSet://iam.googleapis.com/projects/$PROJECT_NUMBER/locations/global/workloadIdentityPools/github/attribute.repository/kaguyou/kamatta"
```
条件は「このリポジトリ」だけでなく、「main ブランチの deploy.yml」に絞る。リポジトリだけの条件だと、
PR のブランチや別のワークフロー(check.yml・claude.yml など)からも GCP のデプロイ権限を取れてしまう(docs/SECURITY.md)。
前の手順(リポジトリだけの条件)でプロバイダを作った場合は、条件だけ差し替える:
```bash
gcloud iam workload-identity-pools providers update-oidc github \
  --location=global --workload-identity-pool=github \
  --attribute-condition="assertion.repository=='kaguyou/kamatta' && assertion.ref=='refs/heads/main' && assertion.workflow_ref=='kaguyou/kamatta/.github/workflows/deploy.yml@refs/heads/main'"
```

## 4. 本番の秘密情報(Secret Manager → Cloud Run の環境変数)
`.env.example` の項目のうち値が要るものを登録する。リポジトリには入れない。
```bash
printf '%s' 'postgresql://...' | gcloud secrets create DATABASE_URL --data-file=-
# GOOGLE_CLIENT_ID, GOOGLE_ALLOWED_HD, SUPABASE_URL, SUPABASE_SERVICE_ROLE_KEY, SUPABASE_BUCKET, SCHEDULER_SECRET も同様
```
Cloud Run の実行用サービスアカウント(既定の compute SA か専用のもの)に `roles/secretmanager.secretAccessor` を付ける。

## 5. 最初の 1 回だけ手でサービスを作る
`deploy.yml` はサービスの環境変数を引き継ぐので、初回に紐づけを作っておく。
```bash
gcloud run deploy kamatta-backend \
  --region=asia-northeast1 --image=asia-northeast1-docker.pkg.dev/<PROJECT_ID>/kamatta/kamatta-backend:latest \
  --allow-unauthenticated --port=8080 --min-instances=0 --max-instances=2 \
  --set-secrets=DATABASE_URL=DATABASE_URL:latest,GOOGLE_CLIENT_ID=GOOGLE_CLIENT_ID:latest,SUPABASE_URL=SUPABASE_URL:latest,SUPABASE_SERVICE_ROLE_KEY=SUPABASE_SERVICE_ROLE_KEY:latest \
  --set-env-vars=RUST_LOG=info
```
Cloud Run では `SUPABASE_URL` と `SUPABASE_SERVICE_ROLE_KEY` が無いと backend は起動しない(ADR-0069)。`SUPABASE_BUCKET` は既定値 `kamatta-media` があるので、別の名前にしたときだけ足す。
初回はイメージが無いので、先にローカルで `podman build -t ... backend && podman push ...` するか、
GitHub の変数を設定して `workflow_dispatch` で deploy.yml を一度手動実行する。

## 6. GitHub 側の変数(Settings → Secrets and variables → Actions → Variables)
| 変数 | 値の例 |
|---|---|
| `GCP_PROJECT_ID` | `kamatta-123456` |
| `GCP_REGION` | `asia-northeast1` |
| `AR_REPO` | `kamatta` |
| `GCP_DEPLOY_SA` | `github-deploy@kamatta-123456.iam.gserviceaccount.com` |
| `GCP_WIF_PROVIDER` | `projects/<PROJECT_NUMBER>/locations/global/workloadIdentityPools/github/providers/github` |

`GCP_PROJECT_ID` が空のあいだは deploy.yml はスキップされる(CI の `check.yml` だけが走る)。

## 7. Google 認証(OAuth クライアント)
同じプロジェクトの「API とサービス → 認証情報」で 3 つ作る。
- Android: パッケージ名 `jp.kamatta.app` と署名鍵の SHA-1(debug と release の両方)
- Web: 承認済みの JavaScript 生成元に管理 Web の URL
- サーバ検証: backend は ID トークンの `aud` が上の 2 つのどちらかであることを確かめる(`GOOGLE_CLIENT_ID` にカンマ区切りで持つ想定)

## 動作確認
```bash
curl https://kamatta-backend-<hash>-an.a.run.app/health   # {"status":"ok","service":"kamatta-backend"}
```
