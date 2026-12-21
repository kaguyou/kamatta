#!/usr/bin/env bash
# 計画の「既存挙動の変更」に足した箇条が、同じ差分で product-specs か ADR にも書かれているかを見る。make lint-repo から呼ばれる。
# 挙動の変更・決まりから外れる形を計画にだけ書き、product-specs(仕様)・ADR(設計)に書かない失敗が 2 回起きたので機械にした
# (AGENTS.md §9。2026-12-17 カレンダー S5、2026-12-21 #172)。計画は完了すると読まれず、今の仕様は product-specs、設計は ADR が持つ(ADR-0038)。
#   1. 差分(基準との分岐点から作業ツリーまで。まだ add していないものも含む)で足した・変えた docs/exec-plans/ の計画から、
#      「## 既存挙動の変更…」の節の行を取り出す(空行と「なし」だけの行は見ない)
#   2. 基準にあった同じ名前の計画(active/ と completed/ のどちら。完了で移しただけなら足していない)に無い行があれば「足した」とみなす
#   3. 足した行があるのに、同じ差分に docs/product-specs/(index.md を除く)か docs/design-docs/adr/(テンプレートを除く)の変更が無ければ落とす
# 見られないこと: 書いた中身が計画の箇条と合っているか(PR の説明・計画と中身の突き合わせと同じく、人とレビューが見る)
#
# 比べる相手: 環境変数 BEHAVIOR_BASE、無ければ ADR_BASE(CI は PR の分岐元か、push 前の main を渡す)、無ければ origin/main。
# 履歴が浅くて比べられないときの扱いは scripts/check-adr-immutable.sh と同じ(CI では落とし、手元では警告して飛ばす)
set -u
cd "$(dirname "$0")/.." || exit 1

given=${BEHAVIOR_BASE:-${ADR_BASE:-}}
case "$given" in *[!0]*) ;; *) given="" ;; esac  # 空、または 0000…(新しいブランチの push)は無いものとして扱う
if [ -n "$given" ] && ! git cat-file -e "${given}^{commit}" 2>/dev/null; then
  echo "[behavior] 比べる相手 ${given} が手元に無い(履歴が浅い)。CI では actions/checkout に fetch-depth: 0 が要る" >&2
  exit 1
fi
base=${given:-$(git rev-parse --verify -q origin/main 2>/dev/null || true)}
if [ -z "$base" ]; then
  echo "WARNING: origin/main が無いので、計画の「既存挙動の変更」と product-specs・ADR の食い違いを検査していない(git fetch origin main で直る)" >&2
  exit 0
fi
if ! mb=$(git merge-base "$base" HEAD 2>/dev/null); then
  if [ -n "$given" ]; then
    echo "[behavior] ${base} との分岐点が取れない(履歴が浅い)。CI では actions/checkout に fetch-depth: 0 が要る" >&2
    exit 1
  fi
  echo "WARNING: ${base} との分岐点が取れない(履歴が浅い)ので、計画の「既存挙動の変更」を検査していない" >&2
  exit 0
fi

# 差分で足した・変えたファイル(コミット済み・未コミット・まだ add していないもの)
changed() {
  git -c core.quotePath=false diff --name-only --no-renames --diff-filter=AM "$mb" -- "$@"
  git -c core.quotePath=false ls-files --others --exclude-standard -- "$@"
}

# 計画の「## 既存挙動の変更…」の節(次の # か ## の見出しまで)の行。空行と「なし」だけの行は出さない
section() {
  awk '/^##[[:space:]]*既存挙動の変更/ { s = 1; next }
       s && /^##?[[:space:]]/ { s = 0 }
       s' \
    | sed -E 's/[[:space:]]+$//' \
    | grep -vE '^[[:space:]]*$|^[[:space:]]*(-[[:space:]]*)?(なし|特になし|無し)。?$' || true
}

added_total=0
report=""
while IFS= read -r f; do
  [ -f "$f" ] || continue
  case "$f" in docs/exec-plans/README.md) continue ;; esac
  name=${f##*/}
  new=$(section < "$f")
  [ -n "$new" ] || continue
  old=$(for p in "$f" "docs/exec-plans/active/$name" "docs/exec-plans/completed/$name"; do
          git show "$mb:$p" 2>/dev/null
        done | section)
  added=$(comm -23 <(printf '%s\n' "$new" | sort -u) <(printf '%s\n' "$old" | sort -u))
  [ -n "$added" ] || continue
  n=$(printf '%s\n' "$added" | wc -l)
  added_total=$((added_total + n))
  report+="  $f: ${n} 行(例: $(printf '%s\n' "$added" | head -n 1))"$'\n'
done < <(changed 'docs/exec-plans/*.md' | sort -u)

if [ "$added_total" -eq 0 ]; then
  echo "[behavior] 計画の「既存挙動の変更」: 足した箇条なし"
  exit 0
fi

specs=$(changed 'docs/product-specs/*.md' 'docs/design-docs/adr/*.md' \
  | grep -vE '^docs/product-specs/index\.md$|^docs/design-docs/adr/0000-' | sort -u)
if [ -z "$specs" ]; then
  echo "[behavior] 計画の「既存挙動の変更」に箇条を足したのに、同じ差分に docs/product-specs/ と docs/design-docs/adr/ の変更が無い:" >&2
  printf '%s' "$report" >&2
  echo "  → 画面・機能の仕様の変更なら docs/product-specs/ の「今の仕様」に、設計の決まりから外れる形なら ADR に、同じ PR で書く(ADR-0038)。" >&2
  echo "    凍結した図と食い違うなら、Issue「図とレイアウトの直し待ち」(#151)にも足す" >&2
  exit 1
fi
echo "[behavior] 計画の「既存挙動の変更」: 足した ${added_total} 行に対し、product-specs・ADR の変更あり($(printf '%s\n' "$specs" | wc -l) ファイル)"
exit 0
