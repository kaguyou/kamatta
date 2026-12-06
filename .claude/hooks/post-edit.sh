#!/usr/bin/env bash
# 編集後フック(PostToolUse): 変更されたファイルに合わせて整形・lint を回す。
# stdin に JSON(tool_input.file_path)が来る。
#
# Claude Code のフックは、終了コード 0 のときの標準出力を Claude に渡さない(画面のログに出るだけ)。
# 問題を Claude に直させるには、標準エラーに書いて終了コード 2 で終える必要がある。
# ツールが入っていない言語は何もしない。
set -u
cd "${CLAUDE_PROJECT_DIR:-.}" || exit 0
# python3 が動かない環境(Windows など)では python / py -3 を使う
# shellcheck source=scripts/find-python.sh
. scripts/find-python.sh 2>/dev/null || PY=()
[ ${#PY[@]} -gt 0 ] || exit 0
# PYTHONUTF8=1: Windows の Python は標準入出力が cp932 になり、日本語のパスが化ける
file=$(PYTHONUTF8=1 "${PY[@]}" -c 'import json,sys; print(json.load(sys.stdin).get("tool_input",{}).get("file_path",""))' 2>/dev/null)
file=${file%$'\r'}  # Windows の Python は行末に CR を付ける
[ -z "$file" ] && exit 0
[ -f "$file" ] || exit 0

out=""
rc=0
case "$file" in
  *.py)
    if command -v ruff >/dev/null; then
      # 先に自動修正(未使用 import の削除など)、そのあと整形
      out=$(ruff check --fix "$file" 2>&1) || rc=$?
      out="$out
$(ruff format "$file" 2>&1)" || rc=$?
    fi ;;
  *admin-web/*.ts|*admin-web/*.tsx|*admin-web/*.js|*admin-web/*.json)
    if [ -x admin-web/node_modules/.bin/prettier ]; then
      out=$(admin-web/node_modules/.bin/prettier --write "$file" 2>&1) || rc=$?
    fi ;;
  *.kt|*.kts)
    if command -v ktlint >/dev/null; then
      out=$(ktlint -F "$file" 2>&1) || rc=$?
    fi ;;
  *.rs)
    if command -v rustfmt >/dev/null; then
      out=$(rustfmt --edition 2024 "$file" 2>&1) || rc=$?
    fi ;;
esac

if [ "$rc" -ne 0 ]; then
  {
    echo "[post-edit] $file の整形・lint で問題が出た。下の出力を読んで直す:"
    printf '%s\n' "$out" | tail -n 40
  } >&2
  exit 2
fi
exit 0
