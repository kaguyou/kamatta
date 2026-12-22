#!/usr/bin/env bash
# 計画・ADR にバッククォートで書いたファイルの場所が、作業ツリーにあるかを見る。make lint-repo から呼ばれる。
# 「説明・計画と中身の食い違い」(AGENTS.md §9)が 7 回くり返したため、見られる所だけ機械にした(2026-12-17 #148)。
# 見るのは、進行中の計画(docs/exec-plans/active/)と、基準(DOC_PATHS_BASE、無ければ ADR_BASE、無ければ origin/main)から足した・変えた計画と ADR。
# マージ済みの ADR は書き換えない決まり(ADR-0001)なので、昔の ADR・完了した計画の古い場所は見ない。
# マージ済みの ADR で状態の行だけを変えたもの(product-specs へ移した印など)も、本文を直せないので見ない(2026-12-21 #176)。
# 見るのは `backend/…`・`android/…`・`admin-web/…`・`docs/…`・`scripts/…`・`.github/…` で始まり拡張子のあるものだけ。
# 後ろの `:行` は外して見る。`*`・`<`・`{`・`$`・`NNNN` を含むものは型の説明とみなして見ない
# 後半(2.)は、差分にあるのに計画・ADR の「変わるファイル」に無いファイルを見る(2026-12-21 #173)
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

# ---- 2. 差分にあるのに「変わるファイル」に書いていないもの(2026-12-21 #173。§9 の 1 行目が 8 回くり返したため) ----
# この差分で足した ADR と、足した・変えた計画のうち「変わるファイル」の一覧を持つものを集め、
# 差分の各ファイル(消したものは除く)が、一覧のどれか(ファイル・親フォルダ・`*` の型)に当たるかを見る。
# 一覧の書き方は 2 つ: 見出し「## 変わるファイル」の下の行(計画)と、「- 変わるファイル・文書: …」の行とその下の字下げした行(ADR)。
# 一覧を持つ計画・ADR がこの差分に 1 つも無ければ見ない(小さな直しの PR に一覧を求めない)。
# 比べる相手と浅い履歴の扱いは check-adr-immutable.sh に揃える。作業ツリー(まだコミットしていない変更と新しいファイル)も見る
cbase=${DOC_PATHS_BASE:-${ADR_BASE:-}}
case "$cbase" in *[!0]*) ;; *) cbase="" ;; esac  # 空、または 0000…(新しいブランチの push)は無いものとして扱う
explicit=$cbase
cmb=""
if [ -n "$cbase" ] && ! git cat-file -e "${cbase}^{commit}" 2>/dev/null; then
  echo "[doc-paths] 比べる相手 ${cbase} が手元に無い(履歴が浅い)。CI では actions/checkout に fetch-depth: 0 が要る" >&2
  exit 1
fi
[ -n "$cbase" ] || cbase=$(git rev-parse --verify -q origin/main 2>/dev/null || true)
if [ -z "$cbase" ]; then
  echo "WARNING: origin/main が無いので「変わるファイル」の漏れを検査していない(git fetch origin main で直る)" >&2
elif ! cmb=$(git merge-base "$cbase" HEAD 2>/dev/null); then
  if [ -n "$explicit" ]; then
    echo "[doc-paths] ${cbase} との分岐点が取れない(履歴が浅い)。CI では actions/checkout に fetch-depth: 0 が要る" >&2
    exit 1
  fi
  echo "WARNING: ${cbase} との分岐点が取れない(履歴が浅い)ので「変わるファイル」の漏れを検査していない" >&2
  cmb=""
fi

