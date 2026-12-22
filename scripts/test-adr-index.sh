#!/usr/bin/env bash
# scripts/check-adr-index.sh のテスト。make lint-repo から呼ばれる。
# 一時フォルダに小さな ADR と索引を作り、通るべきものが通り、落ちるべきものが落ちるかを見る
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
write_index() {
  {
    printf '# 索引\n\n## ADR の一覧\n- 一覧は adr/ のフォルダ。表は make adr-list\n\n'
    printf '| 移し先 | 移した ADR |\n|---|---|\n| [通報](../product-specs/通報.md) | 0037 |\n'
    printf '%s\n' "$@"
  } > "$idx"
}

adr_file 0000 "提案 / 採用"  # テンプレートは見ない
adr_file 0001 "採用"
adr_file 0002 "却下(ADR-0001 で置き換え)"
write_index
expect "そろっている(表は無い。product-specs の移し先の表は ADR の表ではない)" pass

adr_file 0002 "提案"
expect "状態が提案" fail "「提案」は使わない"
adr_file 0002 "却下(ADR-0001 で置き換え)"

printf '# ADR-0003: 番号違い\n\n- 状態: 採用\n- 日付: 2026-12-17\n' > "$adr/0002-テスト.md"
expect "1 行目の番号がファイル名と違う" fail "1 行目が「# ADR-0002: 題名」になっていない"
adr_file 0002 "却下(ADR-0001 で置き換え)"

printf '# ADR-0002: テスト\n\n- 状態: 採用\n' > "$adr/0002-テスト.md"
expect "日付の行が無い" fail "「- 日付: YYYY-MM-DD」の行が無い"
adr_file 0002 "却下(ADR-0001 で置き換え)"

printf '# ADR-0002: 別の題\n\n- 状態: 採用\n- 日付: 2026-12-18\n' > "$adr/0002-別の題.md"
expect "同じ番号が 2 つ" fail "ADR-0002 のファイルが 2 つある"
rm -f "$adr/0002-別の題.md"
expect "番号の重なりを直した" pass

write_index '| 番号 | 題名 | 状態 | 日付 |' '|---|---|---|---|' '| 0002 | [テスト](adr/0002-テスト.md) | 却下 | 2026-12-17 |'
expect "手書きの表を戻した" fail "ADR の表の行がある"

[ "$status" -eq 0 ] && echo "[test-adr-index] check-adr-index.sh: ${count} 件とも期待どおり"
exit "$status"
