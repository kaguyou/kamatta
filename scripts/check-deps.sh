#!/usr/bin/env bash
# 依存の向きを機械で確かめる(ARCHITECTURE.md §2)。make check から呼ばれる。
#
# 対象は backend/src/{domain,app,infra,entry}(ADR-0004)。android / admin-web は API 経由でしか backend を
# 使えない(ソースを import する手段がない)ので、ここでは見ない。
# Rust の `use` 行を文字列で見るだけの簡易版。`use crate::infra::...` のような行を捕まえる。
# 見逃すもの: 関数の中のフルパス参照(crate::infra::X::new())。厳しくしたいときは cargo-modules 等を併用する
#
# 違反が見つかったら、場所と直し方を標準エラーに出して終了コード 1 で終える。
set -u
cd "$(dirname "$0")/.." || exit 1

# 層ごとの「依存してはいけない層」(ARCHITECTURE.md §2 と一致させる)
forbidden_for() {
  case "$1" in
    domain) echo "app infra entry" ;;
    app)    echo "infra entry" ;;
    infra)  echo "app entry" ;;
  esac
}

# 違反したときに、エージェントがそのまま直せるように直し方を返す
hint_for() {
  case "$1" in
    domain) echo "domain は他の層を import しない。必要なものは domain に interface として定義し、実装は infra に置く" ;;
    app)    echo "app は domain だけに依存する。外部の具体は domain の interface で受け取り、entry で差し込む" ;;
    infra)  echo "infra は domain の interface を実装するだけ。app や entry を import しない" ;;
  esac
}

status=0
for layer in domain app infra; do
  dir="backend/src/$layer"
  [ -d "$dir" ] || continue
  for bad in $(forbidden_for "$layer"); do
    # `use` 行で、禁止された層の名前が単語として現れるもの(infra_x のような別名は拾わない)
    while IFS=: read -r loc num content; do
      echo "[deps] ${loc}:${num}: ${layer} が ${bad} に依存している。$(hint_for "$layer")(ARCHITECTURE.md §2)" >&2
      echo "       ${content}" >&2
      status=1
    done < <(grep -rnE --include='*.rs' "^[[:space:]]*use[[:space:]].*[^[:alnum:]_]${bad}([^[:alnum:]_]|$)" "$dir" 2>/dev/null)
  done
done

if [ "$status" -eq 0 ]; then
  echo "[deps] 依存の向き: 違反なし"
fi
exit "$status"