if [ -n "$cmb" ]; then
  changed() {  # 差分のファイル(消したものは除く)と、まだ git に足していない新しいファイル
    git -c core.quotePath=false diff --name-only --diff-filter=d "$cmb"
    git -c core.quotePath=false ls-files --others --exclude-standard
  }
  docs() {  # この差分で足した ADR と、足した・変えた計画(テンプレの README は除く)
    git -c core.quotePath=false diff --name-only --diff-filter=A "$cmb" -- 'docs/design-docs/adr/*.md'
    git -c core.quotePath=false diff --name-only --diff-filter=AMR "$cmb" -- 'docs/exec-plans/active/*.md' 'docs/exec-plans/completed/*.md'
    git -c core.quotePath=false ls-files --others --exclude-standard 'docs/design-docs/adr/*.md' \
      'docs/exec-plans/active/*.md' 'docs/exec-plans/completed/*.md'
  }
  listed=()
  listing_docs=()
  while IFS= read -r d; do
    [ -f "$d" ] || continue
    toks=$(awk '
      /^#+[[:space:]]/ { insec = ($0 ~ /変わるファイル/); cont = 0; next }
      insec { print; next }
      /変わるファイル/ { print; cont = 1; next }
      cont && /^[[:space:]]+[-*]/ { print; next }
      { cont = 0 }
    ' "$d" | grep -oE '`[^`]+`' | tr -d '`')
    [ -n "$toks" ] || continue
    listing_docs+=("$d")
    while IFS= read -r t; do listed+=("${t%%:*}"); done <<< "$toks"
  done < <(docs | sort -u)

  # この差分で足した計画のうち、テンプレどおり(「## 完了条件」がある)なのに一覧が無いもの(2026-12-21 #174。
  # 一覧が無いと下の漏れの検査が飛ばされ、§9 の 1 行目が 11 回目になった)
  no_list=()
  while IFS= read -r d; do
    [ -f "$d" ] || continue
    grep -qE '^##[[:space:]]+完了条件' "$d" || continue
    grep -qE '^##[[:space:]]+変わるファイル' "$d" || no_list+=("$d")
  done < <({
    git -c core.quotePath=false diff --name-only --diff-filter=A "$cmb" -- 'docs/exec-plans/active/*.md' 'docs/exec-plans/completed/*.md'
    git -c core.quotePath=false ls-files --others --exclude-standard 'docs/exec-plans/active/*.md' 'docs/exec-plans/completed/*.md'
  } | sort -u)
  if [ "${#no_list[@]}" -gt 0 ]; then
    echo "[doc-paths] 足した計画に「## 変わるファイル」が無い(${#no_list[@]} 件)。差分のファイルを一覧にする(docs/exec-plans/README.md のテンプレ、AGENTS.md §9):" >&2
    printf '  %s\n' "${no_list[@]}" >&2
    status=1
  fi

  if [ "${#listing_docs[@]}" -eq 0 ]; then
    echo "[doc-paths] 変わるファイル: この差分で足した・変えた計画・ADR に一覧が無いので見ない"
  else
    missing=()
    while IFS= read -r f; do
      [ -n "$f" ] || continue
      case "$f" in
        # 計画・ADR 自身(一覧を書く側)。ADR の索引 docs/design-docs/index.md は、ADR を足しても変わらなくなったので見る(ADR-0120)
        docs/exec-plans/* | docs/design-docs/adr/*) continue ;;
        # 目次と AI 向けの指示(構造が変わるたびに直す決まり: AGENTS.md §4-5。作業の中身ではない)
        AGENTS.md | */AGENTS.md | CLAUDE.md | */CLAUDE.md | README.md) continue ;;
        # make gen-docs の生成物(元のマイグレーション・図を書けば足りる)
        docs/generated/*) continue ;;
      esac
      hit=0
      for t in "${listed[@]}"; do
        # shellcheck disable=SC2053  # 一覧の `*` は型として当てる
        if [[ "$f" == $t ]] || [[ "$f" == "${t%/}"/* ]]; then hit=1; break; fi
      done
      [ "$hit" -eq 1 ] || missing+=("$f")
    done < <(changed | sort -u)
    if [ "${#missing[@]}" -gt 0 ]; then
      echo "[doc-paths] 差分にあるのに「変わるファイル」に無い(${#missing[@]} 件)。${listing_docs[*]} の一覧に、ファイルか親フォルダを足す(AGENTS.md §9):" >&2
      printf '  %s\n' "${missing[@]}" >&2
      status=1
    else
      echo "[doc-paths] 変わるファイル: 差分のファイルはすべて一覧にある(${listing_docs[*]})"
    fi
  fi
fi

exit "$status"
