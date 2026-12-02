# 自動生成物(generated)

**このフォルダのファイルは手で編集しない。** `.claude/settings.json` で Edit/Write を拒否している。

| ファイル | 生成コマンド | 生成元 |
|---|---|---|
| db-schema.md | `make gen-docs` | マイグレーション / スキーマ定義 |

生成コマンドは `Makefile` の `gen-docs` に集約する。生成物が古いと AI が誤った前提で動くので、
スキーマや API を変えたら必ず再生成してコミットに含める。
