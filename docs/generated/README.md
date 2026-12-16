# 自動生成物(generated)

**この README 以外は手で編集しない。** `.claude/settings.json` で生成物への Edit/Write を拒否している。

| ファイル | 生成コマンド | 生成元 |
|---|---|---|
| db-schema.md | `make gen-docs` | マイグレーション / スキーマ定義 |
| classdiag/*.svg | `make gen-classdiag`(gen-docs にも含まれる) | `docs/design-docs/classdiag/*.puml`(PlantUML) |
| erdiag/er-diagram.svg(試し) | puml の先頭に書いたコマンド(`make gen-docs` には入れていない) | `docs/design-docs/erdiag/er-diagram.puml`(PlantUML) |

生成コマンドは `Makefile` の `gen-docs` に集約する。生成物が古いと AI が誤った前提で動くので、
スキーマや API を変えたら必ず再生成してコミットに含める。
