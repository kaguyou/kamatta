# AGENTS.md — このリポジトリの目次

> どの AI ツール(Claude Code / Codex / Cursor / agy など)も最初にこのファイルを読む。
> 本文は書かない。**どこに何があるか**と**守るべき最小ルール**だけ。100 行以内に保つ。

## 1. このリポジトリは何か
- 目的: kamatta — 学内限定の交流 SNS。本学の学生が他学部・他学年と知り合い、投稿・イベント・施設状況を共有するためのもの
- 現在の段階: 開発中(骨組みと検査が揃った状態。業務機能はこれから。シーケンス図は 2026-12-08 に凍結: ADR-0035)
- 全体像: [ARCHITECTURE.md](ARCHITECTURE.md)。スタックは ADR-0003(Rust / Kotlin / TypeScript)、置き場所は ADR-0005(Cloud Run + Supabase)

## 2. 最初に読む順番
1. この AGENTS.md
2. [ARCHITECTURE.md](ARCHITECTURE.md) — 地図と依存の向き
3. [docs/design-docs/core-beliefs.md](docs/design-docs/core-beliefs.md) — 判断の基準
4. 触るサブフォルダの `AGENTS.md`(`backend/` `android/` `admin-web/`)
5. 作業に関係する `docs/exec-plans/active/` の計画と、画面のシーケンス図 `docs/references/seqdiag/`

## 3. 置き場所の地図
| 置き場所 | 中身 | 書き換えてよいか |
|---|---|---|
| `AGENTS.md` / `CLAUDE.md` | 目次と AI 向け指示 | 構造が変わったときのみ |
| `ARCHITECTURE.md` | 全体の地図・依存の向き | 境界が変わったときのみ |
| `backend/` | Rust の API サーバ(axum)。層は `src/{entry,app,domain,infra}` | 通常の作業 |
| `android/` | Kotlin のスマホアプリ(Compose Multiplatform に移行済み: ADR-0032・ADR-0057。`shared/`・`androidApp/`・`iosApp/`)。利用者向け 23 画面 | 通常の作業 |
| `admin-web/` | TypeScript の管理者向け Web(Vite + React)。管理者向け 15 画面 | 通常の作業 |
| `docs/design-docs/` | 設計文書、信条、ADR、クラス図(`classdiag/`)、ER 図(`er-diagram.md`)、日付つきのレビュー(`reviews/`) | ADR は追記のみ。書き換えてよいのは状態の行だけ(`make lint-repo` が見る) |
| `docs/exec-plans/` | 実行計画(active / completed)。後でやること・決めていないことは Issue に書く(ADR-0055) | 作業ごとに更新 |
| `docs/product-specs/` | 画面一覧と、領域ごとの「今の仕様」(最新の仕様の決定。図より新しい) | 仕様が決まった・変わったとき(書き換える) |
| `docs/references/` | 外から写した資料: 要件定義書・シーケンス図 42 枚(`seqdiag/`、**機械生成**)・Android のレイアウト XML(`android-layout/`) | 写しは追加のみ・手で直さない。seqdiag/ は `make gen-seqdiag` |
| `docs/runbooks/` | 自分たちで更新する手順書(GCP の準備、Supabase の癖、Windows の準備) | 手順や設定が変わったとき(書き換える) |
| `docs/generated/` | 自動生成物(DB スキーマ、テーブル一覧・レイアウト、クラス図の SVG) | **手で触らない**。`make gen-docs` |
| `docs/QUALITY_SCORE.md` | 領域ごとの品質点数 | リリースごと |
| `docs/SECURITY.md` `docs/RELIABILITY.md` | 横断の約束 | 変更時にレビュー必須 |
| `.claude/` | 権限・フック・スキル・エージェント・コマンド | 手順を繰り返したら skill 化 |
| `.github/` | CI(`make check`・`ios.yml`)、CD(`deploy.yml`)、@claude、PR の自動レビュー、週 1 の文書点検。マージは人 | 検査を足したとき |
| `backend/Dockerfile` `compose.yaml` | 本番コンテナ(Cloud Run)とローカル DB(PostgreSQL 17)。本番 DB は Supabase(ADR-0005) | 構成が変わったとき |
| `scripts/` | 検査・生成のスクリプト(一覧は README「構成」) | 機械で防ぐ検査を足すとき。README「構成」も直す |

## 4. 作業の基本ループ
1. **計画を書く**: `docs/exec-plans/active/YYYY-MM-DD-<題名>.md`(テンプレは `docs/exec-plans/README.md`)
2. **実装する**: 計画の「完了条件」を満たすまで。範囲外は触らない。画面の挙動は `docs/references/seqdiag/sdNN-*.md` に従う。product-specs と食い違うところは product-specs が新しい(ADR-0038)
3. **確かめる**: `make check` を回し、**全部通るまで直す**。テストを消したり、通るように書き換えたりしない。
   終えるときは実行結果を見せる(停止時フックは変わった部分の検査を回して差し戻す。全体は CI: ADR-0041)
