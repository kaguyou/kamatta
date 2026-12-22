@AGENTS.md

# Claude Code 専用の指示

AGENTS.md がすべてのツール共通の目次。ここには **Claude Code にだけ** 関係することを書く。

## 権限とフック
- `.claude/settings.json` に権限がある。`docs/generated/` の生成物(db-schema.md、classdiag/)への Edit/Write は deny 済み(README.md だけ手で直せる)。
  拒否されたら回避せず、生成コマンド(`make gen-docs`)を回す
- 編集後フックが lint/format を自動で回す。問題があれば差し戻されるので、出力を読んで直す
- 停止時フックが、変わった部分の検査(文書だけなら `make lint-repo`、コードならそのサブプロジェクトの lint と test)を回す。
  落ちていれば差し戻される(1 セッション最大 3 回)。全体の `make check` は PR の CI が回す(ADR-0041)。
  フックを止めたり、検査を弱めたりして通さない
- PR のマージは禁止(`gh pr merge` は deny)。PR を作ったら、マージは人に任せる

## スキル・エージェント・コマンド
| 種類 | 場所 | 使うとき |
|---|---|---|
| スキル | `.claude/skills/*/SKILL.md` | 3 回以上繰り返した手順。新しい手順も skill 化を提案する |
| エージェント | `.claude/agents/*.md` | `code-simplifier`(実装後の整理)、`verify-app`(起動して確かめる) |
| コマンド | `.claude/commands/*.md` | `/plan` `/adr` `/verify` など |

## 作業の進め方
- 大きめの変更は **計画ファイルを先に書いて** から実装(AGENTS.md §4)
- 実装が終わったら `verify-app` → `code-simplifier` の順で回す
- 技術・設計の判断は ADR に、画面・機能の仕様の決定は `docs/product-specs/` の「今の仕様」に書き換える(仕様のためだけの ADR は作らない。ADR-0038)。「後でやる」「まだ決めていない」は Issue に(ADR-0055)。チャットの中だけで決めない
- 一度に触るのは 1 計画分。別件を見つけたら Issue に書いて戻る
- PR の自動レビューが【失敗ログ】と付けた指摘と、人に言われたミスは、直すときに記録する。同じ型の行が AGENTS.md §9 にあれば、行は直さず
  `docs/failure-log/<ID>/<YYYY-MM-DD>-<PR か名前>.md` を新しく作る。無ければ新しい ID で §9 に 1 行とフォルダを足す。
  記録が 2 つになったら、その PR で lint・テスト・`scripts/` の検査にする(ADR-0056・ADR-0120。書き方は docs/failure-log/README.md)

## 書き方
- コミットメッセージ・ドキュメント・コメントは日本語。識別子は英語
- 要約や報告は結論から。手順の逐次報告は不要

## 禁止
- `docs/generated/` の手編集、`.env` のコミット、ADR の過去改変(本文は書き換えない。状態の行は、置き換え・却下・product-specs へ移したときだけ書き換えてよい)
- 指示された範囲の外のコード(テストの期待値など)に触ること
