#!/usr/bin/env bash
# 停止時フック(.claude/hooks/on-stop.sh)のテスト。make lint-repo から呼ばれる。
# 決まった答えを返す仮の git と make を PATH の先頭に置いてフックを動かし、終了コードと文面を見る
# (本物の検査は回さない。終了コード 2 = 差し戻す、0 = 止まってよい)。
#   FAKE_GIT_STATUS: git status --porcelain の出力(変わったファイル)
#   FAKE_MAKE_OUT / FAKE_MAKE_RC: make の出力と終了コード
#   ON_STOP_HOOK: 試すフック。別の版(直す前のものなど)を試すときに指定する
set -u
cd "$(dirname "$0")/.." || exit 1
hook="${ON_STOP_HOOK:-$PWD/.claude/hooks/on-stop.sh}"
work=$(mktemp -d) || exit 1
[ -n "$work" ] || exit 1  # 空のまま進むと、下の片づけが / の直下を指す
repo="$work/repo"; bin="$work/bin"; tmp="$work/tmp"
# 作ったものだけを消す(フォルダごとの強制削除はしない)
trap 'rm -f "$bin"/* "$repo"/scripts/* "$tmp"/*; rmdir "$bin" "$repo/scripts" "$repo" "$tmp" "$work"' EXIT
mkdir -p "$repo/scripts" "$bin" "$tmp"
cp scripts/find-python.sh "$repo/scripts/"

cat > "$bin/git" <<'EOF'
#!/usr/bin/env bash
case " $* " in
  *" status "*) [ -z "${FAKE_GIT_STATUS:-}" ] || printf '%s\n' "$FAKE_GIT_STATUS" ;;
esac
exit 0
EOF
cat > "$bin/make" <<'EOF'
#!/usr/bin/env bash
printf '%s\n' "${FAKE_MAKE_OUT:-ok}"
exit "${FAKE_MAKE_RC:-0}"
EOF
chmod +x "$bin/git" "$bin/make"

status=0
out=""; rc=0
fail() { echo "[test-on-stop] $*" >&2; status=1; }

# 仮の git と make が先に見つかること。一時フォルダのファイルを実行できない環境では本物が動いてしまい、
# 下のテストが分かりにくい落ち方をするので、ここで理由を言って止める
for t in git make; do
  if [ "$(PATH="$bin:$PATH" type -P "$t")" != "$bin/$t" ]; then
    echo "[test-on-stop] 仮の $t を実行できない(一時フォルダ $work のファイルを実行できるか確かめる)" >&2
    exit 1
  fi
done

# フックが探す文字を、Makefile の lint-android / test-android が出していること。
# Makefile の文言だけを変えると、フックは知らせを出さなくなる(下のテストは自分の写しを使うので気づけない)
skip_mark='スキップ: Android SDK'
grep -qF -- "$skip_mark" "$hook" || fail "フックが「$skip_mark」を探していない(このテストの写しと合わせる)"
[ "$(grep -cF -- "$skip_mark" Makefile)" -ge 2 ] || fail "Makefile の lint-android と test-android が「$skip_mark」を出していない(フックが知らせを出せなくなる)"

# フックを 1 回動かす。出力は out、終了コードは rc に入る
run_raw() {  # $1 = フックに渡す入力(JSON)
  out=$(printf '%s' "$1" | CLAUDE_PROJECT_DIR="$repo" TMPDIR="$tmp" PATH="$bin:$PATH" bash "$hook" 2>&1)
  rc=$?
}
run() {  # $1 = セッション ID、$2 = 差し戻し中か(true / false)
  run_raw "{\"session_id\":\"$1\",\"stop_hook_active\":$2}"
}
expect() {  # $1 = 期待する終了コード、$2 = 出力に含むはずの文字(空なら、何も出ていないことを見る)、$3 = 何を確かめているか
  [ "$rc" -eq "$1" ] || fail "$3: 終了コードが $rc(期待は $1)。出力: $out"
  if [ -n "$2" ]; then
    printf '%s' "$out" | grep -qF -- "$2" || fail "$3: 出力に「$2」が無い。出力: $out"
  else
    [ -z "$out" ] || fail "$3: 何も出ないはずなのに出力がある: $out"
  fi
}

sdk_out="[android] !!! $skip_mark が無いので lint していない !!!"
export FAKE_GIT_STATUS FAKE_MAKE_OUT FAKE_MAKE_RC

# 0. 変わったファイルが無ければ何もしない。検査が通って飛ばしたものも無ければ止まってよい
FAKE_GIT_STATUS=''; FAKE_MAKE_OUT='ok'; FAKE_MAKE_RC=0
run s0 false; expect 0 '' '変わったファイルが無い'
FAKE_GIT_STATUS=' M Makefile'
run s0 false; expect 0 '' '検査が通った'

