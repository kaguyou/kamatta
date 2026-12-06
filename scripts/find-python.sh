#!/usr/bin/env bash
# 動く Python 3 を探して、配列 PY に入れる。source して使う(lint-repo.sh と .claude/hooks/)。
#   . scripts/find-python.sh
#   [ ${#PY[@]} -gt 0 ] && "${PY[@]}" -c '...'
#
# Windows では python3 が「ストアを開くだけの入れ物」で、本物は python か py -3 にあることが多い。
# 名前があるかではなく、実際に動かして確かめる。見つからなければ PY は空のまま。
# shellcheck disable=SC2034  # PY は source した側が使う
PY=()
if python3 -c 'import sys; sys.exit(sys.version_info < (3, 8))' >/dev/null 2>&1; then
  PY=(python3)
elif python -c 'import sys; sys.exit(sys.version_info < (3, 8))' >/dev/null 2>&1; then
  PY=(python)
elif py -3 -c 'import sys; sys.exit(sys.version_info < (3, 8))' >/dev/null 2>&1; then
  PY=(py -3)
fi