4. **記録する**: 技術判断は ADR、仕様の決定は product-specs、後でやること・決めていないことは Issue、計画は `completed/` へ移動
5. **目次を直す**: 構造が変わったら AGENTS.md / ARCHITECTURE.md / README.md の「構成」を更新

## 5. 守ること(最小)
- `docs/generated/` と `docs/references/seqdiag/` は編集禁止。生成元(マイグレーション / PDF)を直して再生成する
- **技術・設計の判断は ADR、画面・機能の仕様の決定は `docs/product-specs/`(書き換える)、議論は issue**(ADR-0038)。チャットの中だけで決めない。ADR は状態を「採用」で書き、人がマージしたら決まり(ADR-0054)
- 既存の挙動を変える変更は、計画ファイルに理由を書いてから
- 秘密情報(鍵・トークン・個人情報)はコミットしない。`.env` はテンプレ(`.env.example`)のみ。Supabase の service role 鍵はアプリに埋め込まない
- 依存の向きは [ARCHITECTURE.md](ARCHITECTURE.md) §依存の向き に従う。逆流させない
- 指示された範囲の外のコード(テストの期待値など)は触らない
- シーケンス図は**凍結済み**(ADR-0035)。図と矛盾する実装が必要なら、実装を曲げずに図の修正点を計画ファイルに書き、記録してから図を直す(技術・設計の変更は ADR、仕様の変更は product-specs。ADR-0038)

## 6. コマンド
```bash
make check          # 完了の判定はこれ 1 本(lint → 依存の向き → テスト。3 サブプロジェクト全部)
make setup          # 初期セットアップ(cargo fetch / npm ci / Android SDK の場所)
make test           # テスト(test-backend / test-db / test-admin-web / test-android を個別にも呼べる。test-db はマイグレーションと制約)
make lint           # lint + 型検査(lint-repo / lint-backend / lint-admin-web / lint-android)
make deps           # 依存の向き(scripts/check-deps.sh、backend/src の 4 層)
make gen-docs       # docs/generated/(DB スキーマ、テーブル一覧・レイアウト、クラス図 SVG)と docs/references/seqdiag/ を再生成
make gen-seqdiag SEQDIAG_PDF=<PDF>   # シーケンス図の写しだけ作り直す
make run-backend    # API を :8080 で起動。run-admin-web(Vite :5173)、run-android(installDebug)もある
make db-up          # ローカル PostgreSQL(compose.yaml)。db-down で停止。本番は Supabase
make container-build  # 本番と同じコンテナを作る。デプロイは main への push(deploy.yml)
```

## 7. 用語
| 用語 | 意味 |
|---|---|
| ADR | Architecture Decision Record。技術・設計の判断 1 件 1 ファイル(仕様の決定は含めない) |
| exec-plan | 1 作業単位の実行計画。完了条件つき |
| 【検討】 | 決めていないことを書く Issue の題名の頭(ラベル question)。決まったら ADR か product-specs に書く(ADR-0055) |
| 【失敗ログ】 | PR の自動レビューが「ほかの PR でも起きうる型」と見た指摘の印。直すときに §9 に 1 行足す(ADR-0056) |
| sdNN | シーケンス図の番号(画面 1 枚 = 1 図)。sd01〜23 利用者、sd24〜38 管理者、sd39〜41 共通、sd42 定期実行(サーバー側) |
| DM | 図の中の「データ管理」オブジェクト(○○DM)。実装では infra のリポジトリに対応する |

## 8. 困ったら
- 判断に迷う → `docs/design-docs/core-beliefs.md`
- 仕様が不明 → 上から優先: `docs/product-specs/` の「今の仕様」(最新の決定)> `seqdiag/`(挙動)> `classdiag/`(データと API)・`er-diagram.md`(表)。
  決めていないことは【検討】の Issue、図の直し待ちは Issue「図とレイアウトの直し待ち」。要件定義書は根拠にしない。なければ **質問して止まる**
- ツールの使い方 → `.claude/skills/`、外部サービスの手順と癖は `docs/runbooks/`

## 9. 過去の失敗(ミスのたびに 1 行)
- 書き方: 「何をしてしまった(日付 PR)→ 代わりにどうする」を 1 行。PR の自動レビューが【失敗ログ】と付けた指摘と、人に言われたミスを足す(ADR-0056)
- 同じ型がまた起きたら、その行に日付と PR を足す。2 つ目が付いたら、その PR で lint・テスト・`scripts/` の検査にして行を消す。機械では見られない型は、確かめ方を行に書いて残す
- 特定の分野だけの話は、その置き場所へ移す(外部サービスや API の癖 → `docs/runbooks/`、設計の失敗 → ADR)
- 10 行を超えたら、機械化できるものを洗い出す
- backend だけの失敗は backend/AGENTS.md「過去の失敗」、android だけの失敗は android/AGENTS.md「過去の失敗」に書く(同じ書き方)

