#!/usr/bin/env bash
# scripts/check-adr-index.sh のテスト。make lint-repo から呼ばれる。
# 一時フォルダに小さな ADR と一覧を作り、通るべきものが通り、落ちるべきものが落ちるかを見る
set -u
cd "$(dirname "$0")/.." || exit 1
work=$(mktemp -d) || exit 1
[ -n "$work" ] || exit 1  # 空のまま進むと、下の片づけが / の直下を指す
adr="$work/docs/design-docs/adr"
idx="$work/docs/design-docs/index.md"
# 作ったものだけを消す(フォルダごとの強制削除はしない)
trap 'rm -f "${adr:?}"/*.md "${idx:?}" "${work:?}/scripts/check-adr-index.sh"; rmdir "$adr" "$work/docs/design-docs" "$work/docs" "$work/scripts" "$work"' EXIT
mkdir -p "$adr" "$work/scripts"
cp scripts/check-adr-index.sh "$work/scripts/"

status=0
count=0
# $1 = 場面の名前、$2 = 期待(pass / fail)、$3 = 落ちるときに出るはずの文言
# (文言まで見ないと、別の検査で落ちただけでも通ってしまい、狙いの検査が壊れても気づかない)
expect() {
  count=$((count + 1))
  out=$("$work/scripts/check-adr-index.sh" 2>&1); rc=$?
  if [ "$2" = pass ] && [ "$rc" -ne 0 ]; then
    echo "[test-adr-index] $1: 通るはずが落ちた: $out" >&2; status=1
  elif [ "$2" = fail ] && [ "$rc" -eq 0 ]; then
    echo "[test-adr-index] $1: 落ちるはずが通った" >&2; status=1
  elif [ "$2" = fail ]; then
    case "$out" in
      *"$3"*) ;;
      *) echo "[test-adr-index] $1: 落ちたが「$3」が出ていない(別の理由で落ちた): $out" >&2; status=1 ;;
    esac
  fi
}
adr_file() { printf '# ADR-%s: テスト\n\n- 状態: %s\n- 日付: 2026-12-17\n' "$1" "$2" > "$adr/$1-テスト.md"; }
row() { printf '| %s | [テスト](adr/%s-テスト.md) | %s | 2026-12-17 |' "$1" "$1" "$2"; }
write_index() {
  {
    printf '# 索引\n\n## ADR 一覧\n| 番号 | 題名 | 状態 | 日付 |\n|---|---|---|---|\n'
    printf '%s\n' "$@"
    printf '\n## 書くときのルール\n- なし\n'
  } > "$idx"
}

adr_file 0000 "提案 / 採用"  # テンプレートは見ない
adr_file 0001 "採用"
adr_file 0002 "却下(ADR-0001 で置き換え)"
write_index "$(row 0002 '却下')" "$(row 0001 '採用')"
expect "そろっている" pass

adr_file 0002 "提案"
expect "状態が提案" fail "「提案」は使わない"
adr_file 0002 "却下(ADR-0001 で置き換え)"

write_index "$(row 0002 '却下')"
expect "一覧に無い ADR" fail "ADR-0001 の行が 0 行ある"

write_index "$(row 0001 '採用')" "$(row 0002 '却下')"
expect "古い順に並んでいる" fail "新しい順(番号の大きい順)になっていない"

write_index "$(row 0002 '採用')" "$(row 0001 '採用')"
expect "状態の食い違い" fail "書き出しで食い違っている"

write_index "$(row 0003 '採用')" "$(row 0002 '却下')" "$(row 0001 '採用')"
expect "ファイルの無い行" fail "ADR-0003 の行があるが"

write_index "$(row 0002 '却下')" "$(row 0001 '採用')" "$(row 0001 '採用')"
expect "同じ ADR が 2 行" fail "ADR-0001 の行が 2 行ある"

[ "$status" -eq 0 ] && echo "[test-adr-index] check-adr-index.sh: ${count} 件とも期待どおり"
exit "$status"
