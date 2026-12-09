# セキュリティの約束

## 守ること
- 秘密情報(鍵・トークン・パスワード・個人情報)はコミットしない。`.env` は `.gitignore`、配るのは `.env.example`
- 外部からの入力は入口(`backend/src/entry/`)で検証し、`domain` の型に変換してから渡す
- 依存の追加は理由を計画に書く。知らないパッケージを AI の提案だけで入れない
- 生成されたコマンドをそのまま実行する前に、何をするか読む(特に `rm`, `curl | sh`, 権限変更)

## AI エージェントの権限
`.claude/settings.json` の許可リストは **便利のためで、守りの境界ではない**。

- `make` `npm` `cargo` `./gradlew` は確認なしで動く。エージェントは Makefile や `package.json` も編集できるので、
  書き換えてから実行すれば、どんなコマンドでも動かせる
- 禁止リストは先頭一致なので、書き方を変えればすり抜ける(例: `git push origin main --force`)
- `gh pr merge` は禁止している。マージは人がする

本当の守りは次の 3 つ。エージェントが何をしても、ここを越えなければ main と本番には届かない。
1. **main の保護**: PR 必須、`check` が通らないとマージできない(GitHub の Rules。非公開のリポジトリでは Pro が要る。
   GitHub Student Developer Pack で無料になる)
2. **CI**: PR ごとに `make check`(`.github/workflows/check.yml`)
3. **人のレビュー**: 自動レビュー(`claude-review.yml`)は指摘だけ。マージを決めるのは人

本番に触れる権限は CD のジョブ(`deploy.yml` の `deploy`)だけが持つ。検査のジョブには GCP の権限を渡さない。
GCP 側では、WIF の条件で「このリポジトリの main の deploy.yml」以外からは使えないようにする(`docs/references/deploy-cloud-run.md` §3)。

## 確認の手順(リリース前)
- [ ] 秘密情報の混入検査(`git log -p | grep -i -E 'key|token|secret'` などの簡易検査)
- [ ] 依存の既知脆弱性(`npm audit` / `pip-audit` / `cargo audit` のいずれか)
- [ ] 入力検証の経路を 1 本追う

## 事故が起きたら
1. 鍵をまず無効化(ローテーション)。履歴の削除は後
2. 影響範囲を `docs/exec-plans/active/` に書く
3. 再発防止を ADR に
