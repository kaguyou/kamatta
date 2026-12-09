# 技術的負債トラッカー

「後でやる」はここに書く。書かない負債は存在しないものとして扱われ、忘れられる。

## 書き方
- 1 行 1 件。発見日・場所・内容・返す条件・重さ(S/M/L)
- 返したら「返済済み」へ移動(削除しない)
- 重さ L が 3 件を超えたら、新機能より先に返済計画を立てる(「技術的負債」の表で数える)
- 返す条件が「product-specs を書き換える」「図を直す」ものは、下の「仕様の未決定・図の直し待ち」の表に書く(ADR-0038)。
  技術の未決定(新しい ADR に書くもの)とコード・しくみの負債は「技術的負債」の表

## 未返済: 技術的負債
| 発見日 | 場所 | 内容 | 返す条件 | 重さ |
|---|---|---|---|---|
| 2026-12-02 | Makefile (lint-android, test-android) | Android SDK が無い環境では検査をスキップする(大きく表示はする)。黙って成功に近い | CI(ubuntu-latest、SDK あり)が常に走ることを確認したら S に下げる。SDK 無しの環境で失敗させるかは ADR で決める | M |
| 2026-12-02 | backend/ | DB(PostgreSQL + sqlx)・Google 認証・Supabase がまだ無い。infra が空。置き場所は決まった(ADR-0005) | 最初の画面(sd01 ログイン)の計画で足す。DB テストは `DATABASE_URL` 無しなら失敗させる | L |
| 2026-12-02 | ADR-0005 | 管理 Web の置き場所、Android の配布と署名鍵、チャットの即時性が未決定(学内アカウント判定は ADR-0007 / 0008、プッシュ通知を入れることは ADR-0019 で決定) | それぞれ決めたら ADR に追記 | M |
| 2026-12-02 | .github/workflows/deploy.yml | 一度も動いていない。GCP の変数が未設定のあいだはジョブがスキップされる(アクションの SHA 固定とジョブの分割は 2026-12-09 に済んだ) | GCP の準備(deploy-cloud-run.md)が済んだら workflow_dispatch で 1 回動かして確かめる | S |
| 2026-12-02 | docs/runbooks/supabase.md | 本番マイグレーションは手元から手動。自動化していない | DB を足す計画で、deploy.yml に `sqlx migrate run` を入れるか決める | S |
| 2026-12-02 | android/app/src/main/AndroidManifest.xml | `usesCleartextTraffic=true`(開発用の平文 HTTP) | 公開前に外し、HTTPS の API にする | S |
| 2026-12-07 | scripts/check-deps.sh | 文字列で見る簡易版のまま。`super::super::infra` のような相対パスと、マクロが組み立てるパスは見逃す | 層をまたぐ違反が実際に起きたら cargo-modules 等で機械化する | S |
| 2026-12-02 | admin-web/package.json | eslint 9 系(npm が非推奨と警告)。10 系は typescript-eslint の対応を確認してから | dependabot の PR が来たら上げる | S |
| 2026-12-02 | .claude/hooks/post-edit.sh | Kotlin の整形(ktlint)が入っていないので `.kt` は整形されない | ktlint を入れるか、Android Studio の整形に任せると決める | S |
| 2026-12-05 | android/、AGENTS.md、README.md、android/AGENTS.md、classdiag/README.md | ADR-0006 は ADR-0032 で置き換わり、方針は Compose Multiplatform になった。文書(Jetpack Compose、Android 専用の記述)と `android/` はまだ移行前 | 計画「iOS 対応のため Compose Multiplatform へ移行する」で android/ と文書を直す | M |
| 2026-12-07 | .github/workflows/check.yml、Makefile | iOS ターゲットのビルドは Linux の CI で検査できない | macOS ランナーを足すか、対象外と決めて ADR に書く | M |
| 2026-12-06 | README.md「Windows で動かす」、scripts/find-python.sh | Windows の手順(WSL2、Git Bash + make + Python)は Linux で Windows をまねて試しただけで、実機の Windows では確かめていない。Git Bash での `make check` 全体も未確認。`make gen-seqdiag` は `python3` のまま | Windows を使う班員が README の手順で `make lint-repo` を通したら、この行を返済済みへ。通らなければ手順を直す | S |
| 2026-12-05 | GitHub の設定 | main にブランチ保護が無い(無料プランの private では使えない)。直接 push もレビューなしのマージもでき、GCP を設定すると main への push がそのまま本番に出る | GitHub Student Developer Pack で Pro にする(非公開のまま使える)か公開したら、Rules で「PR 必須・check 必須」を有効にする。それまでは PR + レビュー 1 回を約束事にする | M |
| 2026-12-05 | admin-web/package.json | 大きな版上げ 3 本を見送った(Dependabot の PR #18 / #20 / #21 を閉じた)。相方が未対応で `npm ci` が依存の解決で落ちる: jest-dom 8 は vitest 5 以上、vite 8 は plugin-react の対応版、TypeScript 7 は typescript-eslint の対応版が要る | 相方が対応したら組で上げる(jest-dom + vitest、vite + plugin-react、TypeScript + typescript-eslint)。Dependabot は閉じた版をもう出さないので、次の版が来たときか手で上げる | S |
| 2026-12-06 | ADR-0009 | 図で DELETE している 予定・自動ログイントークン・相手別通知設定・下書きの選択肢 を、物理削除と論理削除のどちらで扱うかが未決定 | 班で決めたら新しい ADR に書き、ARCHITECTURE.md §5 の「未決定」を消す | M |
| 2026-12-06 | ADR-0011 | 件数の増減を「INSERT / DELETE で実際に 1 行動いたときだけ」にする条件が未決定。無条件だと二重送信で件数がずれる | いいね・共有・フォローを実装する計画で決め、新しい ADR に書く | M |
| 2026-12-06 | ADR-0010 | 自動ログイントークンの有効期限と、保存の形(ハッシュ値で持つか)が未決定 | Issue #34(#14 から分けた)で決めたら新しい ADR に書く | M |
| 2026-12-06 | ADR-0012 | 管理者が論理削除した混雑度状況の行を、本人が選び直したときの扱い(削除済みの行を生かすか、別の行を作るか)が未決定 | 混雑度(sd13・sd37)を実装する計画で決め、新しい ADR に書く | S |
| 2026-12-06 | ADR-0016 | 画像・動画の一時 URL での直接アップロードに決め、図(sd04・18・20・35)には入った。動画の長さ・容量の上限と、登録されなかったファイルの掃除が未決定 | 上限は実装の計画で公式の上限を確認して決め、新しい ADR に書く | M |
| 2026-12-07 | ADR-0031 | 再参加は「なければ INSERT・あれば UPDATE」を図(修正版20 の sd08)に入れた。再参加で上書きするときの `申請日時` と、削除フラグが立った行に当たったときの扱いが未決定 | 実装の前に班で決め、新しい ADR に書く | S |
| 2026-12-06 | ADR-0019 | プッシュ通知のしくみ(FCM・端末トークンの持ち方)が未決定(通知設定画面の並べ方は ADR-0027 で 1 画面に決定) | プッシュの送り方(FCM・端末トークンの持ち方)は技術判断なので新しい ADR に書く(#29) | M |
| 2026-12-07 | backend/src/entry/mod.rs | `PORT` が数字として読めないとき、黙って 8080 で待ち受ける(ADR-0002 の「黙って成功しない」と逆) | 設定の読み込みを足す計画(DB の接続文字列を読むとき)で、読めない値は起動時にエラーにする | S |
| 2026-12-07 | .env.example、Makefile、admin-web/vite.config.ts | `.env` を読むしくみが無い。backend も Vite の設定も、シェルで export した環境変数しか見ない。`.env.example` を写して `.env` を作っても効かない | DB を足す計画で、読み込み方(`make run-*` で読ませるか、各自 export するか)を決めて `.env.example` の説明と合わせる | S |
| 2026-12-07 | docs/references/android-layout/ | デザインから利用者向け 57 画面のレイアウト XML が届いたが、`android/` はまだ Compose の骨組みで Material・Flexbox の依存も無いため、アプリには入れずに参照として置いた。README が言う `画面一覧.md`(画面と XML の対応)が届いていない。Android Studio でのビルドも未確認(デザイン側の README による) | 本体で最初の画面(sd01)に着手する計画(ADR-0006 の行)で `android/app/src/main/res/` に重ね、依存を足してビルドを確かめる。`画面一覧.md` はデザイン側に頼む | M |
| 2026-12-09 | follows・likes・shares の削除フラグ(sd02 の復元) | 削除フラグは 1 行に 1 つなので、フォローの両側(または、投稿といいねした人)が続けて削除されたあと片方だけを復元すると、まだ削除中の側の行まで表に出る | アカウントの復元(sd02)を実装する計画で、相手側(投稿・イベント・ユーザー)が削除中でないことを確かめてから戻す | S |
| 2026-12-08 | er-diagram.md(混雑度状況の 削除フラグ・削除日時) | ADR-0012 で 1 行を上書きする方式なのに削除フラグがあり、いつ立てるのかが読み取れない | 班で使い道を確かめ、不要なら ER 図とクラス図から外す | S |
| 2026-12-08 | er-diagram.md(イベント・施設利用予定) | 日時と中止の整合(終了は開始より後、中止のときだけ中止理由・中止日時、申込締切は開始以前)を守る CHECK が無い | 班で決めて(人数制限と定員の CHECK はマイグレーション 0003 で足した)、ER 図の「行の制約」に足す | S |
| 2026-12-08 | backend/migrations/0001_init.sql | イベントの状態(1=開催予定 2=中止)とイベント参加の状態(1=参加 2=取消)の番号は、ER 図に無いので並び順で仮に決めた。ほかの状態・種類・権限・公開範囲・混雑度・通報理由は値が未定で CHECK を付けていない | #34 で値の一覧を決めたら ER 図に書き、次の番号のマイグレーションで CHECK を合わせる | M |
| 2026-12-08 | backend/migrations/、.github/workflows/check.yml | マイグレーションを流す検査が `make check` に無い(sqlx も CI の Postgres もまだ入っていない)。0001 は手元の PostgreSQL 17 に流して ER 図と突き合わせただけ | infra に DB をつなぐ計画で sqlx を入れ、CI に Postgres のサービスを立てて、マイグレーションを流すテストを足す | M |
| 2026-12-08 | Makefile(gen-docs)、ADR-0035 | 凍結したシーケンス図の写しが `make gen-docs` で上書きされうる。gen-docs は `SEQDIAG_PDF`(既定は修正版20 の PDF)があると `docs/references/seqdiag/` を作り直すが、その PDF に PR #60 のレビューの直しが入っているかは確かめていない | gen-docs から gen-seqdiag を外すか、PDF から作り直した写しと main の写しの差分が 0 になるのを確かめる。それまで、gen-docs の後に `git status` で seqdiag/ が変わっていないのを見る | M |
| 2026-12-08 | docs/references/seqdiag/index.md、scripts/seqdiag/to_markdown.py | 写しの目次(機械生成)が「状態: 草案(図はまだ修正中)」のまま。生成元の文言は「確定(凍結。ADR-0035)」に直したが、元の PDF が手元に無く、作り直していない | 凍結版の PDF で `make gen-seqdiag` を回し、目次の文言が変わり、ほかの写しに差分が出ないのを確かめる(上の「gen-docs で上書きされうる」の行と一緒に) | S |
| 2026-12-08 | ADR-0036、Supabase のダッシュボード | Data API(PostgREST)は使わないのに有効のまま。RLS で表は守っているが、口そのものを切る(二重の守り)かは決めていない。service role 鍵は RLS を通らないので、漏れたときに Data API から全表に触れる経路は、切らない限り残る | 本番 DB を用意する作業(#11)で、切るかどうかを決めて supabase.md に書く | S |
| 2026-12-08 | ADR-0036、backend/migrations/ | RLS が守るのは表だけ。public に置いたビューは持ち主の権限で動いて RLS を通らず、`SECURITY DEFINER` の関数も Data API から呼べる。0001 にはどちらも無いので今は実害なし | ビューか関数を初めて足すマイグレーションで、扱い(ビューは `security_invoker`、関数は public に置かない、など)を決めて ADR に書き、lint で止める | S |
| 2026-12-08 | scripts/lint-repo.sh(RLS の検査) | `CREATE UNLOGGED TABLE` / `CREATE TEMP TABLE` と、引用符で囲んだ表名は拾わず、RLS の書き忘れがあっても通る。0001 は該当しない | マイグレーションを流すテストを足すとき(sqlx と CI の Postgres)に、流した後の DB で「RLS が無効な表が 0」を見る検査に置き換える | S |
| 2026-12-09 | scripts/check-structure.sh | 名前が README「構成」と AGENTS.md §3 に出てくるかだけを見る。説明文が古くなっても気づかない | 説明の食い違いは週 1 の文書点検(doc-gardening)で見る。見逃した例が出たら検査を足す | S |
| 2026-12-09 | scripts/check-adr-immutable.sh、check-structure.sh、.claude/hooks/on-stop.sh | 自動テストが無い。手での確認(PR #89 の本文)だけ | 検査のどれかを直すときに、わざと違反するファイルを置いて落ちるかを見るテストを足す | S |
| 2026-12-09 | GCP の WIF プロバイダ | 条件を「リポジトリ」から「main ブランチの deploy.yml」に絞る手順に変えた(deploy-cloud-run.md §3)。GCP にもう作ってあれば、古い条件(リポジトリだけ)のまま | GCP を用意するとき新しい手順で作る。作ってあれば `update-oidc` で条件を差し替える | S |
| 2026-12-07 | docs/exec-plans/active/2026-12-07-iOS対応のためCompose-Multiplatformへ移行する.md | App Store に公開しないため、iOS アプリを学生の iPhone へ配る手段が未定(ADR-0032) | 配布方法(有料登録して TestFlight 等 / PWA など)を決め、ADR に書く | L |

## 未返済: 仕様の未決定・図の直し待ち
班で決めることと、決まった仕様を図・レイアウトに写す作業。議論は issue、決まったら product-specs を書き換え、それを根拠に図を直す(ADR-0038)。

| 発見日 | 場所 | 内容 | 返す条件 | 重さ |
|---|---|---|---|---|
| 2026-12-06 | ADR-0013 | イベント前日のお知らせは入れると決めたが、送る時刻、主催者にも送るか、定期実行のしくみと認証、二重送信を防ぐ方法が未決定(スイッチの形は ADR-0019 で「前日のお知らせ」単独のスイッチに決定)。定期実行の図は修正版17 の sd42 に足した(送る相手は参加者だけで描いた) | 送る時刻と主催者にも送るかは、決まったら product-specs/通知.md を書き換える。定期実行のしくみと認証、二重送信の防ぎ方は新しい ADR に書く | M |
| 2026-12-06 | ADR-0014 | 参加の状態(参加・取消)は図と classdiag に入った。操作ログの名前(「参加を記録する」など)を寄せるかは未決定 | 班で決めたら product-specs/イベント.md を書き換え、図と classdiag をそろえる | S |
| 2026-12-06 | ADR-0017 | 教職員の区分(学生・教職員)とバッジは図(sd02・19・21・22)・classdiag・ER 図に入った(ADR-0026)。カレッジ欄・所属・担当欄、所属学科のない教職員と公開範囲の扱いが未決定(#79) | 班で決めたら product-specs/アカウントと設定.md を書き換える | M |
| 2026-12-06 | ADR-0026 | 学生でも教職員でもない `g.neec.ac.jp` のアカウント(共用アカウントなど)があるかを確かめていない。あれば教職員と判定される | 学校側に確かめ、あれば扱いを product-specs/アカウントと設定.md に書く | S |
| 2026-12-06 | ADR-0020 | チャット通知をまとめるか(「連絡」と「返信」の見分け方は ADR-0023 で、お知らせと質問に分けて決定)、通知の表示形式とタブ(#31)が未決定(中止を削除と分けるかは ADR-0030 で決定) | 班で決めたら product-specs/通知.md を書き換える | M |
| 2026-12-06 | ADR-0023 | 質問・回答の通報を管理者側(sd25・sd26)で見て対応する流れが無い(sd06 では受け付ける。受け皿の「質問通報」は ADR-0033 で classdiag・ER 図に足した)。通知スイッチを「イベントチャット」1 つのままにするか、お知らせと質問で分けるかも未決定(イベントお知らせ・イベント質問は classdiag と ER 図に入った) | 班で決めたら product-specs/通報.md・通知.md を書き換え、それを根拠に図を直す(ADR-0038) | M |
| 2026-12-06 | ADR-0024 | エンティティ名は図・classdiag・ER 図とも「イベント参加」になった。DM の名前(「イベント参加申請DM」)とメソッド名は未決定のため残した | DM の名前を決めたら product-specs/イベント.md に書き、図と classdiag をそろえる | S |
| 2026-12-06 | ADR-0025 | 公開範囲の選択肢は「学内全体」「自分の学科だけ」に決まった(#79。教職員の扱いは未決定)。参加者一覧を固定で見せるかは未確定。編集で公開範囲を狭めたときの、範囲外の既参加者の扱いも未確定(入力項目・申込締切・公開範囲は図・classdiag・ER 図に入った) | 班で決めたら product-specs/イベント.md を書き換える | M |
| 2026-12-07 | ADR-0030 | 中止は図(修正版20)・classdiag・ER 図に入った。参加者がいる開催前イベントを中止せずに削除できるか(sd40 は削除時に中止を通知するまま)、管理者による削除・退会時の削除の扱いが未決定 | 班で決めたら product-specs/イベント.md を書き換え、それを根拠に sd40・sd23・sd26 を直す(ADR-0038) | M |
| 2026-12-08 | ADR-0034、元の図(学内SNS_ER図_v7.asta)、classdiag/entities.puml | ADR-0034 で ER 図に足した重複禁止と CHECK が、元の図と詳細クラス図の注記には入っていない | 班が元の図を次に直すときに同じ制約を入れ、entities.puml の注記にも書く | S |
| 2026-12-08 | er-diagram.md(全表の TIMESTAMP) | ER 図の日時の型は TIMESTAMP のまま。マイグレーション(0001)は Issue #28 の指定どおり TIMESTAMPTZ にしたので、図と実物の表記がずれている | 班が ER 図を次に直すときに TIMESTAMPTZ と書く(主キーの INT → BIGINT も同じ) | S |
| 2026-12-09 | docs/references/seqdiag/ sd08・09・13・14・18・37、docs/references/android-layout/ | 施設を選択式に、DM を写真 4 枚か動画 1 つに決めた(product-specs/施設.md・投稿とDM.md)が、シーケンス図と画面レイアウトは部屋の手入力・画像 1 枚のままで、マップ(管理者の sd37 も)の「屋外」と、sd09 の学内・学外・オンラインの選択も無い(#87) | product-specs を根拠に図とレイアウトを直す(ADR-0038) | M |
| 2026-12-09 | product-specs/施設.md | 施設の一覧(建物・階・施設名・種類、屋外の選択肢)がまだ無い | 班が一覧を用意したら、初期データとして入れる | M |
| 2026-12-09 | docs/references/seqdiag/ sd02・07・10・20・21、docs/references/android-layout/ | 所属クラスを所属学科に変えた(product-specs/アカウントと設定.md)が、シーケンス図と画面レイアウトは「クラス」のまま。sd02 に、学籍番号から学科を決める手順も無い。学籍番号と学科の対応をどこに持つかも未決定 | #79 の残り(教職員の扱い・対応表)が決まったら、product-specs を根拠に図とレイアウトを直す(ADR-0038) | M |
| 2026-12-08 | docs/references/seqdiag/ sd06・18・25・26 | DM の通報(ADR-0037)はクラス図・ER 図・マイグレーションに足したが、シーケンス図には無い。管理者が DM をどこまで読めるかなどが未決定(#73) | 班で決めたら product-specs/通報.md を書き換え、それを根拠に図を直す(ADR-0038) | M |

## 返済済み
| 返済日 | 場所 | 内容 | 計画 |
|---|---|---|---|
| 2026-12-09 | .github/workflows/check.yml、deploy.yml | アクションをタグやブランチで指定していた(付け替えられると CI や GCP の権限を持つジョブで別のコードが動く) | 2026-12-09-仕組みの穴を塞ぐ(すべて SHA 固定。deploy.yml は検査とデプロイのジョブを分けた) |
| 2026-12-09 | product-specs/施設.md | 学外・オンラインのイベントを登録できるようにするかが未決定だった | 2026-12-09-イベントの開催形式と管理者の屋外マップ(product-specs/イベント.md) |
| 2026-12-09 | ADR-0033 | 投稿と DM に付けられる写真・動画の数が未決定だった | 2026-12-09-施設を選択式にする(product-specs/投稿とDM.md) |
| 2026-12-09 | er-diagram.md(イベント・施設利用予定の 施設ID) | 屋外など、施設マスタに無い場所を登録できなかった | 2026-12-09-施設を選択式にする(屋外も施設として登録する) |
| 2026-12-09 | er-diagram.md(施設利用予定.利用時間) | 利用時間が文字で、時刻で並べたり「今使っている」を出したりできなかった | 2026-12-09-所属学科と利用時間と削除フラグを直す(ADR-0040) |
| 2026-12-08 | er-diagram.md(通知) | 通知に「誰が」の列が無く、フォロー通知から相手のプロフィールに飛べなかった | 2026-12-08-通知の起こした人とDM通報を図に足す(ADR-0039: `actor_user_id` を足した) |
| 2026-12-08 | backend/migrations/0001_init.sql、docs/references/supabase.md | 「RLS は使わない」方針のまま表を作ると、Supabase の Data API から公開用の鍵だけで全表を読み書きできた | 2026-12-08-最初のマイグレーションを作る(ADR-0036: 全表で RLS を有効にし、ポリシーは置かない。lint で表の足し忘れを止める) |
| 2026-12-08 | docs/references/seqdiag/ | シーケンス図が修正中で、実装が図と食い違う可能性があった | 2026-12-08-最初のマイグレーションを作る(main の写しのまま凍結した: ADR-0035。product-specs の状態を「確定」にした。写し直しはしていない) |
| 2026-12-08 | ADR-0029 | 予定のカテゴリ(値 1〜6)に DB の CHECK 制約が無かった | 2026-12-08-最初のマイグレーションを作る(`ck_user_schedules_category`) |
| 2026-12-08 | ADR-0033、er-diagram.md | 写真・動画・いいね・共有・通知・自動ログイントークンの「どちらか片方だけ」を DB で守る制約が未決定だった(#33) | 2026-12-08-ER図に足りない制約を足す(ADR-0034 で CHECK に決め、ER 図の「行の制約」に書いた) |
| 2026-12-07 | docs/design-docs/classdiag/entities.puml | 関連線と継承の 3 本目を PNG から推測で復元していた | 2026-12-07-図を最新にする |
| 2026-12-07 | ADR-0015 | DM → エンティティの依存が classdiag に無かった(dm.puml に点線矢印で入れた。ctl → DM は関連の実線矢印) | 2026-12-07-図を最新にする |
| 2026-12-07 | ADR-0018〜0022 | 通知・参加・設定画面の決定が詳細クラス図と ER 図に無かった(通知種別設定、ユーザーの公開範囲の削除など) | 2026-12-07-図を最新にする |
| 2026-12-07 | ADR-0025 | sd09 に日時の条件のサーバー確認が無く、sd08・sd09 に公開範囲と中止の確認が無かった(修正版20 で ctl の確認を足した) | 2026-12-07-図を最新にする |
| 2026-12-07 | docs/references/seqdiag/sd31 | sd31 の条件が「@neec.ac.jp以外」のままだった(修正版20 で @g.neec.ac.jp に) | 2026-12-07-図を最新にする |
| 2026-12-07 | docs/generated/classdiag/*.svg | puml を作り直したが、SVG が古いままだった | 2026-12-07-図を最新にする(PlantUML 1.2026.10 と graphviz で `make gen-classdiag` を回し、SVG 6 枚を作り直した。puml の構文も通った) |
| 2026-12-07 | ADR-0026 / ADR-0028 | ADR-0026(教職員バッジ)が「提案」のまま、ADR-0028 は main に「物理削除の提案」が残り、Issue #32 の結論(UPDATE のまま・再参加は上書き)と食い違っていた | 2026-12-07-文書どうしの食い違いを直す(ADR-0026 を採用に。ADR-0028 を却下にし、Issue #32 の結論を ADR-0031 に書いた) |
| 2026-12-07 | scripts/check-deps.sh | `use` 行だけを見ていて、関数の中の `crate::infra::X`、`pub use`、複数行の `use` を見逃していた | 2026-12-07-検査としくみの穴を直す(`use` 文を `;` までつないで見る。`crate::<層>` のフルパスも見る) |
| 2026-12-06 | ADR-0021 | エンティティ名「イベント参加申請」を「イベント参加」に変えるかが未決定だった | ADR-0024 で「変える」と決定(Issue #43)。図の名前の直しは未返済の ADR-0024 の行 |
| 2026-12-05 | .github/workflows/claude.yml, claude-review.yml, doc-gardening.yml | Secrets に鍵が無く、@claude 連携・PR の自動レビュー・週 1 の文書点検が何もしなかった | 2026-12-05-PRの自動レビュー(`/install-github-app` で `CLAUDE_CODE_OAUTH_TOKEN` を登録) |
| 2026-12-05 | .github/workflows/check.yml | CI に PlantUML が無く、クラス図の構文検査が飛んでいた | 2026-12-05-構造の手直し(版とハッシュを固定して jar を取得) |
| 2026-12-02 | Makefile, scripts/lint-repo.sh | 技術スタック未定のため lint / test が暫定だった | 2026-12-02-プロジェクト初期設定(ADR-0003 でスタック決定、3 サブプロジェクトの本物の lint / test に置き換え) |
