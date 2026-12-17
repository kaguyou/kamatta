#!/usr/bin/env bash
# 依存の向きを機械で確かめる(ARCHITECTURE.md §2)。make check から呼ばれる。
#
# 対象は backend/src/{domain,app,infra,entry}(ADR-0004)。android / admin-web は API 経由でしか backend を
# 使えない(ソースを import する手段がない)ので、ここでは見ない。
# Rust のソースを文字列で見るだけの簡易版。捕まえるもの:
#   - `use` 文(`pub use`・`pub(crate) use`、`;` まで複数行に渡るものも)に禁止された層の名前が出る
#   - `use` 以外の行に `crate::infra::X::new()` のようなフルパスが出る
# 見逃すもの: `super::super::infra`・`super::campus_map` のような相対パス、マクロが組み立てるパス。コメント(`//`)は見ない
# app どうしの import(`crate::app::` を app の中で使う)も落とす。ユースケースは domain だけに依存する(2026-12-17 #147)
#
# 違反が見つかったら、場所と直し方を標準エラーに出して終了コード 1 で終える。
set -u
cd "$(dirname "$0")/.." || exit 1

# 層ごとの「依存してはいけない層」(ARCHITECTURE.md §2 と一致させる)
forbidden_for() {
  case "$1" in
    domain) echo "app infra entry" ;;
    app)    echo "app infra entry" ;;
    infra)  echo "app entry" ;;
  esac
}

# 違反したときに、エージェントがそのまま直せるように直し方を返す($1 = 層、$2 = 依存してしまった層)
hint_for() {
  if [ "$1" = app ] && [ "$2" = app ]; then
    echo "app のユースケースは別のユースケースを import しない。2 画面以上で使う業務ルール(定数・型・関数)は domain に置き、両方から domain を見る"
    return
  fi
  case "$1" in
    domain) echo "domain は他の層を import しない。必要なものは domain に interface として定義し、実装は infra に置く" ;;
    app)    echo "app は domain だけに依存する。外部の具体は domain の interface で受け取り、entry で差し込む" ;;
    infra)  echo "infra は domain の interface を実装するだけ。app や entry を import しない" ;;
  esac
}

# 1 ファイルを読み、違反を「ファイル:行:禁止された層:内容」で出す
scan() {
  awk -v bads="$1" '
    BEGIN { nb = split(bads, B, " ") }
    FNR == 1 { inuse = 0 }
    {
      line = $0
      sub(/\/\/.*/, "", line)
      if (!inuse && line ~ /^[[:space:]]*(pub(\([^)]*\))?[[:space:]]+)?use[[:space:]]/) { inuse = 1; start = FNR; stmt = "" }
      if (inuse) {
        stmt = stmt " " line
        if (line ~ /;/) {
          gsub(/[[:space:]]+/, " ", stmt)
          for (i = 1; i <= nb; i++)
            if (stmt ~ ("[^[:alnum:]_]" B[i] "([^[:alnum:]_]|$)")) printf "%s:%d:%s:%s\n", FILENAME, start, B[i], stmt
          inuse = 0
        }
        next
      }
      for (i = 1; i <= nb; i++)
        if (line ~ ("crate::" B[i] "([^[:alnum:]_]|$)")) printf "%s:%d:%s:%s\n", FILENAME, FNR, B[i], line
    }' "$2"
}

status=0
for layer in domain app infra; do
  dir="backend/src/$layer"
  [ -d "$dir" ] || continue
  while IFS= read -r file; do
    while IFS=: read -r loc num bad content; do
      echo "[deps] ${loc}:${num}: ${layer} が ${bad} に依存している。$(hint_for "$layer" "$bad")(ARCHITECTURE.md §2)" >&2
      echo "       ${content}" >&2
      status=1
    done < <(scan "$(forbidden_for "$layer")" "$file")
  done < <(find "$dir" -name '*.rs' | sort)
done

if [ "$status" -eq 0 ]; then
  echo "[deps] 依存の向き: 違反なし"
fi
exit "$status"
