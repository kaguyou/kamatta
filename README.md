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

## 読む順番
AI エージェントも人も [AGENTS.md](AGENTS.md) から。地図は [ARCHITECTURE.md](ARCHITECTURE.md)、
画面の挙動は [docs/references/seqdiag/](docs/references/seqdiag/index.md)(シーケンス図 41 枚の写し、修正中)。

## 構成
```
AGENTS.md          目次(どのツールも読む、100 行以内)
CLAUDE.md          @AGENTS.md + Claude 専用の指示
ARCHITECTURE.md    全体の地図と依存の向き
backend/           Rust API。src/{entry,app,domain,infra} + tests/
android/           Kotlin アプリ。app/src/main/java/jp/kamatta/app/
admin-web/         TypeScript 管理 Web。src/{api,pages}
docs/
├── design-docs/   core-beliefs.md、adr/(0003 スタック、0004 構成)
├── exec-plans/    active/、completed/、tech-debt-tracker.md
├── product-specs/ 画面一覧(41 画面)と状態
├── references/    要件定義書の写し、seqdiag/(図の写し、機械生成)
├── generated/     db-schema.md(手で触らない、make gen-docs)
└── QUALITY_SCORE.md、SECURITY.md、RELIABILITY.md
scripts/           check-deps.sh(依存の向き)、lint-repo.sh、seqdiag/(PDF → markdown)
.claude/           権限・フック・スキル・エージェント・コマンド
.github/           CI(make check)、PR テンプレ、@claude 連携、PR の自動レビュー、週 1 の文書点検
```
