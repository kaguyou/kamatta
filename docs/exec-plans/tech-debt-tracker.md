# 技術的負債トラッカー

「後でやる」はここに書く。書かない負債は存在しないものとして扱われ、忘れられる。

## 書き方
- 1 行 1 件。発見日・場所・内容・返す条件・重さ(S/M/L)
- 返したら「返済済み」へ移動(削除しない)
- 重さ L が 3 件を超えたら、新機能より先に返済計画を立てる

## 未返済
| 発見日 | 場所 | 内容 | 返す条件 | 重さ |
|---|---|---|---|---|
| 2026-12-02 | docs/references/seqdiag/ | シーケンス図が修正中(修正版17 を写した)。実装が図と食い違う可能性がある | 図が確定したら `make gen-seqdiag` で写し直し、product-specs の状態を「確定」にする | M |
| 2026-12-02 | Makefile (lint-android, test-android) | Android SDK が無い環境では検査をスキップする(大きく表示はする)。黙って成功に近い | CI(ubuntu-latest、SDK あり)が常に走ることを確認したら S に下げる。SDK 無しの環境で失敗させるかは ADR で決める | M |
| 2026-12-02 | backend/ | DB(PostgreSQL + sqlx)・Google 認証・Supabase がまだ無い。infra が空。置き場所は決まった(ADR-0005) | 最初の画面(sd01 ログイン)の計画で足す。DB テストは `DATABASE_URL` 無しなら失敗させる | L |
| 2026-12-02 | ADR-0005 | 管理 Web の置き場所、Android の配布と署名鍵、チャットの即時性が未決定(学内アカウント判定は ADR-0007 / 0008、プッシュ通知を入れることは ADR-0019 で決定) | それぞれ決めたら ADR に追記 | M |
| 2026-12-02 | .github/workflows/deploy.yml | google-github-actions/* をタグ指定。GCP の変数が未設定のあいだはジョブがスキップされる | GCP の準備(deploy-cloud-run.md)が済んだら workflow_dispatch で 1 回動かして確かめる | S |
| 2026-12-02 | docs/references/supabase.md | 本番マイグレーションは手元から手動。自動化していない | DB を足す計画で、deploy.yml に `sqlx migrate run` を入れるか決める | S |
| 2026-12-02 | android/app/src/main/AndroidManifest.xml | `usesCleartextTraffic=true`(開発用の平文 HTTP) | 公開前に外し、HTTPS の API にする | S |
| 2026-12-02 | .github/workflows/check.yml | rust-toolchain / setup-node / setup-java / cache をタグ指定(SHA 固定でない) | dependabot の更新に合わせて SHA に固定する | S |
| 2026-12-02 | scripts/check-deps.sh | `use` 行だけを見る。関数の中の `crate::infra::X` は見逃す | 層をまたぐ違反が実際に起きたら cargo-modules 等で機械化する | S |
| 2026-12-02 | admin-web/package.json | eslint 9 系(npm が非推奨と警告)。10 系は typescript-eslint の対応を確認してから | dependabot の PR が来たら上げる | S |
| 2026-12-02 | .claude/hooks/post-edit.sh | Kotlin の整形(ktlint)が入っていないので `.kt` は整形されない | ktlint を入れるか、Android Studio の整形に任せると決める | S |
| 2026-12-03 | docs/design-docs/classdiag/entities.puml | 関連線と継承の 3 本目は PNG から追えず推測で復元した(`' ?` の箇所) | 図の作者に確認して直す | M |
| 2026-12-05 | android/、AGENTS.md、README.md、android/AGENTS.md、classdiag/README.md | ADR-0006(画面は View XML で作る)を試作から写したが、本体の `android/` と文書は Compose の骨組み・記述のまま | 本体で最初の画面(sd01)に着手する計画で、依存と文書を XML レイアウトに切り替える | M |
| 2026-12-06 | README.md「Windows で動かす」、scripts/find-python.sh | Windows の手順(WSL2、Git Bash + make + Python)は Linux で Windows をまねて試しただけで、実機の Windows では確かめていない。Git Bash での `make check` 全体も未確認。`make gen-seqdiag` は `python3` のまま | Windows を使う班員が README の手順で `make lint-repo` を通したら、この行を返済済みへ。通らなければ手順を直す | S |
| 2026-12-05 | GitHub の設定 | main にブランチ保護が無い(無料プランの private では使えない)。直接 push もレビューなしのマージもできてしまう | 公開するか Pro にしたら「PR 必須・check 必須」を有効にする。それまでは PR + レビュー 1 回を約束事にする | S |
| 2026-12-05 | admin-web/package.json | 大きな版上げ 3 本を見送った(Dependabot の PR #18 / #20 / #21 を閉じた)。相方が未対応で `npm ci` が依存の解決で落ちる: jest-dom 8 は vitest 5 以上、vite 8 は plugin-react の対応版、TypeScript 7 は typescript-eslint の対応版が要る | 相方が対応したら組で上げる(jest-dom + vitest、vite + plugin-react、TypeScript + typescript-eslint)。Dependabot は閉じた版をもう出さないので、次の版が来たときか手で上げる | S |
| 2026-12-06 | ADR-0009 | 図で DELETE している 予定・自動ログイントークン・相手別通知設定・下書きの選択肢 を、物理削除と論理削除のどちらで扱うかが未決定 | 班で決めたら新しい ADR に書き、ARCHITECTURE.md §5 の「未決定」を消す | M |
| 2026-12-06 | ADR-0011 | 件数の増減を「INSERT / DELETE で実際に 1 行動いたときだけ」にする条件が未決定。無条件だと二重送信で件数がずれる | いいね・共有・フォローを実装する計画で決め、新しい ADR に書く | M |
| 2026-12-06 | ADR-0010 | 自動ログイントークンの有効期限と、保存の形(ハッシュ値で持つか)が未決定 | Issue #14 で決めたら新しい ADR に書く | M |
| 2026-12-06 | ADR-0012 | 管理者が論理削除した混雑度状況の行を、本人が選び直したときの扱い(削除済みの行を生かすか、別の行を作るか)が未決定 | 混雑度(sd13・sd37)を実装する計画で決め、新しい ADR に書く | S |
| 2026-12-06 | ADR-0013 | イベント前日のお知らせは入れると決めたが、送る時刻、主催者にも送るか、定期実行のしくみと認証、二重送信を防ぐ方法が未決定(スイッチの形は ADR-0019 で「前日のお知らせ」単独のスイッチに決定)。定期実行の図は修正版17 の sd42 に足した(送る相手は参加者だけで描いた) | 班で決めたら新しい ADR に書く | M |
| 2026-12-06 | ADR-0014 | 参加申請の状態を「参加」1 つにすると決めたが、sd08・sd11 と classdiag/dm.puml は「参加予定・参加希望」のまま。主催者への通知は ADR-0021 で決定(両方で送る)。操作ログの名前を寄せるかは未決定 | 元の図を直して写し直す(Issue #8 の修正版17 に入れる)。操作ログの名前は班で決めたら新しい ADR に書く | M |
| 2026-12-06 | ADR-0015 | DM → エンティティを依存にすると決めたが、詳細クラス図(元の asta)と classdiag/*.puml は関連のまま | 元のクラス図を直して #27 で puml に写す | S |
| 2026-12-06 | ADR-0016 | 画像・動画の一時 URL での直接アップロードに決めたが、動画の長さ・容量の上限と、登録されなかったファイルの掃除が未決定。図(sd04・18・20・35)は中継のまま | 上限は実装の計画で公式の上限を確認して決め、新しい ADR に書く。図は #8 の修正版17 | M |
| 2026-12-06 | ADR-0017 | 教職員(ローカル部が学籍番号の形でない)のアカウントの扱い。区分(学生・教職員)の自動判定と「教職員」バッジは ADR-0024 で提案済み。カレッジ欄・所属・担当欄、所属クラスのない教職員と公開範囲の扱いが未決定 | #13 で決めたら ADR-0024 を採用にし、残りを追記する。図(sd02 ほか)と classdiag は修正版17 へ反映 | M |
| 2026-12-06 | ADR-0018 / 0019 / 0020 / 0021 / 0022 | 通知・参加・設定画面の決定が図(sd04・05・08・09・11・16・17・18・21・22・23・39・40)、詳細クラス図、ER 図にまだ入っていない | 元の図を直して写し直す(#8 の修正版17、#27、#28) | L |
| 2026-12-06 | ADR-0019 | 通知設定画面の並べ方(1 画面か別画面か)と、プッシュ通知のしくみ(FCM・端末トークンの持ち方)が未決定 | 班で決めたら新しい ADR に書く(#29) | M |
| 2026-12-06 | ADR-0020 | チャット通知をまとめるか(「連絡」と「返信」の見分け方は ADR-0023 で、お知らせと質問に分けて決定)、中止を削除と分けるか(#30)、通知の表示形式とタブ(#31)が未決定 | 班で決めたら新しい ADR に書く | M |
| 2026-12-06 | ADR-0023 | 質問・回答の通報を管理者側(sd25・sd26)で見て対応する流れが無い(sd06 では受け付ける)。通知スイッチを「イベントチャット」1 つのままにするか、お知らせと質問で分けるかも未決定。詳細クラス図・ER 図にイベントお知らせ・イベント質問が無い | 班で決めたら新しい ADR に書く。図は #8、クラス図は #27、ER 図は #28 | M |
| 2026-12-06 | ADR-0021 | エンティティ名「イベント参加申請」を「イベント参加」に変えるかが未決定 | 班で決めたら新しい ADR に書き、図の名前をそろえる | S |

## 返済済み
| 返済日 | 場所 | 内容 | 計画 |
|---|---|---|---|
| 2026-12-05 | .github/workflows/claude.yml, claude-review.yml, doc-gardening.yml | Secrets に鍵が無く、@claude 連携・PR の自動レビュー・週 1 の文書点検が何もしなかった | 2026-12-05-PRの自動レビュー(`/install-github-app` で `CLAUDE_CODE_OAUTH_TOKEN` を登録) |
| 2026-12-05 | .github/workflows/check.yml | CI に PlantUML が無く、クラス図の構文検査が飛んでいた | 2026-12-05-構造の手直し(版とハッシュを固定して jar を取得) |
| 2026-12-02 | Makefile, scripts/lint-repo.sh | 技術スタック未定のため lint / test が暫定だった | 2026-12-02-プロジェクト初期設定(ADR-0003 でスタック決定、3 サブプロジェクトの本物の lint / test に置き換え) |
