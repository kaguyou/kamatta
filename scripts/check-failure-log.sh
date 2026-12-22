#!/usr/bin/env bash
# 「過去の失敗」の行の ID と、起きた記録のフォルダ docs/failure-log/<ID>/ が合っているかを見る(ADR-0120)。make lint-repo から呼ばれる。
# 行は型と直し方だけを持ち、起きた記録は ID ごとのフォルダに 1 回 1 ファイルで足す(行に日付と PR を足すと、どの PR も同じ行を書き換えて競合した)。
#   1. 行の ID の頭の文字が置き場所と合う(AGENTS.md §9 = F、backend/AGENTS.md = B、android/AGENTS.md = A)。同じ ID が 2 行ない
#   2. 行に日付(YYYY-MM-DD)が無い(起きた記録はフォルダに書く)
#   3. 行の ID ごとにフォルダがあり、記録(これまで.md か日付のファイル)が 1 つ以上ある
#   4. フォルダごとに、行の ID があるか、機械にした.md がある(両方あれば、機械にしたのに行が残っている)
#   5. フォルダの中のファイル名は これまで.md・機械にした.md・YYYY-MM-DD-<PR か名前>.md のどれか
# 見るのは各節の最後の箇条のかたまり(AGENTS.md §9 の頭にある「書き方」などの箇条は、空行の前なので見ない)。
# テストは scripts/test-failure-log.sh
set -u
cd "$(dirname "$0")/.." || exit 1
log=docs/failure-log
status=0
fail() { echo "[failure-log] $*" >&2; status=1; }

# $1 = ファイル、$2 = 節の見出し(行頭からの正規表現)。節の中で最後の箇条のかたまりを出す
entries() {
  [ -f "$1" ] || return 0
  awk -v h="$2" '
    $0 ~ h { s = 1; next }
    s && /^## / { exit }
    s && /^- / { if (!inb) { n = 0; inb = 1 } b[++n] = $0; next }
    s { inb = 0 }
    END { for (i = 1; i <= n; i++) print b[i] }
  ' "$1"
}

ids=()
check_place() {  # $1 = ファイル、$2 = 見出し、$3 = 頭の文字
  while IFS= read -r line; do
    id=$(printf '%s\n' "$line" | sed -nE 's/^- ([A-Z][0-9]{2,}) .*/\1/p')
    if [ -z "$id" ]; then
      fail "$1: ID の無い行がある。「- ${3}NN 何をしてしまった → 代わりにどうする」の形にする($log/README.md): ${line:0:60}"
      continue
    fi
    [ "${id:0:1}" = "$3" ] || fail "$1: $id は頭の文字が違う。この置き場所の ID は ${3} で始める($log/README.md)"
    if printf '%s\n' "$line" | grep -qE '[0-9]{4}-[0-9]{2}-[0-9]{2}'; then
      fail "$1: $id の行に日付がある。起きた記録は行に足さず、$log/$id/<YYYY-MM-DD>-<PR か名前>.md を新しく作る"
    fi
    ids+=("$id")
  done < <(entries "$1" "$2")
}
check_place AGENTS.md '^## 9[.]' F
check_place backend/AGENTS.md '^## 過去の失敗' B
check_place android/AGENTS.md '^## 過去の失敗' A

# 同じ ID が 2 行(別々の PR が同じ番号を取ったとき)
dups=$(printf '%s\n' "${ids[@]}" | sort | uniq -d)
[ -z "$dups" ] || fail "同じ ID の行が 2 つある: $(echo "$dups" | tr '\n' ' ')。後から足した方を次の番号にし、フォルダも合わせる"

in_ids() { local x; for x in "${ids[@]}"; do [ "$x" = "$1" ] && return 0; done; return 1; }

# 行 → フォルダ
for id in "${ids[@]}"; do
  d="$log/$id"
  if [ ! -d "$d" ]; then
    fail "$id の行があるが、$d/ が無い。1 回目の記録を $d/<YYYY-MM-DD>-<PR か名前>.md に置く"
    continue
  fi
  set -- "$d"/これまで.md "$d"/[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]-*.md
  n=0; for f in "$@"; do [ -f "$f" ] && n=$((n + 1)); done
  [ "$n" -gt 0 ] || fail "$d/ に記録(これまで.md か <YYYY-MM-DD>-<PR か名前>.md)が無い"
done

# フォルダ → 行・ファイル名
for d in "$log"/*/; do
  [ -d "$d" ] || continue
  d=${d%/}; id=${d##*/}
  if in_ids "$id"; then
    [ ! -f "$d/機械にした.md" ] || fail "$d/機械にした.md があるのに、$id の行が残っている。機械にしたら行を消す"
  else
    [ -f "$d/機械にした.md" ] || fail "$d/ があるが、$id の行がどの「過去の失敗」にも無い。行を消したなら $d/機械にした.md を置く"
  fi
  for f in "$d"/* "$d"/.[!.]*; do
    [ -e "$f" ] || continue
    name=${f##*/}
    case "$name" in
      これまで.md | 機械にした.md) ;;
      *) [[ "$name" =~ ^[0-9]{4}-[0-9]{2}-[0-9]{2}-[^/]+\.md$ ]] \
           || fail "$f: ファイル名は <YYYY-MM-DD>-<PR か名前>.md にする(例 2026-12-23-pr180.md)" ;;
    esac
  done
done

[ "$status" -eq 0 ] && echo "[failure-log] 過去の失敗の ID ${#ids[@]} 件と $log/: 食い違いなし"
exit "$status"
