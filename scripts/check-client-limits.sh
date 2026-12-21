#!/usr/bin/env bash
# アプリ(android の commonMain)と管理 Web(admin-web/src)に置いた上限の定数(名前に MAX を含むもの)ごとに、
# backend に同じ判定があるか、ADR に名前が出てくるかを見る。make lint-repo から呼ばれる。
# 縮める処理の設定値など、断る判定ではないものには MAX を付けない(例 ADMIN_PROFILE_IMAGE_CROP_EDGE_PX・PHOTO_SHRINK_LONG_SIDE_PX)。
# 対応先が関数の名前のものは、その関数があるかだけを見る(値が同じかは見ない)。
# 業務ルールは backend に置く(ARCHITECTURE.md §2・ADR-0109)。画面だけで守る上限を、ADR を書かずに足すのを止める
# (#176 で動画の長さを ADR なしでアプリだけに置き、自動レビューに止められたため)。
# 拾わないもの: 名前に MAX を含まない定数と、数字で直接書いた上限(`length > 300` など)。
# 引数: 見るリポジトリの根(省略時はこのリポジトリ)
set -u
root=${1:-"$(dirname "$0")/.."}
cd "$root" || exit 1
status=0

# 名前が backend と違うものの対応(画面の名前=backend の識別子)。backend の識別子が無くなれば落ちる
aliases='
MAX_DM_BODY_CODE_POINTS=MAX_DM_BODY_CHARS
MAX_DM_PHOTOS=MAX_PHOTO_COUNT
MAX_ADMIN_NAME_CHARS=validate_admin_name
MAX_REQUEST_REASON_CHARS=validate_request_reason
SCHEDULE_TITLE_MAX_LENGTH=SCHEDULE_TITLE_MAX_CHARS
SCHEDULE_PLACE_MAX_LENGTH=SCHEDULE_PLACE_MAX_CHARS
SCHEDULE_MEMO_MAX_LENGTH=SCHEDULE_MEMO_MAX_CHARS
USE_PLAN_COMMENT_MAX_LENGTH=USE_PLAN_COMMENT_MAX_CHARS
EVENT_TEXT_MAX_LENGTH=MAX_ANNOUNCEMENT_BODY_CHARS
'

# MAX が名前のどこにあっても拾う(MAX_PHOTO_BYTES も SCHEDULE_TITLE_MAX_LENGTH も)
names=$(grep -rhoE '\b(const val|const) +[A-Z0-9_]*MAX[A-Z0-9_]*' \
  --include='*.kt' --include='*.ts' --include='*.tsx' --exclude='*.test.*' \
  android/shared/src/commonMain admin-web/src 2>/dev/null | awk '{print $NF}' | sort -u)

for n in $names; do
  target=$n
  while IFS='=' read -r a b; do
    [ "$a" = "$n" ] && target=$b
  done <<< "$aliases"
  if grep -rqw -- "$target" backend/src 2>/dev/null; then continue; fi
  if grep -rqw -- "$n" docs/design-docs/adr 2>/dev/null; then continue; fi
  echo "[client-limits] \`$n\` は画面だけの上限。backend に同じ判定を置くか、画面だけで守る理由を ADR に書いて名前を出す(名前が違うだけなら scripts/check-client-limits.sh の対応に足す)" >&2
  status=1
done

[ "$status" -eq 0 ] && echo "[client-limits] 画面の上限: すべて backend か ADR にある"
exit "$status"
