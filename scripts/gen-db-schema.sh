#!/usr/bin/env bash
# docs/generated/db-schema.md の中身を標準出力に書く(マイグレーションをそのまま写す)。
# make gen-docs がファイルに書き、make lint-repo が今のファイルと比べて古くないかを見る。
set -u
cd "$(dirname "$0")/.." || exit 1
export LC_ALL=C  # マイグレーションの並び順を環境によらず同じにする

echo "<!-- 自動生成。手で編集しない。再生成: make gen-docs -->"
echo "# DB スキーマ"
echo
if ls backend/migrations/*.sql >/dev/null 2>&1; then
  for f in backend/migrations/*.sql; do
    echo "## $(basename "$f")"
    echo
    echo '```sql'
    cat "$f"
    echo '```'
    echo
  done
else
  echo "まだマイグレーションがない(backend/migrations/*.sql を置くとここに写される)"
fi
