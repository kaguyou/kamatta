#!/usr/bin/env bash
# リポジトリ全体の lint(言語ごとの lint は Makefile の lint-backend / lint-admin-web / lint-android)。
# 対象: シェルの構文、settings.json、ワークフローの YAML、AGENTS.md の行数、サブプロジェクトの目次の有無、マイグレーションの表の RLS、
#       生成物(db-schema.md)の鮮度、ADR の本文の書き換え、ADR の状態と一覧の食い違い、README「構成」と AGENTS.md §3 と実物の一致、
#       負債台帳に行を足していないか、番号の無い Issue・PR への先送り(とそのテスト)、計画・ADR に書いた場所があるか、
#       計画の「既存挙動の変更」を product-specs・ADR にも書いたか、「過去の失敗」の ID と docs/failure-log/ の一致(とそれぞれのテスト)、
#       停止時フックのふるまい。
set -u
cd "$(dirname "$0")/.." || exit 1
status=0
fail() { echo "[lint] $*" >&2; status=1; }
# 検査に使う道具が無いとき。LINT_REQUIRE_TOOLS=1(check.yml の make check だけが立てる)なら落とす:
# 入れ忘れると、走ったかどうか分からないまま通るため。CI=true は使わない(@claude や文書点検の Actions でも立ち、
# そこには道具を入れていないので、停止時フックが直せない失敗で差し戻し続ける)。
# それ以外(手元・ほかの Actions)では目立つ形で言って飛ばす
missing_tool() {  # $1 = 何を検査できないか、$2 = 入れ方
  if [ "${LINT_REQUIRE_TOOLS:-}" = "1" ]; then fail "$1。CI では必ず回す: $2"
  else echo "[lint] !!! スキップ: $1(CI では回す)。入れるなら: $2 !!!" >&2; fi
}

checked=0
for f in scripts/*.sh .claude/hooks/*.sh; do
  [ -f "$f" ] || continue
  bash -n "$f" || fail "$f: シェルの構文エラー"
  # -x: source している scripts/find-python.sh の中まで追う
  if command -v shellcheck >/dev/null; then
    shellcheck -x "$f" || fail "$f: shellcheck の指摘"
    checked=$((checked + 1))
  fi
done
# 走ったことがログで分かるように、版と本数を出す
if command -v shellcheck >/dev/null; then
  echo "[lint] shellcheck $(shellcheck --version | sed -n 's/^version: //p'): ${checked} 本を検査した"
else
  missing_tool "shellcheck が無いのでシェルの静的検査をしていない" "docs/runbooks/windows.md(Ubuntu なら sudo apt install shellcheck)"
fi

# JSON・YAML・Python の検査は Python を使う。python3 が動かない環境(Windows など)では python / py -3 を探す。
# 道具が無いときは「ファイルが壊れている」と言わず、何を入れればよいかを言って失敗させる(ADR-0002: 黙って成功しない)
# shellcheck source=scripts/find-python.sh
. scripts/find-python.sh
have_py=0; have_yaml=0
if [ ${#PY[@]} -gt 0 ]; then
  have_py=1
  if "${PY[@]}" -c 'import yaml' >/dev/null 2>&1; then have_yaml=1
  else fail "PyYAML が無いので YAML を検査できない。入れる: ${PY[*]} -m pip install pyyaml(docs/runbooks/windows.md)"; fi
else
  fail "動く Python 3 が無いので JSON・YAML・Python を検査できない(python3 / python / py -3 を試した)。入れ方は docs/runbooks/windows.md"
fi

if [ "$have_py" -eq 1 ]; then
  "${PY[@]}" -m json.tool .claude/settings.json >/dev/null 2>&1 || fail ".claude/settings.json: JSON として読めない"
fi

if [ "$have_yaml" -eq 1 ]; then
  for f in .github/workflows/*.yml .github/dependabot.yml; do
    [ -f "$f" ] || continue
    "${PY[@]}" -c 'import sys, yaml; yaml.safe_load(open(sys.argv[1], encoding="utf-8"))' "$f" 2>/dev/null \
      || fail "$f: YAML として読めない"
  done
fi

lines=$(wc -l < AGENTS.md)
[ "$lines" -le 100 ] || fail "AGENTS.md が ${lines} 行ある。100 行以内にする"

for d in backend admin-web android backend/src/domain backend/src/app backend/src/infra backend/src/entry; do
  [ -d "$d" ] || continue
  [ -f "$d/AGENTS.md" ] || fail "$d/AGENTS.md が無い。サブフォルダには目次を置く(AGENTS.md §3)"
done

if [ "$have_py" -eq 1 ]; then
  "${PY[@]}" -m py_compile scripts/seqdiag/*.py scripts/*.py 2>/dev/null || fail "scripts/ の *.py: Python の構文エラー"
fi

# テーブル一覧・テーブルレイアウトが ER 図と合っているか(ER 図だけ直して、作り直しを忘れると落ちる)
if [ "$have_py" -eq 1 ]; then
  "${PY[@]}" scripts/gen-table-layout.py --check || status=1
fi

# 生成したクラス図の SVG で、日本語の文字がつぶれていないか(日本語フォントの無い環境で作ると幅が狭く測られる)
if [ "$have_py" -eq 1 ]; then
  "${PY[@]}" scripts/check-svg-text.py docs/generated/classdiag/*.svg || status=1
fi

# クラス図(PlantUML)の構文。jar が無ければ、手元では言って飛ばす(描画は make gen-classdiag)
PLANTUML_JAR="${PLANTUML_JAR:-$HOME/.local/share/plantuml/plantuml.jar}"
if [ -f "$PLANTUML_JAR" ]; then
  java -Djava.awt.headless=true -jar "$PLANTUML_JAR" -checkonly -charset UTF-8 docs/design-docs/classdiag/*.puml >/dev/null 2>&1 \
    || fail "docs/design-docs/classdiag/*.puml: PlantUML の構文エラー(java -jar $PLANTUML_JAR -checkonly で確認)"
else
  missing_tool "PlantUML が無いのでクラス図の構文を検査していない" "docs/design-docs/classdiag/README.md"
fi

# マイグレーションで作った表は、**同じファイルの中で** RLS を有効にしてあること(ADR-0036)。
# Supabase は public の表を Data API に出すので、忘れると URL と公開用の鍵だけで読み書きできる。
# 後のファイルで有効にする形は、間のファイルまでしか流していない DB で表が公開されるので認めない
# 表の名前は大文字小文字を区別せずに拾い、`(` が次の行にあっても拾う
for f in backend/migrations/*.sql; do
  [ -f "$f" ] || continue
  while IFS= read -r t; do
    [ -n "$t" ] || continue
    grep -qiE "^[[:space:]]*ALTER[[:space:]]+TABLE[[:space:]]+(public\.)?${t}[[:space:]]+ENABLE[[:space:]]+ROW[[:space:]]+LEVEL[[:space:]]+SECURITY[[:space:]]*;" "$f" \
      || fail "$f: 表 $t の RLS を同じファイルで有効にしていない。ALTER TABLE $t ENABLE ROW LEVEL SECURITY; を書く(ADR-0036)"
  done < <(sed -nE 's/^[[:space:]]*CREATE[[:space:]]+TABLE([[:space:]]+IF[[:space:]]+NOT[[:space:]]+EXISTS)?[[:space:]]+(public\.)?([A-Za-z_0-9]+).*/\3/Ip' "$f")
  if grep -qiE 'DISABLE[[:space:]]+ROW[[:space:]]+LEVEL[[:space:]]+SECURITY' "$f"; then fail "$f: RLS を無効にしている(ADR-0036)"; fi
