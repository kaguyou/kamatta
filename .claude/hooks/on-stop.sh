#!/usr/bin/env bash
# 停止時フック(Stop): エージェントが「終わった」と言ったときに、本当に終わっているかを確かめる。
#   1. 変わった場所に応じた検査を回す。落ちていたら止まらせない(ADR-0041)
#      - 文書だけ(docs/、*.md): make lint-repo
#      - backend/ admin-web/ android/: make lint-repo + そのサブプロジェクトの lint と test(backend は deps も。
#        マイグレーションと backend/db-tests/ を変えたときは test-db も)
#      - それ以外(Makefile、scripts/、.github/、.claude/ など全体に効くもの): make check
#      全体の make check は PR の CI が必ず回す
#   2. 記録漏れ(計画・生成物)があれば、止まろうとするたびに一度だけ知らせる
#   3. 検査を飛ばしたこと(Android SDK が無い・make が無い)は、同じセッションで同じ知らせをくり返さない
#      (ADR-0041 の「1 回だけ」)。飛ばした検査が効く場面に変わったときだけ、もう一度知らせる
#      (android/ を初めて変えた停止、make が無くて回せなかった検査の並びが変わった停止)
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
    backend/migrations/*|backend/db-tests/*) add_target lint-backend test-backend deps test-db ;;
    backend/*)    add_target lint-backend test-backend deps ;;
    admin-web/*)  add_target lint-admin-web test-admin-web ;;
    android/*)    add_target lint-android test-android ;;
    *)            full=1 ;;
  esac
done <<< "$changed"
# ${targets[@]+...}: 空の配列でも bash 3.2(macOS の /bin/bash)の set -u で止まらない書き方
if [ "$full" -eq 1 ]; then targets=(check); else targets=(lint-repo ${targets[@]+"${targets[@]}"}); fi

# エージェントには直せない知らせ(make が無い・Android SDK が無い)は、同じセッションでくり返さない(ADR-0041 の「1 回だけ」)。
# 「差し戻し中でない停止」のたびに出すと、返事のたびに同じ知らせで差し戻すことになる。
# 出した知らせの名前を、セッションごとのファイルに残す。セッションが分からないときは残さない(ずっと出なくなるのを防ぐ)。
# 残すのは、実際に差し戻すとき(下の終了コード 2 の直前)。上限に達して画面のログに出すだけの停止では、
# Claude に届いていないので残さない。
# ファイル名の「.told」: セッション ID の「.」は上で「_」に置き換わるので、回数のファイル(counter)と同じ名前にならない
told="$counter.told"
told_now=()  # この停止で出す知らせの名前
tell_once() {  # $1 = 文面、$2 以降 = 知らせの名前。先頭の名前が記録にあれば出さない。出したら全部の名前を残す
  local msg=$1; shift
  [ "$stop_active" = "false" ] || return 0
  if [ "$session_id" != "nosession" ]; then
    grep -qxF "$1" "$told" 2>/dev/null && return 0
    told_now+=("$@")
  fi
  msgs+=("$msg")
}

if ! command -v make >/dev/null 2>&1; then
  # 名前に検査の並びを入れる: 回せなかった検査の並びが変わった停止(文書だけ → コードも、など)では、もう一度知らせる。
  # 並びが減っただけのときも出る(出すぎる側に倒す。黙る側には倒さない)
  tell_once "make が無いので検査(make ${targets[*]})を回せていない。入れ方は docs/runbooks/windows.md。入れられないときは、検査していないことを報告に書き、PR の CI の結果で確かめる。" "no-make ${targets[*]}"
elif ! check_out=$(make "${targets[@]}" 2>&1); then
  msgs+=("make ${targets[*]} が落ちている。直して、通るまで終わらない(テストを消したり、通るように書き換えたりしない):")
  msgs+=("$(printf '%s\n' "$check_out" | tail -n 40)")
elif printf '%s\n' "$check_out" | grep -q 'スキップ: Android SDK'; then
  # 成功扱いだが、検査していない(探している文字は Makefile の lint-android / test-android が出す。scripts/test-on-stop.sh が合っているかを見る)
  sdk_msg="Android SDK が無いので android/ の lint とテストを飛ばした(検査していない)。報告にそう書き、PR の CI の結果で確かめる。"
  if printf '%s\n' "$changed" | grep -q '^android/'; then
    # android/ を初めて変えた停止では、同じセッションでももう一度だけ知らせる(検査されていないことがいちばん効く場面)。
    # ここで知らせたら、android/ を変えていないときの知らせも済んだことにする(あとで android/ の変更が消えても、同じ文面をもう出さない)
    tell_once "$sdk_msg" no-android-sdk-android-changed no-android-sdk
  else
    tell_once "$sdk_msg" no-android-sdk
  fi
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
[ ${#told_now[@]} -eq 0 ] || printf '%s\n' "${told_now[@]}" >> "$told"
{
  echo "[on-stop] まだ終われない($((count + 1))/${MAX_BLOCKS} 回目):"
  printf '%s\n' "${msgs[@]}"
} >&2
exit 2
