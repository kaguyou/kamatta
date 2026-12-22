#!/usr/bin/env bash
# ADR のファイルの頭(題名・状態・日付)が、一覧として読める形になっているかを見る(ADR-0054・ADR-0120)。make lint-repo から呼ばれる。
# ADR の一覧は docs/design-docs/adr/ のフォルダそのもので、表は make adr-list(scripts/adr-list.sh)がファイルから作る。
#   1. 状態の行が「採用」「置き換え」「却下」「product-specs に移した」のどれかで始まる
#      (「提案」は使わない。ADR は採用で書いて PR に出し、人がマージしたら決まり)
#   2. 1 行目が「# ADR-<ファイル名の番号>: 題名」
#   3. 「- 日付: YYYY-MM-DD」の行がある
#   4. 同じ番号のファイルが 2 つない(別々の PR が同じ番号を取ったとき)
#   5. docs/design-docs/index.md に手書きの ADR の表(「| 0001 |」のような行)を戻していない
# ADR の状態と一覧への指摘が、12-09〜12-17 の PR 12 本でくり返したので機械化した(AGENTS.md §9 の運用。ADR-0056)。
# 手書きの表との突き合わせと並び順の検査は、表をやめたので外した(ADR-0120)。
# テストは scripts/test-adr-index.sh
set -u
cd "$(dirname "$0")/.." || exit 1
adr_dir=docs/design-docs/adr
index=docs/design-docs/index.md
status=0
fail() { echo "[adr-index] $*" >&2; status=1; }

kinds='採用|置き換え|却下|product-specs に移した'

for f in "$adr_dir"/[0-9][0-9][0-9][0-9]-*.md; do
  [ -f "$f" ] || continue
  name=${f##*/}
  n=${name%%-*}
  [ "$n" = "0000" ] && continue  # テンプレート
  st=$(sed -n 's/^- 状態:[[:space:]]*//p' "$f" | head -n 1)
  printf '%s\n' "$st" | grep -qE "^(${kinds})" \
    || fail "$f: 状態の行が「採用」「置き換え」「却下」「product-specs に移した」のどれでも始まっていない(今: ${st:-行が無い})。「提案」は使わない。採用で書き、人がマージしたら決まり(ADR-0054)"
  head -n 1 "$f" | grep -qE "^# ADR-${n}: [^[:space:]]" \
    || fail "$f: 1 行目が「# ADR-${n}: 題名」になっていない(make adr-list が題名をここから読む)"
  grep -qE '^- 日付:[[:space:]]*[0-9]{4}-[0-9]{2}-[0-9]{2}' "$f" \
    || fail "$f: 「- 日付: YYYY-MM-DD」の行が無い(make adr-list が日付をここから読む)"
done

# 同じ番号のファイル
dups=$(for f in "$adr_dir"/[0-9][0-9][0-9][0-9]-*.md; do [ -f "$f" ] && n=${f##*/} && echo "${n%%-*}"; done | sort | uniq -d)
for n in $dups; do
  fail "ADR-${n} のファイルが 2 つある。後から足した方を次の空いた番号にする: $(printf '%s ' "$adr_dir/${n}"-*.md)"
done

# 手書きの表を戻していないか(一覧はフォルダと make adr-list。表に行を足すと PR どうしが競合する)
if [ -f "$index" ] && grep -qE '^[|][[:space:]]*[0-9]{4}[[:space:]]*[|]' "$index"; then
  fail "$index に ADR の表の行がある。一覧は $adr_dir/ のフォルダで、表は make adr-list で出す。行を足さない(ADR-0120)"
fi

[ "$status" -eq 0 ] && echo "[adr-index] ADR の題名・状態・日付: 一覧として読める"
exit "$status"
