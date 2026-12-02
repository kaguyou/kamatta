# AGENTS.md — このリポジトリの目次

> どの AI ツール(Claude Code / Codex / Cursor / agy など)も最初にこのファイルを読む。
> 本文は書かない。**どこに何があるか**と**守るべき最小ルール**だけ。100 行以内に保つ。

## 1. このリポジトリは何か
- 目的: __PROJECT__ — (1 行で。何を、誰のために)
- 現在の段階: 設計中 / 開発中 / 運用中 のいずれか
- 全体像: [ARCHITECTURE.md](ARCHITECTURE.md)

## 2. 最初に読む順番
1. この AGENTS.md
2. [ARCHITECTURE.md](ARCHITECTURE.md) — 地図と依存の向き
3. [docs/design-docs/core-beliefs.md](docs/design-docs/core-beliefs.md) — 判断の基準
4. 触るサブフォルダの `AGENTS.md`(あれば)
5. 作業に関係する `docs/exec-plans/active/` の計画

## 3. 置き場所の地図
| 置き場所 | 中身 | 書き換えてよいか |
|---|---|---|
| `AGENTS.md` / `CLAUDE.md` | 目次と AI 向け指示 | 構造が変わったときのみ |
| `ARCHITECTURE.md` | 全体の地図・依存の向き | 境界が変わったときのみ |
| `docs/design-docs/` | 設計文書、信条、ADR | ADR は追記のみ(過去を書き換えない) |
| `docs/exec-plans/` | 実行計画(active / completed)、技術的負債 | 作業ごとに更新 |
| `docs/product-specs/` | 何を作るかの仕様(ユーザー視点) | 仕様変更時 |
| `docs/references/` | 外部ライブラリ・API の資料の写し | 追加のみ |
| `docs/generated/` | 自動生成物(DB スキーマ等) | **手で触らない**。生成コマンドを回す |
| `docs/QUALITY_SCORE.md` | 領域ごとの品質点数 | リリースごと |
| `docs/SECURITY.md` `docs/RELIABILITY.md` | 横断の約束 | 変更時にレビュー必須 |
| `.claude/` | 権限・フック・スキル・エージェント・コマンド | 手順を繰り返したら skill 化 |
| `src/` ほか | コード。各サブフォルダに `AGENTS.md` | 通常の作業 |

## 4. 作業の基本ループ
1. **計画を書く**: `docs/exec-plans/active/YYYY-MM-DD-<題名>.md`(テンプレは `docs/exec-plans/README.md`)
2. **実装する**: 計画の「完了条件」を満たすまで。範囲外は触らない
3. **確かめる**: テスト・lint・型検査を回す(コマンドは §6)
4. **記録する**: 判断は ADR、負債は `tech-debt-tracker.md`、計画は `completed/` へ移動
5. **目次を直す**: 構造が変わったら AGENTS.md / ARCHITECTURE.md を更新

## 5. 守ること(最小)
- `docs/generated/` は編集禁止。生成元を直して再生成する
- 設計判断は ADR に残す。チャットの中だけで決めない
- 既存の挙動を変える変更は、計画ファイルに理由を書いてから
- 秘密情報(鍵・トークン・個人情報)はコミットしない。`.env` はテンプレ(`.env.example`)のみ
- 依存の向きは [ARCHITECTURE.md](ARCHITECTURE.md) §依存の向き に従う。逆流させない
- 指示された範囲の外のコード(テストの期待値など)は触らない

## 6. コマンド(プロジェクトに合わせて書き換える)
```bash
make setup     # 初期セットアップ
make test      # テスト
make lint      # lint + 型検査
make gen-docs  # docs/generated/ を再生成
make run       # ローカル起動
```

## 7. 用語
| 用語 | 意味 |
|---|---|
| ADR | Architecture Decision Record。1 判断 1 ファイル |
| exec-plan | 1 作業単位の実行計画。完了条件つき |
| 負債 | 意図して後回しにしたもの。必ず tracker に書く |

## 8. 困ったら
- 判断に迷う → `docs/design-docs/core-beliefs.md`
- 仕様が不明 → `docs/product-specs/`。なければ **質問して止まる**
- ツールの使い方 → `.claude/skills/` と `docs/references/`
