#!/usr/bin/env bash
# scripts/check-issue-refs.sh のテスト。make lint-repo から呼ばれる。
# 一時フォルダに小さな git リポジトリを作り、通るべき文が通り、落ちるべき文が落ちるかを見る
set -u
cd "$(dirname "$0")/.." || exit 1
work=$(mktemp -d) || exit 1
[ -n "$work" ] || exit 1  # 空のまま進むと、下の片づけが / の直下を指す
# 作ったものだけを消す(フォルダごとの強制削除はしない。.git は git 自身の作ったものなので rm -r する)
trap 'rm -f "${work:?}/scripts/check-issue-refs.sh" "${work:?}/a.md" "${work:?}/docs/references/r.md"; rmdir "$work/scripts" "$work/docs/references" "$work/docs" 2>/dev/null; rm -rf "${work:?}/.git"; rmdir "$work"' EXIT
mkdir -p "$work/scripts" "$work/docs/references"
cp scripts/check-issue-refs.sh "$work/scripts/"
git -C "$work" init -q || exit 1

status=0
count=0
# $1 = 場面の名前、$2 = a.md に書く文、$3 = 期待(pass / fail)、$4 = 落ちるときに出るはずの文言
expect() {
  count=$((count + 1))
  printf -- '- %s\n' "$2" > "$work/a.md"
  out=$("$work/scripts/check-issue-refs.sh" 2>&1); rc=$?
  if [ "$3" = pass ] && [ "$rc" -ne 0 ]; then
    echo "[test-issue-refs] $1: 通るはずが落ちた: $out" >&2; status=1
  elif [ "$3" = fail ] && [ "$rc" -eq 0 ]; then
    echo "[test-issue-refs] $1: 落ちるはずが通った" >&2; status=1
  elif [ "$3" = fail ]; then
    case "$out" in
      *"$4"*) ;;
      *) echo "[test-issue-refs] $1: 落ちたが「$4」が出ていない: $out" >&2; status=1 ;;
    esac
  fi
}

expect "Issue の番号あり" "配布方法は未決定(【検討】#150 で決める)" pass
expect "Issue を作るときに" "配布方法は未決定(【検討】の Issue を作るときに入れる)" fail "番号の無い Issue への先送り"
expect "Issue はまだ作っていない" "その Issue はまだ作っていないので、あとで足す" fail "番号の無い Issue への先送り"
expect "PR の番号あり" "アプリは #146 の PR で入れる" pass
expect "同じ PR で" "ADR を同じ PR で直す" pass
expect "番号の無い PR" "アプリは利用者のアカウントの PR で入れる" fail "番号の無い PR への先送り"
expect "別に決める(番号なし)" "論理名を変えること(別に決める)" fail "番号の無い「別に決める」"
expect "後で決める(番号なし)" "上限は後で決める。" fail "番号の無い「別に決める」"
expect "別に決める(全角のかっこ、番号なし)" "論理名を変えること（別に決める）" fail "番号の無い「別に決める」"
expect "別に決める(番号あり)" "論理名を変えること(#150 で別に決める)" pass
expect "別に決める必要がある" "選び直したときの扱いを別に決める必要がある" pass
expect "Issue に足した" "絞り込みの置き場所は #151 に足した" pass
expect "決まりの文の #N に足す" "同じ PR で product-specs に書く(仮なら #149 に足す。機械では見られない)" pass
expect "#N に足す項目" "置き場所が無いので小さく置く(#151 に足す項目)" fail "Issue にまだ足していない書き方"
expect "(#N に書く)" "凍結した図を直すこと(読み替えを Issue #151 に書く)" fail "Issue にまだ足していない書き方"
# 届いた資料の写しは見ない
printf -- '- その Issue はまだ作っていない\n' > "$work/docs/references/r.md"
expect "references は見ない" "ふつうの文" pass

[ "$status" -eq 0 ] && echo "[test-issue-refs] check-issue-refs.sh: ${count} 件とも期待どおり"
exit "$status"
