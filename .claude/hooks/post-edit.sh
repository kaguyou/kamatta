#!/usr/bin/env bash
# 編集後フック: 変更されたファイルに合わせて整形・lint を回す。
# stdin に JSON(tool_input.file_path)が来る。失敗しても作業は止めず、出力で知らせる。
set -u
cd "${CLAUDE_PROJECT_DIR:-.}" || exit 0
file=$(python3 -c 'import json,sys; print(json.load(sys.stdin).get("tool_input",{}).get("file_path",""))' 2>/dev/null)
[ -z "$file" ] && exit 0
case "$file" in
  *.py)   command -v ruff >/dev/null && ruff format "$file" && ruff check --fix "$file" ;;
  *.ts|*.tsx|*.js|*.jsx|*.json|*.md)
          [ -f node_modules/.bin/prettier ] && node_modules/.bin/prettier --write "$file" >/dev/null ;;
  *.go)   command -v gofmt >/dev/null && gofmt -w "$file" ;;
  *.rs)   command -v rustfmt >/dev/null && rustfmt "$file" ;;
esac
exit 0
