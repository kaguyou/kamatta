#!/usr/bin/env bash
# ADR の状態の行と、docs/design-docs/index.md の ADR 一覧が食い違っていないかを見る(ADR-0054)。make lint-repo から呼ばれる。
#   1. 状態の行が「採用」「置き換え」「却下」「product-specs に移した」のどれかで始まる
#      (「提案」は使わない。ADR は採用で書いて PR に出し、人がマージしたら決まり)
#   2. ADR 1 本につき一覧に 1 行あり、リンク先がそのファイルで、状態の書き出しがファイルと同じ
#   3. 一覧の行にはファイルがあり、一覧は番号の大きい順(新しいものが上)
# ADR の状態と一覧への指摘が、12-09〜12-17 の PR 12 本でくり返したので機械化した(AGENTS.md §9 の運用。ADR-0056)。
# テストは scripts/test-adr-index.sh
set -u
cd "$(dirname "$0")/.." || exit 1
adr_dir=docs/design-docs/adr
index=docs/design-docs/index.md
status=0
fail() { echo "[adr-index] $*" >&2; status=1; }

kinds='採用|置き換え|却下|product-specs に移した'
# 状態の書き出し(上の 4 つのどれか)。どれでもなければ空
kind_of() { printf '%s\n' "$1" | grep -oE "^(${kinds})" | head -n 1; }
# 表の 1 行から n 列目の中身を、前後の空白を落として取り出す
col() { printf '%s\n' "$1" | awk -F'|' -v n="$2" '{ v = $(n + 1); gsub(/^[ \t]+|[ \t]+$/, "", v); print v }'; }

# 一覧の表(「## ADR 一覧」から次の「## 」まで)のうち、番号で始まる行
rows=$(awk '/^## ADR 一覧/ { s = 1; next } s && /^## / { exit } s && /^[|] [0-9][0-9][0-9][0-9] [|]/' "$index")
if [ -z "$rows" ]; then
  fail "$index に「## ADR 一覧」の表が無い"
  exit 1
fi

# ADR のファイル → 状態の行と一覧
for f in "$adr_dir"/[0-9][0-9][0-9][0-9]-*.md; do
  [ -f "$f" ] || continue
  name=${f##*/}
  n=${name%%-*}
  [ "$n" = "0000" ] && continue  # テンプレート
  st=$(sed -n 's/^- 状態:[[:space:]]*//p' "$f" | head -n 1)
  k=$(kind_of "$st")
  [ -n "$k" ] || fail "$f: 状態の行が「採用」「置き換え」「却下」「product-specs に移した」のどれでも始まっていない(今: ${st:-行が無い})。「提案」は使わない。採用で書き、人がマージしたら決まり(ADR-0054)"
  r=$(printf '%s\n' "$rows" | grep -E "^[|] ${n} [|]" || true)
  c=$(printf '%s' "$r" | grep -c '^' || true)
  if [ "$c" -ne 1 ]; then
    fail "$index: ADR-${n} の行が ${c} 行ある。1 行にする(新しいものは表の上に足す)"
    continue
  fi
  case "$(col "$r" 2)" in
    *"](adr/${name})"*) ;;
    *) fail "$index: ADR-${n} の行のリンク先が adr/${name} になっていない" ;;
  esac
  ist=$(col "$r" 3)
  if [ -n "$k" ] && [ "$(kind_of "$ist")" != "$k" ]; then
    fail "$index: ADR-${n} の状態「${ist}」が、ファイルの状態「${st}」と書き出しで食い違っている"
  fi
done

# 一覧の行 → ファイルがあるか、新しい順か
prev=""
while IFS= read -r line; do
  n=$(col "$line" 1)
  set -- "$adr_dir/${n}"-*.md
  [ -f "$1" ] || fail "$index: ADR-${n} の行があるが、$adr_dir/${n}-*.md が無い"
  if [ -n "$prev" ] && [ "$((10#$n))" -ge "$((10#$prev))" ]; then
    fail "$index: ADR 一覧が新しい順(番号の大きい順)になっていない。ADR-${prev} の下に ADR-${n} がある"
  fi
  prev=$n
done <<EOF
$rows
EOF

[ "$status" -eq 0 ] && echo "[adr-index] ADR の状態と一覧: 食い違いなし"
exit "$status"
