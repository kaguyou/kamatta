# 自動生成物(generated)

**この README 以外は手で編集しない。** `.claude/settings.json` で db-schema.md と classdiag/ への Edit/Write を拒否している。
table-layout/ は、手で直すと `scripts/lint-repo.sh` が落とす。

| ファイル | 生成コマンド | 生成元 |
|---|---|---|
| db-schema.md | `make gen-docs` | マイグレーション / スキーマ定義 |
| table-layout/*.md | `make gen-docs`(ER 図と合っているかは `scripts/lint-repo.sh`、DB と合っているかは `scripts/test-migrations.sh` が見る) | `docs/design-docs/er-diagram.md`(分類・説明・初期値は `scripts/gen-table-layout.py`) |
| classdiag/*.svg | `make gen-classdiag`(gen-docs にも含まれる) | `docs/design-docs/classdiag/*.puml`(PlantUML) |

生成コマンドは `Makefile` の `gen-docs` に集約する。生成物が古いと AI が誤った前提で動くので、
スキーマや API を変えたら必ず再生成してコミットに含める。
