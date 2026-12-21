#!/usr/bin/env bash
# scripts/check-behavior-change.sh のテスト。make lint-repo から呼ばれる。
# 一時フォルダに小さな git リポジトリを作り、基準のコミットの上で計画・product-specs・ADR を書いて、通るべきものが通り、落ちるべきものが落ちるかを見る
set -u
cd "$(dirname "$0")/.." || exit 1
work=$(mktemp -d) || exit 1
[ -n "$work" ] || exit 1  # 空のまま進むと、下の片づけが / の直下を指す
P=docs/exec-plans
# 場面で作るファイル(片づけと場面ごとの戻しに使う)
made=("$P/active/new.md" "$P/completed/old.md" "docs/product-specs/x.md" "docs/product-specs/index.md"
  "docs/design-docs/adr/0002-y.md" "docs/design-docs/adr/0000-テンプレート.md")
# 作ったものだけを消す(フォルダごとの強制削除はしない。.git は git 自身の作ったものなので rm -r する)
# shellcheck disable=SC2329  # trap から呼ぶ
cleanup() {
  for m in "${made[@]}" "$P/active/old.md" "$P/README.md"; do rm -f "${work:?}/$m"; done
  rm -f "${work:?}/scripts/check-behavior-change.sh"
  rmdir "$work/scripts" "$work/$P/active" "$work/$P/completed" "$work/$P" "$work/docs/product-specs" \
    "$work/docs/design-docs/adr" "$work/docs/design-docs" "$work/docs" 2>/dev/null
  rm -rf "${work:?}/.git"; rmdir "$work"
}
trap cleanup EXIT
mkdir -p "$work/scripts" "$work/$P/active" "$work/$P/completed" "$work/docs/product-specs" "$work/docs/design-docs/adr"
cp scripts/check-behavior-change.sh "$work/scripts/"
g() { git -C "$work" -c user.name=t -c user.email=t@example.com "$@"; }
g init -q -b main || exit 1
# 基準: 「既存挙動の変更」に箇条がある進行中の計画、テンプレート、product-specs の索引
printf '# 計画: old\n\n## 既存挙動の変更と理由\n- 一覧へ移らず追加画面にとどまる\n\n## 完了条件\n- [ ] x\n' > "$work/$P/active/old.md"
printf '# 実行計画\n## 既存挙動の変更と理由\n- 例\n' > "$work/$P/README.md"
printf '# 製品仕様\n' > "$work/docs/product-specs/index.md"
g add -A && g commit -qm base || exit 1
g checkout -qb topic || exit 1

status=0
count=0
plan_with() {  # $1 = 書く計画、$2 = 「既存挙動の変更」の節の中身
  printf '# 計画: t\n\n## 既存挙動の変更と理由\n%s\n\n## 完了条件\n- [ ] x\n' "$2" > "$work/$1"
}
# $1 = 場面の名前、$2 = 期待(pass / fail)、$3 = 落ちるときに出るはずの文言。場面の準備は呼ぶ前に作業ツリーへ書く
expect() {
  count=$((count + 1))
  out=$(BEHAVIOR_BASE=main "$work/scripts/check-behavior-change.sh" 2>&1); rc=$?
  # 戻す: 基準のコミットに戻し、場面で作ったファイルを消す
  g reset -q --hard
  for m in "${made[@]}"; do [ -e "$work/$m" ] && ! g ls-files --error-unmatch "$m" >/dev/null 2>&1 && rm -f "${work:?}/$m"; done
  if [ "$2" = pass ] && [ "$rc" -ne 0 ]; then
    echo "[test-behavior] $1: 通るはずが落ちた: $out" >&2; status=1
  elif [ "$2" = fail ] && [ "$rc" -eq 0 ]; then
    echo "[test-behavior] $1: 落ちるはずが通った: $out" >&2; status=1
  elif [ "$2" = fail ]; then
    case "$out" in
      *"$3"*) ;;
      *) echo "[test-behavior] $1: 落ちたが「$3」が出ていない: $out" >&2; status=1 ;;
    esac
  fi
}

# 落ちる例
plan_with "$P/active/new.md" '- **ログアウト**: プロフィール画面からサイドナビへ移す'
expect '新しい計画に箇条、product-specs も ADR も無い' fail "$P/active/new.md: 1 行"
sed -i 's/^- 一覧へ移らず追加画面にとどまる$/&\n- 追加の申請の後は完了の帯を出す/' "$work/$P/active/old.md"
expect '基準にあった計画に箇条を足した' fail "$P/active/old.md: 1 行"
plan_with "$P/active/new.md" '- 列を外す'; printf '# 製品仕様\n- 状態を変えた\n' > "$work/docs/product-specs/index.md"
expect 'product-specs の索引だけ変えた' fail 'docs/product-specs/ と docs/design-docs/adr/ の変更が無い'
plan_with "$P/active/new.md" '- 列を外す'; printf '# テンプレート\n' > "$work/docs/design-docs/adr/0000-テンプレート.md"
expect 'ADR のテンプレートだけ変えた' fail 'docs/product-specs/ と docs/design-docs/adr/ の変更が無い'
# 通る例
plan_with "$P/active/new.md" '- 列を外す'; printf '# 仕様: x\n- 列を外す\n' > "$work/docs/product-specs/x.md"
expect 'product-specs も書いた' pass
plan_with "$P/active/new.md" '- 1 トランザクションにしない'; printf '# ADR-0002\n' > "$work/docs/design-docs/adr/0002-y.md"
expect '新しい ADR を書いた' pass
plan_with "$P/active/new.md" '- なし'
expect '「なし」だけ' pass
printf '# 計画: t\n\n## 完了条件\n- [ ] x\n' > "$work/$P/active/new.md"
expect '節が無い計画' pass
g mv "$P/active/old.md" "$P/completed/old.md"
expect '完了で completed/ へ移しただけ' pass
printf -- '- 図と違う\n' >> "$work/$P/README.md"
expect 'テンプレート(README)は見ない' pass

if [ "$status" -eq 0 ]; then echo "[test-behavior] $count 場面: すべて期待どおり"; fi
exit "$status"
