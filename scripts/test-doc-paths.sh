#!/usr/bin/env bash
# scripts/check-doc-paths.sh のテスト。make lint-repo から呼ばれる。
# 一時フォルダに小さな git リポジトリを作り、基準のコミットの上で計画・ADR を書いて、通るべきものが通り、落ちるべきものが落ちるかを見る
# shellcheck disable=SC2016  # 計画に書く文のバッククォートは Markdown の囲みで、展開させない
set -u
cd "$(dirname "$0")/.." || exit 1
work=$(mktemp -d) || exit 1
[ -n "$work" ] || exit 1  # 空のまま進むと、下の片づけが / の直下を指す
# 作ったものだけを消す(フォルダごとの強制削除はしない。.git は git 自身の作ったものなので rm -r する)
# shellcheck disable=SC2329  # trap から呼ぶ
cleanup() {
  rm -f "${work:?}/scripts/check-doc-paths.sh" "${work:?}/backend/a.rs" "${work:?}/docs/exec-plans/active/p.md" \
    "${work:?}/docs/exec-plans/completed/old.md" "${work:?}/docs/design-docs/adr/0001-x.md" \
    "${work:?}/docs/design-docs/adr/0002-old.md"
  rmdir "$work/scripts" "$work/backend" "$work/docs/exec-plans/active" "$work/docs/exec-plans/completed" \
    "$work/docs/exec-plans" "$work/docs/design-docs/adr" "$work/docs/design-docs" "$work/docs" 2>/dev/null
  rm -rf "${work:?}/.git"; rmdir "$work"
}
trap cleanup EXIT
mkdir -p "$work/scripts" "$work/backend" "$work/docs/exec-plans/active" "$work/docs/exec-plans/completed" "$work/docs/design-docs/adr"
cp scripts/check-doc-paths.sh "$work/scripts/"
g() { git -C "$work" -c user.name=t -c user.email=t@example.com "$@"; }
g init -q -b main || exit 1
echo 'fn main() {}' > "$work/backend/a.rs"
# 基準に入っている完了した計画は、古い場所を書いていても見ない
printf -- '- `backend/gone.rs`\n' > "$work/docs/exec-plans/completed/old.md"
# 基準に入っている ADR(古い場所を書いている)。状態の行だけ変えたときは見ず、本文を変えたら見る
printf -- '# x\n\n- 状態: 採用\n- `backend/gone.rs`\n' > "$work/docs/design-docs/adr/0002-old.md"
g add -A && g commit -qm base || exit 1
g checkout -qb topic || exit 1

status=0
count=0
# $1 = 場面の名前、$2 = 書くファイル、$3 = 書く文、$4 = 期待(pass / fail)、$5 = 落ちるときに出るはずの文言
expect() {
  count=$((count + 1))
  printf -- '- %s\n' "$3" > "$work/$2"
  out=$(DOC_PATHS_BASE=main "$work/scripts/check-doc-paths.sh" 2>&1); rc=$?
  rm -f "${work:?}/$2"
  if [ "$4" = pass ] && [ "$rc" -ne 0 ]; then
    echo "[test-doc-paths] $1: 通るはずが落ちた: $out" >&2; status=1
  elif [ "$4" = fail ] && [ "$rc" -eq 0 ]; then
    echo "[test-doc-paths] $1: 落ちるはずが通った" >&2; status=1
  elif [ "$4" = fail ]; then
    case "$out" in
      *"$5"*) ;;
      *) echo "[test-doc-paths] $1: 落ちたが「$5」が出ていない: $out" >&2; status=1 ;;
    esac
  fi
}

# 落ちる例
expect '進行中の計画の無い場所' docs/exec-plans/active/p.md '`backend/b.rs` に足す' fail '`backend/b.rs` が無い'
expect '行番号つきの無い場所' docs/exec-plans/active/p.md '`backend/tests/b.rs:12-30` を見る' fail '`backend/tests/b.rs` が無い'
expect '足した ADR の無い場所' docs/design-docs/adr/0001-x.md '`docs/runbooks/x.md` に書いた' fail '`docs/runbooks/x.md` が無い'
# 通る例
expect 'ある場所(行番号つき)' docs/exec-plans/active/p.md '`backend/a.rs:1` を直した' pass
expect '型の説明' docs/exec-plans/active/p.md '`docs/design-docs/adr/NNNN-題名.md` と `backend/*.rs`' pass
expect 'パスでないもの' docs/exec-plans/active/p.md '`cargo test` と `make check`' pass
# 基準に入っている ADR で、状態の行だけを変えたものは見ない。本文も変えたら見る
count=$((count + 1))
printf -- '# x\n\n- 状態: 採用(product-specs に移した)\n- `backend/gone.rs`\n' > "$work/docs/design-docs/adr/0002-old.md"
if ! out=$(DOC_PATHS_BASE=main "$work/scripts/check-doc-paths.sh" 2>&1); then
  echo "[test-doc-paths] 状態の行だけ変えた ADR: 通るはずが落ちた: $out" >&2; status=1
fi
count=$((count + 1))
printf -- '# x\n\n- 状態: 採用\n- `backend/gone.rs` を見る\n' > "$work/docs/design-docs/adr/0002-old.md"
if DOC_PATHS_BASE=main "$work/scripts/check-doc-paths.sh" >/dev/null 2>&1; then
  echo "[test-doc-paths] 本文を変えた ADR: 落ちるはずが通った" >&2; status=1
fi
g checkout -q -- docs/design-docs/adr/0002-old.md
# 基準に入っている完了した計画(old.md)の古い場所は、上のどの場面でも見ていない(見ていれば pass が落ちる)

if [ "$status" -eq 0 ]; then echo "[test-doc-paths] $count 場面: すべて期待どおり"; fi
exit "$status"
