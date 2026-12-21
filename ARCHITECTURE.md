# ARCHITECTURE.md — 全体の地図と依存の向き

> 変える前に読む。境界を動かすときは ADR を書いてからこのファイルを更新する。
> 技術スタックは ADR-0003、リポジトリ構成は ADR-0004。スマホアプリは Compose Multiplatform に移行済み(ADR-0032・ADR-0057)。

## 1. 一枚絵
```
 学生                                     管理者
  │                                        │
  ▼                                        ▼
[android/]  Kotlin + Compose Multiplatform   [admin-web/]  TypeScript + React
  │  HTTPS(JSON)                          │  HTTPS(JSON)
  └──────────────┬─────────────────────────┘
                 ▼
         [backend/]  Rust + axum   (本番: Cloud Run のコンテナ、ADR-0005)
           src/entry/   ルータ・配線・設定読み込み
             │  依存は下向きのみ
           src/app/     ユースケース(図の「○○画面ctl」に対応)
             │
           src/domain/  型・不変条件・リポジトリの trait(図の「○○」エンティティ)  ← 何にも依存しない
             ▲
           src/infra/   trait の実装(図の「○○DM」): PostgreSQL / Google 認証 / Supabase ストレージ
                 │
   ┌─────────────┼──────────────┐
   ▼             ▼              ▼
PostgreSQL   Google 認証   Supabase ストレージ(写真・動画)
(本番: Supabase、Session pooler 経由 / ローカル: compose.yaml)
```

## 2. 依存の向き(これだけは守る)
- `domain` は他の層を import しない。使ってよい crate は標準ライブラリ・serde(型の表現)・thiserror(エラー型)・chrono(日時の型)・async-trait(DM の trait)だけ(ADR-0059)
- `app` は `domain` のみに依存。外部の具体(DB クライアント等)は `domain` の trait で受け取る
- `infra` は `domain` の trait を実装する。`app` を知らない
- `entry` はすべてを組み立てる(配線はここだけ)。環境変数もここで 1 回だけ読む。ルータの状態は `entry/state.rs` の `AppState` 1 つにまとめ、機能ごとの依存(`app::<機能>::<機能>Deps`)をフィールドに足して `FromRef` で取り出す(機能を並行して足しても配線を奪い合わない。ADR-0085)
- `android/` と `admin-web/` は backend の**ソースを一切 import しない**。HTTP の API 経由だけ。
  型は JSON の形で合わせる(`domain/health.rs` ↔ `android/.../data/HealthApi.kt` ↔ `admin-web/src/api/health.ts` が見本)
- **逆流(domain → infra 等)を見つけたら即 ADR か issue**
- この向きは `scripts/check-deps.sh`(`make deps`、`make check` に含まれる)で機械的に確かめる。
  層を足したり名前を変えたりしたら、スクリプトの `forbidden_for` も同時に直す

## 3. フォルダと責務
| フォルダ | 責務 | 持ってはいけないもの |
|---|---|---|
| `backend/src/entry/` | 起動、ルータ、認証ミドルウェア、設定、配線 | 業務ルール |
| `backend/src/app/` | ユースケース 1 つ = 1 関数(図の ctl → DM の呼び出し順) | SQL、HTTP の詳細 |
| `backend/src/domain/` | 型、不変条件、純粋な計算、リポジトリ trait | I/O 全般 |
| `backend/src/infra/` | PostgreSQL(sqlx)、Google 認証、Supabase の実装 | 業務判断 |
| `backend/tests/` | 入口から通す統合テスト。単体は各モジュールの `#[cfg(test)]` | — |
| `backend/migrations/` | DB スキーマ(sqlx のマイグレーション)。`make gen-docs` の生成元 | — |
| `backend/db-tests/` | マイグレーションを全部流した DB への SQL テスト(RLS が有効か、CHECK・重複禁止の違反が弾かれるか。`make test-db`) | — |
| `android/shared/src/commonMain/kotlin/jp/kamatta/app/` | 共有の画面(`App.kt`・`ui/`)、API 呼び出し(`data/`)。OS 別実装は `androidMain`/`iosMain`、起動口は `androidApp/`・`iosApp/` | 業務ルール(サーバに置く。例外は動画の長さの上限だけ: ADR-0101) |
| `admin-web/src/` | 画面(`pages/`)、API 呼び出し(`api/`) | 業務ルール(サーバに置く) |
| `scripts/` | 検査・生成スクリプト(`seqdiag/` は図 → markdown) | アプリのロジック |

## 4. データの流れ(主要な 1 本)
1. アプリ / 管理 Web が入力を JSON で送る。`entry` が受け取り、`domain` の型に変換する(ここで検証)
2. `app` のユースケースが `domain` のルールで処理し、trait 経由で `infra` を呼ぶ(図の「ctl → DM → SELECT/INSERT」)
3. 結果を `entry` が JSON に戻す。画面は受け取って表示する(図の「画面 → ユーザー: 表示する()」)

シーケンス図との対応: 「○○画面」= android / admin-web、「○○画面ctl」= app のユースケース、
「○○DM」= infra のリポジトリ実装、「○○」= domain のエンティティ、「ユーザー操作ログDM」= 横断の監査ログ。

## 5. 横断の約束
- エラー: 回復不能は上に投げる、回復可能は `domain` の `Result` 型で返す。HTTP の状態コードへの変換は `entry` だけ
- ログ: `infra` の境界と `entry` のみ。`domain` には書かない。監査ログ(ユーザー操作ログ / 管理者操作ログ)は app から trait 経由で記録する
- 設定: 環境変数(`.env.example` が一覧)→ `entry` で 1 回だけ読む → 下へ値として渡す
- 時刻・乱数: 直接呼ばず、注入する(テストのため)
- 認証: Google の ID トークンを検証するのは、ログイン・新規登録・管理者ログインのときだけ。以降のリクエストは自動ログイントークンで本人を確認する(ID トークンは約 1 時間で切れるため)。`entry` のミドルウェアが本人を確かめ、下へ渡すのは ID と「ユーザーか管理者か」の区別(ADR-0010)
- 削除: いいね・共有の取り消し、フォロー解除は物理削除。アカウント削除などは論理削除(削除フラグ。30 日以内は復元できる。図の「論理削除する()」)。それ以外で図が DELETE しているものの扱いは未決定(ADR-0009)
- 件数: いいね数・共有数・フォロー数・フォロワー数は列で持ち、`件数 = 件数 ± 1` の 1 文で更新する(ADR-0011)

## 6. 変えるときの手順
1. `docs/design-docs/adr/` に ADR を書く(状態: 採用。PR を人がマージしたら決まり: ADR-0054)
2. 影響する `AGENTS.md`(サブフォルダ含む)を一覧にする
3. 計画を `docs/exec-plans/active/` に置き、実装
4. この文書と `docs/generated/` を更新
