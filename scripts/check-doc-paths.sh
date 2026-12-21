#!/usr/bin/env bash
# 計画・ADR にバッククォートで書いたファイルの場所が、作業ツリーにあるかを見る。make lint-repo から呼ばれる。
# 「説明・計画と中身の食い違い」(AGENTS.md §9)が 7 回くり返したため、見られる所だけ機械にした(2026-12-17 #148)。
# 見るのは、進行中の計画(docs/exec-plans/active/)と、基準(DOC_PATHS_BASE、無ければ ADR_BASE、無ければ origin/main)から足した・変えた計画と ADR。
# マージ済みの ADR は書き換えない決まり(ADR-0001)なので、昔の ADR・完了した計画の古い場所は見ない。
# マージ済みの ADR で状態の行だけを変えたもの(product-specs へ移した印など)も、本文を直せないので見ない(2026-12-21 #176)。
# 見るのは `backend/…`・`android/…`・`admin-web/…`・`docs/…`・`scripts/…`・`.github/…` で始まり拡張子のあるものだけ。
# 後ろの `:行` は外して見る。`*`・`<`・`{`・`$`・`NNNN` を含むものは型の説明とみなして見ない
# shellcheck disable=SC2016  # 文言の中のバッククォートは Markdown の囲みで、展開させない
set -u
cd "$(dirname "$0")/.." || exit 1
base=${DOC_PATHS_BASE:-${ADR_BASE:-origin/main}}  # CI は ADR の検査と同じ ADR_BASE を渡す
status=0

# 基準から変えた行が「- 状態:」の行だけなら真
status_only() {
  # 見出し(--- a/… と +++ b/…)は最初の @@ より前にだけあるので、@@ より後の行だけを見る
  ! git -c core.quotePath=false diff -U0 "$1" -- "$2" | awk '/^@@/ { h = 1; next } h && /^[-+]/' | grep -qvE '^[-+]- 状態:'
}

list() {
  git -c core.quotePath=false ls-files --cached --others --exclude-standard 'docs/exec-plans/active/*.md'
  if git rev-parse -q --verify "$base^{commit}" >/dev/null; then
    mb=$(git merge-base HEAD "$base") || return 0
    git -c core.quotePath=false diff --name-only --diff-filter=AM "$mb" -- 'docs/exec-plans/*.md' 'docs/design-docs/*.md' |
      while IFS= read -r f; do
        if [[ "$f" == docs/design-docs/adr/* ]] && git cat-file -e "$mb:$f" 2>/dev/null && status_only "$mb" "$f"; then
          continue
        fi
        printf '%s\n' "$f"
      done
    git -c core.quotePath=false ls-files --others --exclude-standard 'docs/exec-plans/*.md' 'docs/design-docs/*.md'
  else
    echo "[doc-paths] 基準 $base が無いので、足した・変えた計画と ADR は見ない(進行中の計画だけ見る)" >&2
  fi
}

re='^(backend|android|admin-web|docs|scripts|\.github)/[^[:space:]]*\.[A-Za-z0-9]+(:[0-9]+([-〜・,][0-9]+)*)?$'
while IFS= read -r f; do
  [ -f "$f" ] || continue
  while IFS= read -r m; do
    ln=${m%%:*}; tok=${m#*:}; tok=${tok//\`/}
    [[ "$tok" =~ $re ]] || continue
    case "$tok" in *'*'* | *'<'* | *'{'* | *'$'* | *NNNN*) continue ;; esac
    p=${tok%%:*}
    if [ ! -e "$p" ]; then
      echo "[doc-paths] $f:$ln: \`$p\` が無い。場所を今のものに直す(消したなら、消したと書く)" >&2
      status=1
    fi
  done < <(grep -noE '`[^`]+`' "$f")
done < <(list | sort -u)

[ "$status" -eq 0 ] && echo "[doc-paths] 計画・ADR に書いた場所: すべてある"
exit "$status"
