#!/usr/bin/env bash
# 後でやること・決めていないことを、番号の無い先送りで書いていないかを見る。make lint-repo から呼ばれる。
# 番号つきの Issue(ADR-0055)か PR に書くのが決まり。「Issue を作るときに入れる」「別の PR で入れる」のような
# 書き方は、誰も作らずに忘れられる(AGENTS.md §9。2026-12-17 #143 で同じ PR の中でくり返し、#144 で PR への先送りが出た)。
# 4 つ目は、番号はあるが「#N に足す項目」「(#N に足す)」のように、まだ Issue に足していない書き方。
# 足したつもりで Issue に無いまま残る(AGENTS.md §9。2026-12-17 S6、2026-12-21 #173)。Issue に足してから「#N に足した」と書く。
# 見るのは決まった言い回しだけ(下の 4 つ)。docs/references/ は届いた資料の写しなので見ない
set -u
cd "$(dirname "$0")/.." || exit 1
status=0

files() { git -c core.quotePath=false ls-files -z --cached --others --exclude-standard '*.md' ':!docs/references/**'; }

# 1. Issue への先送りで、番号が無いもの
issue_pat='Issue ?(を作るときに|はまだ作っていない|をまだ作っていない|に入れる)'
# 2. 別の PR への先送りで、番号が無いもの(「同じ PR で」「この PR で」は先送りではないので見ない)
pr_pat='(の|別の|次の|後の|あとの) ?PR ?で(入れる|足す|やる|直す|決める|作る)'
# 3. 「別に決める」「後で決める」で言い切る先送り(2026-12-21 #174 で 2 回目。「別に決める必要がある」のような説明は見ない)
later_pat='(別に|後で|あとで)決める([)）]|。|、|$)'
# 4. 番号つきの Issue に「これから足す」書き方。後ろに「項目・予定・つもり」か閉じかっこが続くものだけを見る
#   (「仮なら #149 に足す。」のような決まりの文は見ない)
todo_pat='#[0-9]+ ?(に|へ)(足す|入れる|書く|追加する) ?(項目|予定|つもり|[)）])'

if hits=$(files | xargs -0 grep -nE "$issue_pat"); then
  echo "[issue-refs] 番号の無い Issue への先送りがある。Issue を作って #番号で書く(ADR-0055):" >&2
  printf '%s\n' "$hits" >&2
  status=1
fi
# 行に #番号 があれば、その PR を指しているとみなす
if hits=$(files | xargs -0 grep -nE "$pr_pat" | grep -vE '#[0-9]+'); then
  echo "[issue-refs] 番号の無い PR への先送りがある。PR の番号(#番号)で書く:" >&2
  printf '%s\n' "$hits" >&2
  status=1
fi

if hits=$(files | xargs -0 grep -nE "$later_pat" | grep -vE '#[0-9]+'); then
  echo "[issue-refs] 番号の無い「別に決める」がある。Issue に足して #番号で書く(ADR-0055):" >&2
  printf '%s\n' "$hits" >&2
  status=1
fi

if hits=$(files | xargs -0 grep -nE "$todo_pat"); then
  echo "[issue-refs] Issue にまだ足していない書き方(「#N に足す項目」など)がある。Issue に足し、gh issue view N で項目があるのを見てから「#N に足した」と書く:" >&2
  printf '%s\n' "$hits" >&2
  status=1
fi

[ "$status" -eq 0 ] && echo "[issue-refs] 番号の無い先送り: なし"
exit "$status"
