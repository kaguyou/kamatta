#!/usr/bin/env bash
# リポジトリ全体の lint(言語ごとの lint は Makefile の lint-backend / lint-admin-web / lint-android)。
# 対象: シェルの構文、settings.json、ワークフローの YAML、AGENTS.md の行数、サブプロジェクトの目次の有無。
set -u
cd "$(dirname "$0")/.." || exit 1
status=0
fail() { echo "[lint] $*" >&2; status=1; }

for f in scripts/*.sh .claude/hooks/*.sh; do
  [ -f "$f" ] || continue
  bash -n "$f" || fail "$f: シェルの構文エラー"
  if command -v shellcheck >/dev/null; then shellcheck "$f" || fail "$f: shellcheck の指摘"; fi
done

python3 -m json.tool .claude/settings.json >/dev/null 2>&1 || fail ".claude/settings.json: JSON として読めない"

for f in .github/workflows/*.yml .github/dependabot.yml; do
  [ -f "$f" ] || continue
  python3 -c 'import sys, yaml; yaml.safe_load(open(sys.argv[1], encoding="utf-8"))' "$f" 2>/dev/null \
    || fail "$f: YAML として読めない"
done

lines=$(wc -l < AGENTS.md)
[ "$lines" -le 100 ] || fail "AGENTS.md が ${lines} 行ある。100 行以内にする"

for d in backend admin-web android backend/src/domain backend/src/app backend/src/infra backend/src/entry; do
  [ -d "$d" ] || continue
  [ -f "$d/AGENTS.md" ] || fail "$d/AGENTS.md が無い。サブフォルダには目次を置く(AGENTS.md §3)"
done

python3 -m py_compile scripts/seqdiag/*.py 2>/dev/null || fail "scripts/seqdiag/*.py: Python の構文エラー"

# クラス図(PlantUML)の構文。jar が無ければ大きく警告して飛ばす(描画は make gen-classdiag)
PLANTUML_JAR="${PLANTUML_JAR:-$HOME/.local/share/plantuml/plantuml.jar}"
if [ -f "$PLANTUML_JAR" ]; then
  java -Djava.awt.headless=true -jar "$PLANTUML_JAR" -checkonly -charset UTF-8 docs/design-docs/classdiag/*.puml >/dev/null 2>&1 \
    || fail "docs/design-docs/classdiag/*.puml: PlantUML の構文エラー(java -jar $PLANTUML_JAR -checkonly で確認)"
else
  echo "WARNING: PlantUML が無いのでクラス図の構文を検査しない(docs/design-docs/classdiag/README.md)" >&2
fi

[ "$status" -eq 0 ] && echo "[lint] リポジトリ全体: 問題なし"
exit "$status"