# 1. 検査を飛ばした知らせは、1 セッションに 1 回だけ(ADR-0041)
FAKE_MAKE_OUT="$sdk_out"
run s1 false; expect 2 'Android SDK が無い' 'セッションで初めての停止は知らせる'
run s1 true;  expect 0 '' '差し戻した後の停止は通す'
run s1 false; expect 0 '' '同じセッションの次の停止では、もう知らせない'
run s2 false; expect 2 'Android SDK が無い' '別のセッションでは知らせる'

# 2. android/ を初めて変えた停止では、同じセッションでももう一度だけ知らせる
#    (docs/exec-plans/ も変えておく。無いと「計画に変更がない」の知らせで差し戻される)
FAKE_GIT_STATUS=$' M Makefile\n M android/app/Main.kt\n M docs/exec-plans/active/x.md'
run s1 false; expect 2 'Android SDK が無い' 'android/ を初めて変えた停止は知らせる'
run s1 true;  expect 0 '' 'android/ の知らせで差し戻した後の停止は通す'
run s1 false; expect 0 '' 'android/ の知らせも 2 回目は出さない'
#    android/ を先に変えたセッションでは、その知らせ 1 回で済ませる(あとで android/ の変更が消えても、もう出さない)
run s3 false; expect 2 'Android SDK が無い' 'android/ を変えた状態で始まったセッションは知らせる'
run s3 true;  expect 0 '' 'android/ から始まったセッションも、差し戻した後の停止は通す'
FAKE_GIT_STATUS=' M Makefile'
run s3 false; expect 0 '' 'android/ の変更が消えても、同じ知らせをもう出さない'

# 3. 検査が落ちているときは、知らせた後のセッションでも毎回差し戻す(検査は弱めない)
FAKE_MAKE_OUT='boom'; FAKE_MAKE_RC=1
run s1 false; expect 2 '落ちている' '検査が落ちていれば差し戻す'
run s1 true;  expect 2 '落ちている' '差し戻し中でも、落ちていれば差し戻す'

#    マイグレーションを変えたら、そのテスト(test-db)も回す。落ちた検査の並びに出る
FAKE_GIT_STATUS=' M backend/migrations/0099_x.sql'
run s5 false; expect 2 'test-db' 'マイグレーションを変えたら test-db を回す'
FAKE_GIT_STATUS=' M backend/src/main.rs'
run s6 false
case "$out" in *test-db*) fail "backend/src だけの変更で test-db を回している: $out" ;; esac
FAKE_GIT_STATUS=' M Makefile'  # 下のテストは、上で決めた変更(Makefile だけ)の前提で書いてある

# 4. セッションが分からないとき(入力が読めない)は記録しない。ずっと出なくなるのを防ぐ
FAKE_MAKE_OUT="$sdk_out"; FAKE_MAKE_RC=0
run_raw 'JSON ではない'; expect 2 'Android SDK が無い' 'セッションが分からない 1 回目'
run_raw 'JSON ではない'; expect 2 'Android SDK が無い' 'セッションが分からない 2 回目も知らせる'
[ ! -e "$tmp/claude-stop-hook-nosession.told" ] || fail "セッションが分からないのに、知らせた記録を残している"
#    知らせた記録は、回数のファイルと同じ名前にならない(同じだと、回数を読めずにフックが落ちる)
[ -e "$tmp/claude-stop-hook-s1.told" ] || fail "知らせた記録が claude-stop-hook-<セッション>.told に無い"

# 5. 差し戻しの上限に達した停止では、知らせは画面のログに出るだけで Claude に届かない。
#    届いていない知らせを「知らせた」ことにしない(次の停止で知らせる)
FAKE_MAKE_OUT='boom'; FAKE_MAKE_RC=1
run s4 false; expect 2 '1/3' '上限まで差し戻す 1 回目'
run s4 true;  expect 2 '2/3' '上限まで差し戻す 2 回目'
run s4 true;  expect 2 '3/3' '上限まで差し戻す 3 回目'
FAKE_MAKE_OUT="$sdk_out"; FAKE_MAKE_RC=0
run s4 false; expect 0 '回に達したので止める' '上限に達した停止は通す(知らせは画面のログだけ)'
run s4 false; expect 2 'Android SDK が無い' '上限で届かなかった知らせは、次の停止で知らせる'
run s4 true;  expect 0 '' '届いた後の停止は通す'
run s4 false; expect 0 '' '届いた後は、もう知らせない'

[ "$status" -eq 0 ] && echo "[test-on-stop] 停止時フック: 期待どおり"
exit "$status"
