# agent-repo-template

AI エージェント(Claude Code / Codex / Cursor など)と一緒に開発するリポジトリの文書・設定の雛形。
AGENTS.md を目次にして、設計判断(ADR)・実行計画・技術的負債・自動生成物を決まった場所に置く。

## 使い方

```bash
git clone https://github.com/kaguyou/agent-repo-template ~/templates/agent-repo
~/templates/agent-repo/apply.sh <対象ディレクトリ> [プロジェクト名]
```

既にあるファイルは上書きしない。展開後に `AGENTS.md` の §1・§6 と `ARCHITECTURE.md` のフォルダ名を実物に合わせる。

## 構成

```
AGENTS.md          目次(どのツールも読む、100 行以内)
CLAUDE.md          @AGENTS.md + Claude 専用の指示
ARCHITECTURE.md    全体の地図と依存の向き
docs/
├── design-docs/   index.md、core-beliefs.md、adr/
├── exec-plans/    active/、completed/、tech-debt-tracker.md
├── product-specs/
├── references/    外部ライブラリの資料の写し
├── generated/     自動生成物(手で触らない、settings.json で deny)
├── QUALITY_SCORE.md
└── SECURITY.md、RELIABILITY.md
.claude/
├── settings.json  権限(生成物は deny)とフック
├── hooks/         編集後の整形、停止時の記録漏れ通知
├── skills/        update-docs
├── agents/        code-simplifier、verify-app
└── commands/      /plan /adr /verify
src/example/       サブフォルダ用 AGENTS.md / CLAUDE.md の見本
```
