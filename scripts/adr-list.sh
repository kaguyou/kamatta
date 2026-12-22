#!/usr/bin/env bash
# ADR の一覧を表で出す(make adr-list)。番号・題名・状態・日付を、docs/design-docs/adr/ の各ファイルから読む(ADR-0120)。
# 一覧はフォルダそのものなので、手書きの表は置かない(どの PR も表の同じ所に行を足して競合したため)。新しいものが上
set -u
cd "$(dirname "$0")/.." || exit 1
adr_dir=docs/design-docs/adr

# 表の中の「|」を崩さないようにする
cell() { printf '%s' "$1" | sed 's/|/\\|/g'; }

echo '| 番号 | 題名 | 状態 | 日付 |'
echo '|---|---|---|---|'
while IFS= read -r f; do
  [ -f "$f" ] || continue
  name=${f##*/}
  n=${name%%-*}
  [ "$n" = "0000" ] && continue  # テンプレート
  title=$(sed -n "1s/^# ADR-${n}:[[:space:]]*//p" "$f")
  st=$(sed -n 's/^- 状態:[[:space:]]*//p' "$f" | head -n 1)
  date=$(sed -n 's/^- 日付:[[:space:]]*//p' "$f" | head -n 1)
  printf '| %s | [%s](adr/%s) | %s | %s |\n' "$n" "$(cell "$title")" "$name" "$(cell "$st")" "$date"
done < <(printf '%s\n' "$adr_dir"/[0-9][0-9][0-9][0-9]-*.md | sort -r)
