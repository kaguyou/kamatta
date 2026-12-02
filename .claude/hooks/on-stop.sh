#!/usr/bin/env bash
# 停止時フック: 作業の記録漏れを知らせる(止めはしない)。
set -u
cd "${CLAUDE_PROJECT_DIR:-.}" || exit 0
msgs=()
if git rev-parse --is-inside-work-tree >/dev/null 2>&1; then
  changed=$(git status --porcelain 2>/dev/null | awk '{print $2}')
  if echo "$changed" | grep -qE '^(src|lib|app)/' && ! echo "$changed" | grep -q '^docs/exec-plans/'; then
    msgs+=("コードが変わっているが docs/exec-plans/ に変更がない。計画の更新か completed/ への移動を確認。")
  fi
  if echo "$changed" | grep -qE '(migrations?|schema)' && ! echo "$changed" | grep -q '^docs/generated/'; then
    msgs+=("スキーマ系が変わっているが docs/generated/ が更新されていない。make gen-docs を回す。")
  fi
fi
for m in "${msgs[@]}"; do echo "[on-stop] $m"; done
exit 0
