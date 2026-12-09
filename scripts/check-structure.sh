#!/usr/bin/env bash
# README.md「構成」と AGENTS.md §3 が、実際のフォルダ構成と合っているかを見る。make lint-repo から呼ばれる。
# 置き場所を足しても README を直し忘れる失敗が 2 回起きたので機械化した(AGENTS.md §9 の運用)。
#   1. トップレベルのフォルダとファイル(git で管理しているもの)が、README「構成」の行頭に書いてある
#   2. README「構成」の行頭に書いたものが、実際にある
#   3. docs/ と scripts/ の直下にあるものが、README「構成」に書いてある
#   4. トップレベルのフォルダと docs/ の直下のフォルダが、AGENTS.md §3 に書いてある
set -u
cd "$(dirname "$0")/.." || exit 1
status=0
fail() { echo "[structure] $*" >&2; status=1; }

# README「構成」のコードブロック(## 構成 の次の ``` から閉じる ``` まで)
tree=$(awk '/^## 構成/{s=1; next} s && /^```/{ if (in_b) exit; in_b=1; next } in_b' README.md)
[ -n "$tree" ] || { fail "README.md に「## 構成」のコードブロックが無い"; exit 1; }
# AGENTS.md §3(## 3. から次の ## まで)
sec3=$(awk '/^## 3\./{s=1; next} s && /^## /{exit} s' AGENTS.md)
[ -n "$sec3" ] || { fail "AGENTS.md に §3 が無い"; exit 1; }

# 構成に書かなくてよいもの(README 自身と、git の設定ファイル)
skip_top='^(README\.md|\.gitignore|\.gitattributes|LICENSE)$'

# まだ git add していない新しいファイルも見る(停止時フックは普通 add の前に動く)。.gitignore されたものは見ない
tracked=$(git -c core.quotePath=false ls-files --cached --others --exclude-standard)
top_dirs=$(printf '%s\n' "$tracked" | grep / | cut -d/ -f1 | sort -u)
top_files=$(printf '%s\n' "$tracked" | grep -v / | sort -u)

# 1. 実物 → README
for d in $top_dirs; do
  printf '%s\n' "$tree" | grep -qE "^${d//./\\.}/" \
    || fail "トップレベルの $d/ が README.md「構成」に無い。行頭に「$d/  説明」を足す"
done
for f in $top_files; do
  [[ $f =~ $skip_top ]] && continue
  printf '%s\n' "$tree" | grep -qE "^${f//./\\.}([[:space:]]|$)" \
    || fail "トップレベルの $f が README.md「構成」に無い。行頭に「$f  説明」を足す"
done

# 2. README → 実物(行頭が名前で始まる行だけ。続きの行は空白か罫線で始まる)
while IFS= read -r name; do
  [ -n "$name" ] || continue
  [ -e "$name" ] || fail "README.md「構成」の $name が実際には無い。消すか名前を直す"
done < <(printf '%s\n' "$tree" | sed -nE 's#^([A-Za-z0-9._-]+/?)([[:space:]].*)?$#\1#p')

# 3. docs/ と scripts/ の直下
for parent in docs scripts; do
  [ -d "$parent" ] || continue
  for child in $(printf '%s\n' "$tracked" | sed -nE "s#^${parent}/([^/]+)(/.*)?\$#\\1#p" | sort -u); do
    case "$child" in .gitkeep|README.md) continue ;; esac
    printf '%s\n' "$tree" | grep -qF "$child" \
      || fail "$parent/$child が README.md「構成」に無い。$parent/ の行に足す"
  done
done

# 4. AGENTS.md §3
for d in $top_dirs; do
  printf '%s\n' "$sec3" | grep -qF "\`$d/" \
    || fail "トップレベルの $d/ が AGENTS.md §3 の表に無い。置き場所の表に行を足す"
done
for sub in $(printf '%s\n' "$tracked" | sed -nE 's#^docs/([^/]+)/.*#\1#p' | sort -u); do
  printf '%s\n' "$sec3" | grep -qF "docs/$sub/" \
    || fail "docs/$sub/ が AGENTS.md §3 の表に無い。置き場所の表に行を足す"
done

[ "$status" -eq 0 ] && echo "[structure] README「構成」と AGENTS.md §3: 実物と一致"
exit "$status"