done

# 生成物を手で直していないか・生成し忘れていないか。db-schema.md はマイグレーションから決まった形で作れるので比べる
# (Claude Code の禁止リストは、人や他のツールには効かない)
# --strip-trailing-cr: Windows(core.autocrlf=true)で CRLF で取り出しても、改行の違いだけでは落とさない
if ! diff -q --strip-trailing-cr <(./scripts/gen-db-schema.sh) docs/generated/db-schema.md >/dev/null 2>&1; then
  fail "docs/generated/db-schema.md がマイグレーションと合っていない。手で直さず make gen-docs を回す"
fi

# 文書のしくみ: 既存 ADR の本文を書き換えていないか、ADR の状態と一覧が合っているか(とその検査のテスト)、
# README「構成」と AGENTS.md §3 が実物と合っているか
./scripts/check-adr-immutable.sh || status=1
./scripts/check-adr-index.sh || status=1
./scripts/test-adr-index.sh || status=1
# 負債台帳はやめた(ADR-0055)。案内だけにして、表の行を足さない
if grep -qE '^[[:space:]]*[|]' docs/exec-plans/tech-debt-tracker.md 2>/dev/null; then
  fail "docs/exec-plans/tech-debt-tracker.md に表の行がある。台帳はやめた(ADR-0055)。後でやること・決めていないことは Issue に書く"
fi
# 番号の無い Issue・PR への先送り(ADR-0055)と、その検査のテスト
./scripts/check-issue-refs.sh || status=1
./scripts/test-issue-refs.sh || status=1
./scripts/check-structure.sh || status=1
# 依存の向きの検査(scripts/check-deps.sh。本体は make deps が回す)のテスト
./scripts/test-deps.sh || status=1
# 計画・ADR に書いたファイルの場所があるか(AGENTS.md §9「説明・計画と中身の食い違い」のうち機械で見られる所)と、そのテスト
./scripts/check-doc-paths.sh || status=1
./scripts/test-doc-paths.sh || status=1
# 計画の「既存挙動の変更」に足した箇条が、同じ差分で product-specs か ADR にも書かれているか(AGENTS.md §9 から機械にした)と、そのテスト
./scripts/check-behavior-change.sh || status=1
./scripts/test-behavior-change.sh || status=1
# 「過去の失敗」の行の ID と、起きた記録のフォルダ docs/failure-log/ が合っているか(ADR-0120)と、そのテスト
./scripts/check-failure-log.sh || status=1
./scripts/test-failure-log.sh || status=1
# 画面に置いた上限(MAX_…)が、backend か ADR にあるか(業務ルールは backend: ARCHITECTURE.md §2・ADR-0109)と、そのテスト
./scripts/check-client-limits.sh || status=1
./scripts/test-client-limits.sh || status=1

# 停止時フックのふるまい(検査が落ちていれば差し戻す、飛ばした知らせは 1 セッションに 1 回)。
# 仮の git と make で動かすので、本物の検査は回らない
./scripts/test-on-stop.sh || status=1

[ "$status" -eq 0 ] && echo "[lint] リポジトリ全体: 問題なし"
exit "$status"