- PR の説明・計画・ADR の「変わるファイル」や確かめた結果と、中身が合っていなかった(2026-12-12 #112、2026-12-14 #111、2026-12-16 #123、2026-12-17 #128、2026-12-17 #143、2026-12-17 #144、2026-12-17 #148、2026-12-17 S4、2026-12-21 #172、2026-12-21 #173、2026-12-21 #174、2026-12-21 #176)→ 計画に「## 変わるファイル」を書く。差分にあるのに、その PR で足した ADR・足した/変えた計画の「変わるファイル」に(ファイルか親フォルダで)無いものと、書いた場所が無いもの、テンプレで足した計画に「## 変わるファイル」が無いものは scripts/check-doc-paths.sh が落とす。PR の説明との突き合わせ・ADR の一覧がその決定のファイルを含むか(計画の広いフォルダで通ってしまう)・確かめた結果は機械では見られない: push のたびに `git diff --stat origin/<宛先>...HEAD`(PR を重ねているときは宛先のブランチ)と PR の説明・ADR を 1 行ずつ突き合わせ、計画の [x] は実際に通った結果を見てから付け、PR の「確認したこと」に同じ結果(実行の URL など)があるかも見る。Issue を作ったら、同じ push で計画・ADR・AGENTS.md・PR の説明の先送りの書き方を `git grep` して番号に置き換える。番号の無い先送りのうち、決まった言い回し(一覧は scripts/check-issue-refs.sh)は `make lint-repo` が落とす
- `scripts/` に検査を足したのに、落ちる例と通る例のテストを足さなかった(2026-12-17 #143)/ 対象の取り出し方が今の名前の一部しか拾わず、ほかの名前が抜けた(2026-12-21 #176)→ 検査を足すときは `scripts/test-*.sh` に、違反する例と通る例を 1 つずつ足し、`make lint-repo` から呼ぶ。対象は広めの正規表現で `git grep` して数え、拾うもの・拾わないものを PR に書く(機械では見られない)。手元に shellcheck が無ければ `pip install shellcheck-py` を仮想環境に入れて回す
- 名前・ID・上限の値を変えたのに、クラス図・ADR・注記に古いものが残った(2026-12-10 #97、2026-12-11 #111、2026-12-21 #176)→ 古い名前・古い値(例 `10 MB`)で `git grep` して、図・注記・ADR・product-specs まで直してから PR を出す。ADR の本文に古い値があれば、状態の行に移した先を書く(機械では見られない)
- ARCHITECTURE.md・AGENTS.md に設計の決まり(配線の形など)を足したのに、ADR を書かなかった(2026-12-17 #144)→ ARCHITECTURE.md §2・§5 に決まりの文を足したら、同じ PR で ADR を足し、その文に ADR 番号を書く(機械では見られない。確かめ方: `git diff origin/<宛先>...HEAD -- ARCHITECTURE.md` に足した文があれば、`docs/design-docs/adr/` に新しいファイルがあるかを見る)
- `docs/generated/` に生成物を足したのに、generated/README の約束と settings.json の deny に合わせなかった(2026-12-17 #142)→ 生成物を足したら、deny に足すか、README に何で守るかを書く
- 図に無い断り方を app に足したのに、product-specs に書かなかった(2026-12-17 #145、2026-12-17 #148、2026-12-17 S6)→ app に図に無い Err を足したら、同じ PR で product-specs に 1 行書く(仮なら #149 に足す。機械では見られない。確かめ方: 差分の `DomainError::` の新しい行ごとに、product-specs か #149 に同じ断り方があるかを見る)
- Issue(#149〜#153)と計画の行き来を片方だけにした: 『実装のときにやること』(#152)を拾わずに実装した(2026-12-17 #146、2026-12-17 A2)/ 計画・product-specs・ADR に『#N で決める』『#N に足す項目』と書いたのに Issue に足さなかった(2026-12-17 S6、2026-12-21 #173)→ 計画を書く前に #149・#150・#152 を機能名で検索し、拾う項目と残す項目を番号つきで書く。Issue に足してから『#N に足した』と書く(『#N に足す項目』『(#N に足す)』の書き方は scripts/check-issue-refs.sh が落とす)。push 前に差分の #149〜#153 ごとに `gh issue view` で項目があるかを見る(足したかどうかは機械では見られない。確かめ方: 計画の『拾う/残す』は `gh issue view` の本文を機能名で検索して写す。計画・ADR からの又聞きで書かない)
- 完了条件を全部 [x] にして振り返りまで書いた計画を `active/` に置いたまま PR を出した(2026-12-22 #177)→ 全部 [x] になったら、同じ PR で `completed/` へ移す(機械では見ていない。確かめ方: PR を出す前に `grep -L "^- \[ \]" docs/exec-plans/active/*.md` に自分の計画が出たら移す)
