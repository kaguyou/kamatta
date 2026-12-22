#!/usr/bin/env bash
# scripts/check-failure-log.sh のテスト。make lint-repo から呼ばれる。
# 一時フォルダに小さな AGENTS.md(3 か所)と docs/failure-log/ を作り、通るべきものが通り、落ちるべきものが落ちるかを見る
set -u
cd "$(dirname "$0")/.." || exit 1
work=$(mktemp -d) || exit 1
[ -n "$work" ] || exit 1  # 空のまま進むと、下の片づけが / の直下を指す
log="$work/docs/failure-log"
# 場面で作るフォルダ(片づけに使う)
dirs=(F01 F02 B01 A01)
# 作ったものだけを消す(フォルダごとの強制削除はしない)
# shellcheck disable=SC2329  # trap から呼ぶ
cleanup() {
  for d in "${dirs[@]}"; do
    rm -f "${log:?}/$d"/*.md
    rmdir "$log/$d" 2>/dev/null
  done
  rm -f "${work:?}/AGENTS.md" "${work:?}/backend/AGENTS.md" "${work:?}/android/AGENTS.md" "${work:?}/scripts/check-failure-log.sh"
  rmdir "$log" "$work/docs" "$work/backend" "$work/android" "$work/scripts" "$work"
}
trap cleanup EXIT
mkdir -p "$log" "$work/backend" "$work/android" "$work/scripts"
cp scripts/check-failure-log.sh "$work/scripts/"

status=0
count=0
# $1 = 場面の名前、$2 = 期待(pass / fail)、$3 = 落ちるときに出るはずの文言
# (文言まで見ないと、別の検査で落ちただけでも通ってしまい、狙いの検査が壊れても気づかない)
expect() {
  count=$((count + 1))
  out=$("$work/scripts/check-failure-log.sh" 2>&1); rc=$?
  if [ "$2" = pass ] && [ "$rc" -ne 0 ]; then
    echo "[test-failure-log] $1: 通るはずが落ちた: $out" >&2; status=1
  elif [ "$2" = fail ] && [ "$rc" -eq 0 ]; then
    echo "[test-failure-log] $1: 落ちるはずが通った" >&2; status=1
  elif [ "$2" = fail ]; then
    case "$out" in
      *"$3"*) ;;
      *) echo "[test-failure-log] $1: 落ちたが「$3」が出ていない(別の理由で落ちた): $out" >&2; status=1 ;;
    esac
  fi
}
# 引数の行を、AGENTS.md §9 の箇条として書く(頭の「書き方」の箇条は空行の前なので、検査は見ない)
top() {
  {
    printf '# 目次\n\n## 9. 過去の失敗\n- 書き方: 「ID 何をしてしまった → 代わりにどうする」(2026-12-22 から)\n\n'
    printf '%s\n' "$@"
  } > "$work/AGENTS.md"
}
sub() {  # $1 = ファイル、残り = 「過去の失敗」の行
  local f=$1; shift
  { printf '# 目次\n\n## 過去の失敗\n'; printf '%s\n' "$@"; } > "$f"
}
rec() { mkdir -p "$log/$1"; printf '# %s のこれまで\n\n- 2026-12-17 #1\n' "$1" > "$log/$1/$2"; }

top '- F01 古い名前が残った → git grep する'
sub "$work/backend/AGENTS.md" '- B01 pkill -f で自分のシェルも落ちた → pkill -x'
sub "$work/android/AGENTS.md" '- A01 日時を切り出した → JstDate を通す'
rec F01 これまで.md
rec B01 2026-12-22-pr180.md
rec A01 2026-12-22-S4.md
expect "そろっている" pass

top '- F01 古い名前が残った(2026-12-21 #176)→ git grep する'
expect "行に日付" fail "F01 の行に日付がある"

top '- F01 古い名前が残った → git grep する' '- 名前の無い型 → 直す'
expect "ID の無い行" fail "ID の無い行がある"

top '- F01 古い名前が残った → git grep する' '- B02 別の置き場所の頭の文字 → 直す'
expect "頭の文字が違う" fail "B02 は頭の文字が違う"

top '- F01 古い名前が残った → git grep する' '- F01 同じ番号を取った → 直す'
expect "同じ ID が 2 行" fail "同じ ID の行が 2 つある"

top '- F01 古い名前が残った → git grep する' '- F02 新しい型 → 直す'
expect "フォルダの無い ID" fail "F02 の行があるが"

mkdir -p "$log/F02"; printf 'x\n' > "$log/F02/memo.md"
expect "ファイル名の形が違う" fail "ファイル名は <YYYY-MM-DD>-<PR か名前>.md にする"
rm -f "$log/F02/memo.md"
rec F02 2026-12-23-pr181.md
expect "新しい型を行とフォルダで足した" pass

top '- F01 古い名前が残った → git grep する'
expect "行の無いフォルダ" fail "F02 の行がどの「過去の失敗」にも無い"

printf 'scripts/check-x.sh にした(#182)\n' > "$log/F02/機械にした.md"
expect "機械にして行を消した" pass

top '- F01 古い名前が残った → git grep する' '- F02 新しい型 → 直す'
expect "機械にしたのに行が残っている" fail "機械にした.md があるのに、F02 の行が残っている"

[ "$status" -eq 0 ] && echo "[test-failure-log] check-failure-log.sh: ${count} 件とも期待どおり"
exit "$status"
