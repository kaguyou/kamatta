# kamatta

学内限定の交流 SNS。本学の学生が他学部・他学年と知り合い、投稿・イベント・施設状況を共有する。

| 部品 | 言語 | 場所 | 起動 |
|---|---|---|---|
| API サーバ | Rust(axum) | `backend/` | `make run-backend` → http://localhost:8080/health |
| 学生向けアプリ | Kotlin(Jetpack Compose) | `android/` | `make run-android`(エミュレータ or 実機) |
| 管理者向け Web | TypeScript(Vite + React) | `admin-web/` | `make run-admin-web` → http://localhost:5173 |

## 設計の成果物
設計はウォーターフォールで進めている(要件定義 → 基本設計 → 詳細設計 → 実装)。各工程の成果物は次のとおり。
**「正」** と書いたものが今の設計で、写し・生成物は手で直さない(直すときは「更新のしかた」の元を直す)。

| 工程 | 成果物 | 場所 | 状態 | 更新のしかた |
|---|---|---|---|---|
| 要件定義 | 要件定義書 | [docs/references/requirements.md](docs/references/requirements.md) | 2026-10-06 版の写し。**古い**(背景として読むだけ) | 元 PDF が変わったら写し直す |
| 要件定義 | 製品仕様(領域ごとの「今の仕様」・画面一覧と状態) | [docs/product-specs/](docs/product-specs/index.md) | **正**。図と食い違うときはこちらが優先(ADR-0038) | 手で書き換える |
| 基本設計 | 画面レイアウト(利用者向け 57 画面、Android の XML) | [docs/references/android-layout/](docs/references/android-layout/README.md) | デザイン側から届いた写し(2026-12-07 版) | 新しい版が届いたら上書き |
| 基本設計 | シーケンス図(画面ごとの挙動、42 枚) | [docs/references/seqdiag/](docs/references/seqdiag/index.md) | **正**(挙動)。2026-12-08 に凍結(ADR-0035) | `make gen-seqdiag SEQDIAG_PDF=<PDF>` |
| 詳細設計 | クラス図(エンティティ・DM・ctl・画面、6 枚) | [docs/design-docs/classdiag/](docs/design-docs/classdiag/README.md)(PlantUML)、図は [docs/generated/classdiag/](docs/generated/classdiag/) | **正**(データと API) | `.puml` を直して `make gen-classdiag` |
| 詳細設計 | ER 図と表の定義 | [docs/design-docs/er-diagram.md](docs/design-docs/er-diagram.md)(Mermaid) | **正**(表) | 手で書き換える。表を変えるときは先にここ |
| 詳細設計 | テーブル定義(実装) | [backend/migrations/](backend/migrations/)、一覧は [docs/generated/db-schema.md](docs/generated/db-schema.md) | ER 図から写したもの | 次の番号のマイグレーションを足し、`make gen-docs` |
| 全工程 | 設計判断の記録(ADR) | [docs/design-docs/index.md](docs/design-docs/index.md) | 追記のみ(過去は書き換えない) | `/adr` で新しい番号を足す |
| 全工程 | 設計レビューの記録 | [docs/design-docs/reviews/](docs/design-docs/reviews/) | 日付つき | レビューのたびに足す |

食い違うときの優先: 製品仕様の「今の仕様」> シーケンス図(挙動)> クラス図(データと API)・ER 図(表)。製品仕様が図より新しい(ADR-0038)。要件定義書は根拠にしない。どこにも書いていないことは質問して止まり、決まったら仕様は製品仕様に、技術・設計の判断は ADR に書く。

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
- shellcheck と PlantUML だけは、無くても手元では「スキップ」と言って飛ばす(CI は必ず入れて回し、無ければ落とす)。
  シェルのスクリプトを直すときは入れておくと、CI で初めて指摘されずに済む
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
                   test-on-stop.sh(停止時フックのふるまいのテスト)、gen-db-schema.sh(db-schema.md の中身)、
                   find-python.sh(動く Python を探す)、seqdiag/(PDF → markdown)
.claude/           権限(settings.json)・フック(hooks/)・スキル(skills/)・エージェント(agents/)・コマンド(commands/)
.github/           CI(check.yml = make check)、CD(deploy.yml → Cloud Run)、PR テンプレ、Dependabot、
                   @claude 連携(Issue から呼ぶと PR まで作る。マージは人)、PR の自動レビュー、週 1 の文書点検
```
backend/・android/・admin-web/ と backend/src の各層には、そのフォルダの目次(`AGENTS.md`)がある。
