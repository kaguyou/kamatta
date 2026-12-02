#!/usr/bin/env bash
# 使い方: ~/templates/agent-repo/apply.sh <対象ディレクトリ> [プロジェクト名]
# テンプレを対象にコピーする。既にあるファイルは上書きしない(.bak も作らない)。
set -eu
src=$(cd "$(dirname "$0")" && pwd)
dst=${1:?対象ディレクトリを指定}
name=${2:-$(basename "$(cd "$dst" && pwd)")}
today=$(date +%F)
mkdir -p "$dst"
skipped=(); copied=()
while IFS= read -r -d '' f; do
  rel=${f#"$src"/}
  [ "$rel" = "apply.sh" ] && continue
  if [ -e "$dst/$rel" ]; then skipped+=("$rel"); continue; fi
  mkdir -p "$dst/$(dirname "$rel")"
  sed -e "s/__PROJECT__/$name/g" -e "s/__DATE__/$today/g" "$f" > "$dst/$rel"
  [ -x "$f" ] && chmod +x "$dst/$rel"
  copied+=("$rel")
done < <(find "$src" -type f -print0)
echo "コピー: ${#copied[@]} 件 / 既存のため飛ばし: ${#skipped[@]} 件"
for s in "${skipped[@]:-}"; do [ -n "$s" ] && echo "  飛ばし: $s"; done
echo "次: $dst/AGENTS.md の §1 と §6、ARCHITECTURE.md のフォルダ名を実物に合わせる"
