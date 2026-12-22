#!/usr/bin/env bash
# scripts/check-client-limits.sh のテスト。make lint-repo から呼ばれる。
# 一時フォルダに小さな置き場所を作り、通るべきものが通り、落ちるべきものが落ちるかを見る
set -u
cd "$(dirname "$0")/.." || exit 1
work=$(mktemp -d) || exit 1
[ -n "$work" ] || exit 1  # 空のまま進むと、下の片づけが / の直下を指す
kt="$work/android/shared/src/commonMain/L.kt"
rs="$work/backend/src/domain/m.rs"
adr="$work/docs/design-docs/adr/0001-x.md"
# 作ったものだけを消す(フォルダごとの強制削除はしない)
# shellcheck disable=SC2329  # trap から呼ぶ
cleanup() {
  rm -f "$kt" "$rs" "$adr"
  rmdir "$work/android/shared/src/commonMain" "$work/android/shared/src" "$work/android/shared" "$work/android" \
    "$work/backend/src/domain" "$work/backend/src" "$work/backend" \
    "$work/docs/design-docs/adr" "$work/docs/design-docs" "$work/docs" "$work" 2>/dev/null
}
trap cleanup EXIT
mkdir -p "$(dirname "$kt")" "$(dirname "$rs")" "$(dirname "$adr")"
echo 'pub const MAX_PHOTO_BYTES: u64 = 1;' > "$rs"
echo '# ADR-0001' > "$adr"

status=0
count=0
# $1 = 場面の名前、$2 = 画面に書く文、$3 = 期待(pass / fail)
expect() {
  count=$((count + 1))
  echo "$2" > "$kt"
  out=$(./scripts/check-client-limits.sh "$work" 2>&1); rc=$?
  if [ "$3" = pass ] && [ "$rc" -ne 0 ]; then
    echo "[test-client-limits] $1: 通るはずが落ちた: $out" >&2; status=1
  elif [ "$3" = fail ] && [ "$rc" -eq 0 ]; then
    echo "[test-client-limits] $1: 落ちるはずが通った" >&2; status=1
  fi
}

# 落ちる例
expect '画面だけの上限' 'const val MAX_VIDEO_MILLIS: Long = 15_000' fail
expect '後ろに MAX がある名前' 'const val NOTE_MAX_LENGTH = 10' fail
# 通る例
expect 'backend に同じ名前' 'const val MAX_PHOTO_BYTES: Long = 1' pass
echo 'MAX_VIDEO_MILLIS はアプリだけで見る' >> "$adr"
expect 'ADR に名前が出てくる' 'const val MAX_VIDEO_MILLIS: Long = 15_000' pass
expect '名前が違うだけ(対応に書いたもの)' 'private const val MAX_DM_PHOTOS = 4' fail  # 対応先が backend に無ければ落ちる
echo 'pub const MAX_PHOTO_COUNT: usize = 4;' >> "$rs"
expect '名前が違うだけ(対応先が backend にある)' 'private const val MAX_DM_PHOTOS = 4' pass

if [ "$status" -eq 0 ]; then echo "[test-client-limits] $count 場面: すべて期待どおり"; fi
exit "$status"
