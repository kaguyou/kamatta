#!/usr/bin/env bash
# 停止時フック(Stop): エージェントが「終わった」と言ったときに、本当に終わっているかを確かめる。
#   1. 変わった場所に応じた検査を回す。落ちていたら止まらせない(ADR-0041)
#      - 文書だけ(docs/、*.md): make lint-repo
#      - backend/ admin-web/ android/: make lint-repo + そのサブプロジェクトの lint と test(backend は deps も)
#      - それ以外(Makefile、scripts/、.github/、.claude/ など全体に効くもの): make check
#      全体の make check は PR の CI が必ず回す
#   2. 記録漏れ(計画・生成物)や、検査を飛ばしたこと(Android SDK が無い)があれば、一度だけ知らせる
#
# Claude Code のフックは、終了コード 0 のときの標準出力を Claude に渡さない(画面のログに出るだけ)。
# 差し戻すには、標準エラーに書いて終了コード 2 で終える。
# 直せない状態で永遠に止まれなくなるのを防ぐため、1 セッションで差し戻すのは MAX_BLOCKS 回まで。
# テストが重いプロジェクトでは、make check を速い対象(例: make test-fast)に変えてよい。
set -u
MAX_BLOCKS=3
cd "${CLAUDE_PROJECT_DIR:-.}" || exit 0
git rev-parse --is-inside-work-tree >/dev/null 2>&1 || exit 0

# python3 が動かない環境(Windows など)では python / py -3 を使う。どれも無ければ既定値で進む
# shellcheck source=scripts/find-python.sh
. scripts/find-python.sh 2>/dev/null || PY=()
[ ${#PY[@]} -gt 0 ] || PY=(python3)
read -r session_id stop_active < <(PYTHONUTF8=1 "${PY[@]}" -c '
import json, sys
try:
    d = json.load(sys.stdin)
except Exception:
    d = {}
print(d.get("session_id") or "nosession", "true" if d.get("stop_hook_active") else "false")
' 2>/dev/null)
session_id=${session_id:-nosession}
stop_active=${stop_active%$'\r'}  # Windows の Python は行末に CR を付ける
stop_active=${stop_active:-false}
counter="${TMPDIR:-/tmp}/claude-stop-hook-${session_id//[^A-Za-z0-9_-]/_}"
count=$(cat "$counter" 2>/dev/null || echo 0)

# core.quotePath=false: 日本語のパスを "docs/…\350…" と引用符つきにさせない(下の ^docs/ や \.md$ に一致しなくなる)
changed=$(git -c core.quotePath=false status --porcelain 2>/dev/null | cut -c4- | sed 's/.* -> //')
if [ -z "$changed" ]; then rm -f "$counter"; exit 0; fi

msgs=()

# 変わった場所から、回す検査を決める
targets=()
add_target() { local t; for t in "$@"; do case " ${targets[*]-} " in *" $t "*) ;; *) targets+=("$t") ;; esac; done; }
full=0
while IFS= read -r p; do
  [ -n "$p" ] || continue
  case "$p" in
    docs/*|*.md)  ;;  # 文書は lint-repo で見る(下で必ず足す)
    backend/*)    add_target lint-backend test-backend deps ;;
    admin-web/*)  add_target lint-admin-web test-admin-web ;;
    android/*)    add_target lint-android test-android ;;
    *)            full=1 ;;
  esac
done <<< "$changed"
# ${targets[@]+...}: 空の配列でも bash 3.2(macOS の /bin/bash)の set -u で止まらない書き方
if [ "$full" -eq 1 ]; then targets=(check); else targets=(lint-repo ${targets[@]+"${targets[@]}"}); fi

if ! command -v make >/dev/null 2>&1; then
  # make が無いのはエージェントには直せないので、知らせるのは 1 回目だけ(同じ文で 3 回差し戻さない)
  [ "$stop_active" = "false" ] && msgs+=("make が無いので検査(make ${targets[*]})を回せていない。入れ方は README「Windows で動かす」。入れられないときは、検査していないことを報告に書き、PR の CI の結果で確かめる。")
elif ! check_out=$(make "${targets[@]}" 2>&1); then
  msgs+=("make ${targets[*]} が落ちている。直して、通るまで終わらない(テストを消したり、通るように書き換えたりしない):")
  msgs+=("$(printf '%s\n' "$check_out" | tail -n 40)")
elif [ "$stop_active" = "false" ] && printf '%s\n' "$check_out" | grep -q 'スキップ: Android SDK'; then
  # 成功扱いだが、検査していない。エージェントには直せないので 1 回だけ知らせる
  msgs+=("Android SDK が無いので android/ の lint とテストを飛ばした(検査していない)。報告にそう書き、PR の CI の結果で確かめる。")
fi

# 記録漏れの知らせは、差し戻し中でないとき(1 回目)だけ
if [ "$stop_active" = "false" ]; then
  if printf '%s\n' "$changed" | grep -qE '^(backend|android|admin-web)/' && ! printf '%s\n' "$changed" | grep -q '^docs/exec-plans/'; then
    msgs+=("コードが変わっているが docs/exec-plans/ に変更がない。計画の更新か completed/ への移動を確認する。")
  fi
  if printf '%s\n' "$changed" | grep -qE '(migrations?|schema)' && ! printf '%s\n' "$changed" | grep -q '^docs/generated/'; then
    msgs+=("スキーマ系が変わっているが docs/generated/ が更新されていない。make gen-docs を回す。")
  fi
fi

if [ ${#msgs[@]} -eq 0 ]; then rm -f "$counter"; exit 0; fi

if [ "$count" -ge "$MAX_BLOCKS" ]; then
  # 上限に達したので止める。人間が気づけるよう、画面のログに残す
  echo "[on-stop] 差し戻しが ${MAX_BLOCKS} 回に達したので止める。未解決:"
  printf '%s\n' "${msgs[@]}"
  rm -f "$counter"
  exit 0
fi

echo $((count + 1)) > "$counter"
{
  echo "[on-stop] まだ終われない($((count + 1))/${MAX_BLOCKS} 回目):"
  printf '%s\n' "${msgs[@]}"
} >&2
exit 2
