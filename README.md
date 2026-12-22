# kamatta

学内限定の交流 SNS。本学の学生が他学部・他学年と知り合い、投稿・イベント・施設状況を共有する。

| 部品 | 言語 | 場所 | 起動 |
|---|---|---|---|
| API サーバ | Rust(axum) | `backend/` | `make run-backend` → http://localhost:8080/health |
| 学生向けアプリ | Kotlin(Compose Multiplatform に移行済み: ADR-0032・ADR-0057) | `android/` | `make run-android`(Android) / Xcode(`android/iosApp/`) |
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
| 詳細設計 | テーブル一覧・テーブルレイアウト(44 表の列の型・必須・キー・初期値・参照先) | [docs/generated/table-layout/table-list.md](docs/generated/table-layout/table-list.md)(一覧)、[table-layout.md](docs/generated/table-layout/table-layout.md)(表ごとの詳細) | ER 図から作る生成物(手で直さない) | ER 図を直して `make gen-docs`(分類・説明・初期値は `scripts/gen-table-layout.py`) |
| 詳細設計 | テーブル定義(実装) | [backend/migrations/](backend/migrations/)、一覧は [docs/generated/db-schema.md](docs/generated/db-schema.md) | ER 図から写したもの | 次の番号のマイグレーションを足し、`make gen-docs` |
| 全工程 | 設計判断の記録(ADR) | [docs/design-docs/index.md](docs/design-docs/index.md) | 追記のみ(過去は書き換えない) | `/adr` で新しい番号を足す |
| 全工程 | 設計レビューの記録 | [docs/design-docs/reviews/](docs/design-docs/reviews/) | 日付つき | レビューのたびに足す |

食い違うときの優先: 製品仕様の「今の仕様」> シーケンス図(挙動)> クラス図(データと API)・ER 図(表)。製品仕様が図より新しい(ADR-0038)。要件定義書は根拠にしない。どこにも書いていないことは質問して止まり、決まったら仕様は製品仕様に、技術・設計の判断は ADR に書く。

## はじめかた
`make setup` → `make check`(通れば完了)。コマンドの一覧は [AGENTS.md §6](AGENTS.md#6-コマンド)。

## Windows で動かす
`make check` は bash と make を前提にしている。Windows の準備(コードは WSL2、文書だけなら Git Bash)は [docs/runbooks/windows.md](docs/runbooks/windows.md)。

## 読む順番
AI エージェントも人も [AGENTS.md](AGENTS.md) から。地図は [ARCHITECTURE.md](ARCHITECTURE.md)、
画面の挙動は [docs/references/seqdiag/](docs/references/seqdiag/index.md)(シーケンス図 42 枚の写し。2026-12-08 に凍結、ADR-0035)。

## 構成
```
AGENTS.md          目次(どのツールも読む、100 行以内)。置き場所の表は §3
CLAUDE.md          @AGENTS.md + Claude 専用の指示
ARCHITECTURE.md    全体の地図と依存の向き
Makefile           コマンドの入口(check / setup / run-* / db-up / gen-docs / container-build / adr-list)
compose.yaml       ローカルの DB(PostgreSQL 17)。本番は Supabase
.env.example       必要な環境変数の一覧(値は入れない)
backend/           Rust API。src/{entry,app,domain,infra} + tests/、migrations/(DB の表)、Dockerfile(本番のコンテナ)
android/           Kotlin + Compose Multiplatform アプリ。shared/(共通・OS 別)、androidApp/、iosApp/
admin-web/         TypeScript 管理 Web。src/api/(画面は src/pages/ に置く。まだない)
docs/
├── design-docs/   core-beliefs.md、adr/(設計判断。一覧はフォルダで、表は make adr-list)、classdiag/(クラス図の PlantUML)、
│                  er-diagram.md(ER 図)、reviews/(日付つきのレビュー)
├── failure-log/   AGENTS.md §9「過去の失敗」の ID ごとの、起きた記録(1 回 = 1 ファイル。書き方は README.md)
├── exec-plans/    active/、completed/(計画のテンプレは README.md)。tech-debt-tracker.md はやめた案内だけ(ADR-0055)
├── product-specs/ 画面一覧(図 42 枚)と状態、領域ごとの「今の仕様」(通知・イベント・予定・アカウントと設定・通報)
├── references/    外から写した資料: 要件定義書、seqdiag/(図の写し、機械生成)、android-layout/(デザインから届いたレイアウト XML)
├── runbooks/      自分たちで更新する手順書: deploy-cloud-run.md(GCP の準備)、supabase.md、windows.md(Windows の準備)
├── generated/     db-schema.md、table-layout/*.md、classdiag/*.svg(手で触らない、make gen-docs)
└── QUALITY_SCORE.md、SECURITY.md、RELIABILITY.md
scripts/           check-deps.sh(依存の向き)、lint-repo.sh(下の検査をまとめて呼ぶ)、check-svg-text.py(SVG の文字つぶれ)、
                   check-adr-immutable.sh(既存 ADR の本文の書き換え)、check-adr-index.sh(ADR の題名・状態・日付の行と番号の重なり)、
                   adr-list.sh(ADR の一覧を表で出す。make adr-list)、check-failure-log.sh(「過去の失敗」の ID と docs/failure-log/ の一致)、
                   check-structure.sh(この「構成」と AGENTS.md §3 と実物の一致)、
                   check-issue-refs.sh(番号の無い Issue・PR への先送りと、Issue にまだ足していない「#N に足す項目」)、check-doc-paths.sh(計画・ADR に書いた場所があるか、差分のファイルが「変わるファイル」にあるか)、
                   check-behavior-change.sh(計画の「既存挙動の変更」を product-specs・ADR にも書いたか)、
                   check-client-limits.sh(画面の上限が backend か ADR にあるか)、
                   test-on-stop.sh(停止時フックのふるまいのテスト)、test-adr-index.sh(check-adr-index.sh のテスト)、
                   test-issue-refs.sh(check-issue-refs.sh のテスト)、test-deps.sh(check-deps.sh のテスト)、
                   test-doc-paths.sh(check-doc-paths.sh のテスト)、test-behavior-change.sh(check-behavior-change.sh のテスト)、
                   test-client-limits.sh(check-client-limits.sh のテスト)、test-failure-log.sh(check-failure-log.sh のテスト)、
                   test-migrations.sh(マイグレーションと制約のテスト)、
                   gen-db-schema.sh(db-schema.md の中身)、gen-table-layout.py(テーブル一覧・レイアウト。ER 図から作る)、
                   find-python.sh(動く Python を探す)、seqdiag/(PDF → markdown)
.claude/           権限(settings.json)・フック(hooks/)・スキル(skills/)・エージェント(agents/)・コマンド(commands/)
.github/           CI(check.yml = make check、ios.yml = macOS の iOS ビルド検査)、CD(deploy.yml → Cloud Run)、PR テンプレ、Dependabot、
                   @claude 連携(Issue から呼ぶと PR まで作る。マージは人)、PR の自動レビュー、週 1 の文書点検
```
backend/・android/・admin-web/ と backend/src の各層には、そのフォルダの目次(`AGENTS.md`)がある。
