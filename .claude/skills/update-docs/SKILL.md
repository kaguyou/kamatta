---
name: update-docs
description: 実装が終わったあとに AGENTS.md / ARCHITECTURE.md / ADR / exec-plans / generated を点検して更新する手順。「文書を更新」「ドキュメント直して」「出荷後の記録」で起動。
---

# 文書更新の手順

実装が一区切りついたら、次を上から順に確かめる。該当なしなら飛ばす。

1. **計画**: `docs/exec-plans/active/` の該当ファイルに「振り返り」を書き、`completed/` へ `git mv`
2. **残したこと**: 計画の「残したこと」を Issue に書き、番号を計画と PR の説明に書く。決めていないことは【検討】の Issue、図の直し待ちは Issue「図とレイアウトの直し待ち」に足す(ADR-0055)
3. **判断**: 新しい技術・設計判断があれば `docs/design-docs/adr/` に追加する(`index.md` は直さない。一覧は `make adr-list`: ADR-0120)。画面・機能の仕様が決まった・変わったときは `docs/product-specs/` の該当ファイルを書き換える(ADR にしない。ADR-0038)
4. **地図**: フォルダや依存の向きが変わったら `ARCHITECTURE.md` §3 の表を更新
5. **目次**: 置き場所やコマンドが変わったら `AGENTS.md` §3・§6 と `README.md` の「構成」を更新。AGENTS.md は 100 行を超えたら削る(食い違いは `make lint-repo` が落とす)
6. **生成物**: スキーマ・API が変わったら `make gen-docs` を回す(手編集しない)
7. **サブフォルダ**: 触った `backend/` `android/` `admin-web/` 配下の `AGENTS.md` の記述が古くなっていないか見る
8. **点数**: リリースなら `docs/QUALITY_SCORE.md` を更新
9. **失敗**: PR の自動レビューが【失敗ログ】と付けた指摘と、人に言われたミスを記録する。同じ型の行が `AGENTS.md` §9(か backend / android の「過去の失敗」)にあれば、行は直さず `docs/failure-log/<ID>/<YYYY-MM-DD>-<PR か名前>.md` を新しく作る。無ければ新しい ID で行とフォルダを足す。記録が 2 つになったら lint・テスト・`scripts/` の検査にする(ADR-0056・ADR-0120。書き方は `docs/failure-log/README.md`)

最後に `git status` で、コードの変更に文書の変更が伴っているか確認する。
