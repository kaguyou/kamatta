# ADR-0069: 写真・動画ストレージを domain の trait で抽象化し、開発時のみローカル保存を許す

- 状態: 採用(写真・動画の容量と長さの上限は product-specs/投稿とDM.md に移した: 2026-12-21 #176)
- 日付: 2026-12-17
- 関係する計画: `docs/exec-plans/completed/2026-12-17-投稿(sd03・04・05・10・39・41).md`

## 背景
写真・動画は backend が署名付きの一時アップロード URL と署名付きの閲覧 URL を発行し、アプリから Supabase ストレージへ直接送る方針である(ADR-0016)。
しかし Supabase ストレージのバケットはまだ用意されていないため、ローカル開発やエミュレータで写真・動画付き投稿(sd04・sd03・sd05)を動作確認できる仕組みが要る。一方で、本番環境(Cloud Run)で Supabase 未設定のままローカルディスク保存へ落ちると、コンテナ再起動でファイルが消えるうえに安全境界が崩れる。

## 決めたこと
- `backend/src/domain/media.rs` に `MediaStorage` trait を定義し、`app` 層は具体的なストレージ実装を知らないようにする
- `infra` 層に 2 つの実装を置く
  - `SupabaseMediaStorage`(`backend/src/infra/supabase_storage.rs`): `SUPABASE_URL`・`SUPABASE_SERVICE_ROLE_KEY`・`SUPABASE_BUCKET`(既定 `kamatta-media`)を使い、Supabase Storage API で署名付きアップロード URL(`POST /storage/v1/object/upload/sign/{bucket}/{key}`)と署名付き閲覧 URL(1 ページ分を一括で `POST /storage/v1/object/sign/{bucket}`、`paths` を渡しパスごとに成否が返る)を発行し、置かれたファイルの大きさと種類を `GET /storage/v1/object/info/{bucket}/{key}` で読む。service role 鍵は backend の外へ一切出さない
  - `LocalDiskMediaStorage`(`backend/src/infra/local_storage.rs`): OS の一時領域下のディレクトリへファイルを保存し、backend 自身の一時トークン付き開発用ルート(`PUT /dev/media/upload/{token}`・`GET /dev/media/files/{token}`)を返す
- 起動時の切り替えルール(`entry/mod.rs`)
  - `SUPABASE_URL` と `SUPABASE_SERVICE_ROLE_KEY` の両方が設定されていれば `SupabaseMediaStorage` を使う(片方だけ設定されている場合は起動を止める)
  - 両方が未設定の場合、`KAMATTA_DEV_AUTH=1` かつ Cloud Run(`K_SERVICE`)でないときだけ `LocalDiskMediaStorage` を使う
  - Cloud Run(`K_SERVICE` が非空)または `KAMATTA_DEV_AUTH` が無効な状態で Supabase が未設定なら、backend は起動を止める
- 未決定の容量・長さ上限(ADR-0016・`product-specs/投稿とDM.md`)は保守的な仮上限を `domain/media.rs` に置く
  - 写真: 4 枚まで、1 枚あたり 10 MB まで(`image/jpeg`・`image/png`・`image/webp`・`image/gif`)
  - 動画: 1 本まで、50 MB まで(`video/mp4`・`video/quicktime`・`video/webm`、長さの上限は未決定)
- 投稿のとき(sd04-24)、`MediaStorage::stat` で添付が実際に置かれたか・上の容量と形式を守っているかを確かめ、違えば 400 にする。Supabase のバケットにも `file_size_limit`(50 MB)と `allowed_mime_types`(上の 7 形式)を付ける(手順は `docs/runbooks/supabase.md` 「ストレージ」)
- 一覧・詳細で署名付き閲覧 URL を発行できなかった添付(無いファイルなど)は、その添付だけ外して投稿は返す(1 件の失敗で一覧全体を 500 にしない)。理由は infra がログに残す
- 手元のディスク実装も、本物が失敗する場合(無いファイルの署名・stat)は同じく失敗させる

## 検討した選択肢
| 選択肢 | 利点 | 欠点 |
|---|---|---|
| `domain` の trait で抽象化し、Supabase 実装と `KAMATTA_DEV_AUTH=1` 限定のローカル実装を切り替える(採用) | Supabase 準備前からアプリ・API を通しで検証でき、本番では設定漏れを起動時に必ず止められる | ローカル用の一時トークン付きエンドポイントがバイナリに含まれる(開発時のみ有効) |
| Supabase の準備が終わるまで写真・動画の実装を止める | ローカル用コードが要らない | sd04・sd03・sd05 の動作確認が止まる |
| テスト用のモックだけを置き、ローカル起動時は常にエラーにする | 実装量が小さい | 手元やエミュレータで写真付き投稿を確認できない |

## 結果・影響
- 良くなること: Supabase 本番設定が入ればそのまま署名付き URL 方式へ切り替わり、手元では `KAMATTA_DEV_AUTH=1` だけで写真・動画アップロードを通し検証できる
- 悪くなること: 開発用ローカル保存ファイルはコンテナ・一時ディレクトリに残る(本番では使われない)。Supabase の署名付きアップロード URL は URL ごとに大きさも種類も縛れないので、写真の 10 MB を超えるファイルや宣言と違う形式も一度は置けてしまう。そのため投稿のときに backend が `stat` で確かめて断り、バケットにも上限(50 MB・7 形式)を付ける。投稿されなかったファイルは Storage に残る(掃除は #150)
- 変わるファイル・文書: `backend/src/domain/media.rs`、`backend/src/infra/supabase_storage.rs`、`backend/src/infra/local_storage.rs`、`backend/src/app/posts.rs`、`backend/src/entry/mod.rs`、`backend/src/entry/routes.rs`、`docs/runbooks/supabase.md`、`docs/runbooks/deploy-cloud-run.md`、`docs/design-docs/index.md`
