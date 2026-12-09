# kamatta

学内限定の交流 SNS。本学の学生が他学部・他学年と知り合い、投稿・イベント・施設状況を共有する。

| 部品 | 言語 | 場所 | 起動 |
|---|---|---|---|
| API サーバ | Rust(axum) | `backend/` | `make run-backend` → http://localhost:8080/health |
| 学生向けアプリ | Kotlin(Jetpack Compose) | `android/` | `make run-android`(エミュレータ or 実機) |
| 管理者向け Web | TypeScript(Vite + React) | `admin-web/` | `make run-admin-web` → http://localhost:5173 |

## はじめかた
```bash
make setup     # cargo fetch / npm ci / Android SDK の場所
make check     # lint → 依存の向き → テスト。これが通れば完了
```

## Windows で動かす
`make check` は bash と make を前提にしている。CI は Ubuntu で同じ `make check` を回す(`.github/workflows/check.yml`)。

**コードを直すとき: WSL2 を使う(おすすめ)。** CI と同じ Ubuntu なので、上の「はじめかた」がそのまま動く。
```powershell
wsl --install -d Ubuntu      # PowerShell(管理者)で 1 回。再起動が要る
```
```bash
# ここから Ubuntu の中。リポジトリは /mnt/c ではなく Ubuntu 側(~/)に clone する(遅さと改行の事故を避ける)
sudo apt update && sudo apt install -y make build-essential python3-yaml shellcheck
# Rust(rustup)、Node 22、DB 用の Docker を入れたら
make setup && make db-up && make check
```

**文書だけ直すとき: Git Bash のままでよい。** make と Python を入れれば、文書に関係する検査は回せる。
```powershell
winget install ezwinports.make        # make
winget install Python.Python.3.13     # Python。入れたら Git Bash を開き直す
```
```bash
python -m pip install pyyaml          # YAML の検査に使う
make lint-repo                        # 文書だけの変更なら、これが通れば PR を出してよい。残りは CI が回す
```
- Windows の `python3` は、ストアを開くだけの入れ物のことがある。検査スクリプトは `python3` → `python` → `py -3` の順に、動くものを探す(`scripts/find-python.sh`)
- 道具が足りないときは、何を入れればよいかを言って失敗する。「JSON として読めない」と出たら、本当にファイルが壊れている
- 「`\r`: command not found」のような改行のエラーが出たら、この手順が入る前に clone した作業コピーの改行が CRLF のまま残っている。変更を push してから clone し直す(`.gitattributes` は取り出し済みのファイルを直さない)
- Git Bash で `make check` 全体(Rust・Node・Android・DB)を回すことは確かめていない。コードを直すときは WSL2 を使う

## 読む順番
AI エージェントも人も [AGENTS.md](AGENTS.md) から。地図は [ARCHITECTURE.md](ARCHITECTURE.md)、
画面の挙動は [docs/references/seqdiag/](docs/references/seqdiag/index.md)(シーケンス図 42 枚の写し。2026-12-08 に凍結、ADR-0035)。

## 構成
```
AGENTS.md          目次(どのツールも読む、100 行以内)。置き場所の表は §3
CLAUDE.md          @AGENTS.md + Claude 専用の指示
ARCHITECTURE.md    全体の地図と依存の向き
Makefile           コマンドの入口(check / setup / run-* / db-up / gen-docs / container-build)
compose.yaml       ローカルの DB(PostgreSQL 17)。本番は Supabase
.env.example       必要な環境変数の一覧(値は入れない)
backend/           Rust API。src/{entry,app,domain,infra} + tests/、migrations/(DB の表)、Dockerfile(本番のコンテナ)
android/           Kotlin アプリ。app/src/main/java/jp/kamatta/app/
admin-web/         TypeScript 管理 Web。src/api/(画面は src/pages/ に置く。まだない)
docs/
├── design-docs/   core-beliefs.md、adr/(設計判断。索引は index.md)、classdiag/(クラス図の PlantUML)、
│                  er-diagram.md(ER 図)、reviews/(日付つきのレビュー)
├── exec-plans/    active/、completed/、tech-debt-tracker.md(計画のテンプレは README.md)
├── product-specs/ 画面一覧(図 42 枚)と状態、領域ごとの「今の仕様」(通知・イベント・予定・アカウントと設定・通報)
├── references/    外から写した資料: 要件定義書、seqdiag/(図の写し、機械生成)、android-layout/(デザインから届いたレイアウト XML)
├── runbooks/      自分たちで更新する手順書: deploy-cloud-run.md(GCP の準備)、supabase.md
├── generated/     db-schema.md、classdiag/*.svg(手で触らない、make gen-docs)
└── QUALITY_SCORE.md、SECURITY.md、RELIABILITY.md
scripts/           check-deps.sh(依存の向き)、lint-repo.sh(下の検査をまとめて呼ぶ)、check-svg-text.py(SVG の文字つぶれ)、
                   check-adr-immutable.sh(既存 ADR の本文の書き換え)、check-structure.sh(この「構成」と AGENTS.md §3 と実物の一致)、
                   gen-db-schema.sh(db-schema.md の中身)、find-python.sh(動く Python を探す)、seqdiag/(PDF → markdown)
.claude/           権限(settings.json)・フック(hooks/)・スキル(skills/)・エージェント(agents/)・コマンド(commands/)
.github/           CI(check.yml = make check)、CD(deploy.yml → Cloud Run)、PR テンプレ、Dependabot、
                   @claude 連携(Issue から呼ぶと PR まで作る。マージは人)、PR の自動レビュー、週 1 の文書点検
```
backend/・android/・admin-web/ と backend/src の各層には、そのフォルダの目次(`AGENTS.md`)がある。
