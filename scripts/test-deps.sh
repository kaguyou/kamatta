#!/usr/bin/env bash
# scripts/check-deps.sh のテスト。make lint-repo から呼ばれる。
# 一時フォルダに小さな backend/src/app を作り、通るべき書き方が通り、落ちるべき書き方が落ちるかを見る
set -u
cd "$(dirname "$0")/.." || exit 1
work=$(mktemp -d) || exit 1
[ -n "$work" ] || exit 1  # 空のまま進むと、下の片づけが / の直下を指す
# 作ったものだけを消す(フォルダごとの強制削除はしない)
trap 'rm -f "${work:?}/scripts/check-deps.sh" "${work:?}/backend/src/app/mod.rs" "${work:?}/backend/src/app/x.rs"; rmdir "$work/scripts" "$work/backend/src/app" "$work/backend/src" "$work/backend" "$work" 2>/dev/null' EXIT
mkdir -p "$work/scripts" "$work/backend/src/app"
cp scripts/check-deps.sh "$work/scripts/"
# モジュールの宣言だけの mod.rs は、どの場面でも置いておく(落ちてはいけない)
printf 'pub mod x;\npub mod campus_map;\n' > "$work/backend/src/app/mod.rs"

status=0
count=0
# $1 = 場面の名前、$2 = app/x.rs に書く中身、$3 = 期待(pass / fail)、$4 = 落ちるときに出るはずの文言
expect() {
  count=$((count + 1))
  printf '%s\n' "$2" > "$work/backend/src/app/x.rs"
  out=$("$work/scripts/check-deps.sh" 2>&1); rc=$?
  if [ "$3" = pass ] && [ "$rc" -ne 0 ]; then
    echo "[test-deps] $1: 通るはずが落ちた: $out" >&2; status=1
  elif [ "$3" = fail ] && [ "$rc" -eq 0 ]; then
    echo "[test-deps] $1: 落ちるはずが通った" >&2; status=1
  elif [ "$3" = fail ]; then
    case "$out" in
      *"$4"*) ;;
      *) echo "[test-deps] $1: 落ちたが「$4」が出ていない: $out" >&2; status=1 ;;
    esac
  fi
}

expect "app が domain だけを見る" "use crate::domain::facility::CONGESTION_WINDOW_MINUTES;" pass
expect "app が別の app の定数を import する" "use crate::app::campus_map::CONGESTION_WINDOW_MINUTES;" fail "別のユースケースを import しない"
expect "複数行の use に app が混ざる" "use crate::{
    app::campus_map::CampusMapDeps,
    domain::clock::Clock,
};" fail "別のユースケースを import しない"
expect "use 以外の行で app をフルパスで使う" "fn f() -> i64 { crate::app::campus_map::CONGESTION_WINDOW_MINUTES }" fail "別のユースケースを import しない"
expect "コメントの中の crate::app は見ない" "// crate::app::campus_map から移した" pass
expect "app が infra を import する(元からの検査)" "use crate::infra::pg_facilities::PgFacilityRepo;" fail "app は domain だけに依存する"

[ "$status" -eq 0 ] && echo "[test-deps] check-deps.sh: ${count} 件とも期待どおり"
exit "$status"
