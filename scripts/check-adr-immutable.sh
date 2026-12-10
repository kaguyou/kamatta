#!/usr/bin/env bash
# 既にある ADR の本文が書き換えられていないかを見る(AGENTS.md §3、CLAUDE.md「禁止」)。make lint-repo から呼ばれる。
# 書き換えてよいのは「- 状態:」の行だけ(置き換え・却下・product-specs へ移したとき・班で決める前に誤って採用にしたものを提案に戻すとき)。新しい ADR を足すのは自由。
#
# 比べる相手: 環境変数 ADR_BASE(CI は PR の分岐元か、push 前の main を渡す)。無ければ origin/main との分岐点。
# 作業ツリー(まだコミットしていない変更も含む)と比べるので、停止時フックでも効く。
set -u
cd "$(dirname "$0")/.." || exit 1
ADR_DIR=docs/design-docs/adr

base=${ADR_BASE:-}
case "$base" in *[!0]*) ;; *) base="" ;; esac  # 空、または 0000…(新しいブランチの push)は無いものとして扱う
if [ -n "$base" ] && ! git cat-file -e "${base}^{commit}" 2>/dev/null; then
  echo "[adr] 比べる相手 ${base} が手元に無い(履歴が浅い)。CI では actions/checkout に fetch-depth: 0 が要る" >&2
  exit 1
fi
[ -n "$base" ] || base=$(git rev-parse --verify -q origin/main 2>/dev/null || true)
if [ -z "$base" ]; then
  echo "WARNING: origin/main が無いので ADR の書き換えを検査していない(git fetch origin main で直る)" >&2
  exit 0
fi
# 分岐点が取れないまま先端と比べると、分かれたあとに main で足された ADR を「削除」と誤って判定する。
# CI(ADR_BASE を渡す)では履歴を取っているはずなので失敗させ、手元では警告して飛ばす
if ! mb=$(git merge-base "$base" HEAD 2>/dev/null); then
  if [ -n "${ADR_BASE:-}" ]; then
    echo "[adr] ${base} との分岐点が取れない(履歴が浅い)。CI では actions/checkout に fetch-depth: 0 が要る" >&2
    exit 1
  fi
  echo "WARNING: ${base} との分岐点が取れない(履歴が浅い)ので ADR の書き換えを検査していない" >&2
  exit 0
fi

status=0
fail() { echo "[adr] $*" >&2; status=1; }

while IFS= read -r -d '' st; do
  IFS= read -r -d '' path
  case "$st" in R*|C*) IFS= read -r -d '' path2; path="$path → $path2" ;; esac
  case "$path" in "$ADR_DIR"/0000-*) continue ;; esac  # テンプレートは直してよい
  case "$st" in
    D) fail "$path: 既にある ADR を消している。消さずに、状態の行を「却下」か「置き換え(ADR-NNNN)」にする" ;;
    R*|C*) fail "$path: 既にある ADR の名前を変えている。名前は変えず、新しい番号で書く" ;;
    M)
      bad=$(git -c core.quotePath=false diff -U0 "$mb" -- "$path" \
        | grep -E '^[+-]' | grep -vE '^(\+\+\+|---) ' | grep -vE '^[+-]- 状態:' || true)
      if [ -n "$bad" ]; then
        fail "$path: 本文を書き換えている。変えてよいのは「- 状態:」の行だけ。結論を変えるなら新しい番号の ADR を書き、この ADR の状態を「置き換え(ADR-NNNN)」にする(CLAUDE.md「禁止」)"
        printf '%s\n' "$bad" | head -n 10 | sed 's/^/       /' >&2
      fi ;;
  esac
done < <(git -c core.quotePath=false diff --name-status -z "$mb" -- "$ADR_DIR")

[ "$status" -eq 0 ] && echo "[adr] 既存の ADR の本文: 書き換えなし"
exit "$status"
