# 計画: shellcheck を CI で必ず回す

- 日付: 2026-12-12
- 関係する ADR / 仕様: ADR-0002(CI は手元と同じ make check)、ADR-0041(停止時フック)
- 見積り: 1 時間

## 目的(1 行)
CI で shellcheck が走ったかどうか分からない状態をなくし、道具が無いときの扱いを「CI では落とす、手元では言って飛ばす」にそろえる。

## 背景
- `scripts/lint-repo.sh` は shellcheck が無いと、何も言わずに飛ばしていた。`check.yml` は shellcheck を入れていないので、
  CI のランナーに最初から入っているかどうかで、走るかどうかが決まっていた。ログにも走ったかどうかが残らない
- 外部のレビュー(2026-12-12)で、道具が無いときの扱いが不揃いだと指摘された: shellcheck は黙って飛ばす、PlantUML は警告して飛ばす、Python は落とす
- PR #105 の本文に「shellcheck は CI の make lint-repo が回す」と書いたが、確かめられていなかった。
  手元で shellcheck v0.12.0 を取ってきて、main(#105 のマージ後)の全スクリプトにかけたら指摘は 0 件だった

## 完了条件(チェックできる形で)
- [x] CI は版とハッシュを固定した shellcheck を入れる(PlantUML と同じやり方)
- [x] `lint-repo.sh` は shellcheck を回したら、版と本数を 1 行出す(ログで走ったと分かる)
- [x] shellcheck・PlantUML が無いとき: check.yml の make check(環境変数 `LINT_REQUIRE_TOOLS=1`)では落とす。手元では「スキップ」と目立つ形で言って飛ばす
- [x] 手で確かめる: shellcheck の無い PATH で `make lint-repo` は警告して通り、`LINT_REQUIRE_TOOLS=1` を付けると落ちる。ある PATH では版と本数が出る
- [x] PR の CI のログに、shellcheck の版と本数の行が出る(#108 の CI: ハッシュの確認 OK、「shellcheck 0.12.0: 9 本を検査した」)
- [x] 文書更新: README「Windows で動かす」(道具が無いときの扱い)

## やらないこと(範囲外)
- 手元で shellcheck を自動で取ってくる仕組み
- 停止時フックで「shellcheck を飛ばした」を知らせること(負債台帳に書く)
- Python が無いときの扱い(今のまま、手元でも落とす)

## 手順
1. check.yml: PlantUML の手順の隣に、shellcheck v0.12.0 を入れる手順を足す(sha256 を確かめ、`$GITHUB_PATH` に足す)
2. lint-repo.sh: 道具が無いときの関数を 1 つ作り、shellcheck と PlantUML で使う。回したら版と本数を出す
3. README と負債台帳を直す

## 検証方法
- 手元: shellcheck の有る PATH / 無い PATH × `LINT_REQUIRE_TOOLS=1` の有無 の 4 通りで `make lint-repo`(`CI=true` だけでは落ちないことも)
- `make check`
- PR の CI のログで、shellcheck の行を見る

## 確かめた結果(2026-12-12、手元)
| shellcheck | LINT_REQUIRE_TOOLS | lint-repo |
|---|---|---|
| 無い | 無し | 0。「スキップ: shellcheck が無いので…」と出る |
| 無い | 1 | 1。「CI では必ず回す」と言って落ちる |
| 有る(v0.12.0) | 無し / 1 | 0。「shellcheck 0.12.0: 9 本を検査した」と出る |

- PlantUML の jar を無い場所に向けると、変数無しは 0(スキップと出る)、1 は 1
- わざと SC2086 の違反を入れたスクリプトを置くと、lint-repo は落ちる(確かめた後に消した)
- `make check`: 通った(android/ の lint とテストは、手元に Android SDK が無いので飛ばした)

## 振り返り(完了時に書く)
- 見積りとの差: 見積りどおり(1 時間以内)
- 気づいたこと: CI のランナーに入っている道具に頼ると、入っていない日に黙って検査が消える。使う道具は CI で版を固定して入れる
- 残した負債: 手元で shellcheck を飛ばしたことを停止時フックが知らせない。shellcheck のハッシュは配布元が出していないので、取ってきた物から計算した → tech-debt-tracker.md に転記した

## PR の自動レビューへの対応(#108)
- 落とす判定を `CI=true` にしていたが、`CI=true` は @claude(claude.yml)と文書点検(doc-gardening.yml)の Actions でも立つ。
  そこには PlantUML を入れていないので、停止時フックの `make lint-repo` が毎回落ち、エージェントに直せない差し戻しが続くところだった
  → 専用の変数 `LINT_REQUIRE_TOOLS=1` にし、check.yml の make check でだけ立てる
