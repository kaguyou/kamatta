# ADR-0003: 技術スタックは Rust(API)・Kotlin(スマホ)・TypeScript(管理 Web)にする

- 状態: 採用
- 日付: 2026-12-02
- 関係する計画: docs/exec-plans/completed/2026-12-02-プロジェクト初期設定.md

## 背景
要件定義書(docs/references/requirements.md)の「使用技術」は PHP + MySQL + HTML/JS を挙げているが、
シーケンス図(41 枚)は利用者向け 23 画面(スマホ)と管理者向け 15 画面(Web)に分かれており、
外部として Google 認証と Supabase ストレージを使う前提になっている。
実装を始める前に、何の言語で何を書くかを 1 回で決める必要がある。

## 決めたこと
- API サーバは **Rust**(axum + tokio + sqlx、DB は PostgreSQL)で書く
- 利用者向けアプリは **Kotlin**(Android、Jetpack Compose)で書く
- 管理者向け画面は **TypeScript**(Vite + React)の Web アプリにし、同じ API を叩く
- 認証は Google 認証(ID トークン検証)、ファイル保存は Supabase ストレージを使う(シーケンス図のとおり)
- 要件定義書の PHP/MySQL は採用しない。差分として本 ADR を残す

## 検討した選択肢
| 選択肢 | 利点 | 欠点 |
|---|---|---|
| Rust + Kotlin + TypeScript(採用) | 利用者はネイティブアプリで使える。型が強く AI エージェントの誤りを検査で弾きやすい。環境(cargo / Android SDK / node)が揃っている | 3 言語を保守する。Rust のコンパイルが遅い |
| PHP + MySQL + HTML/JS(要件定義書どおり) | 文書と一致。学習資料が多い | スマホ向けが Web ビューになる。型検査が弱くエージェントの誤りが実行時まで分からない |
| Kotlin(Ktor)で API も書く | 2 言語に減る | サーバ側の経験が Rust に偏っている |

## 結果・影響
- 良くなること: 3 つのサブプロジェクトが同じ API 仕様(シーケンス図の ctl → DM の呼び出し)を共有できる
- 悪くなること・引き受ける負債: Android のビルドは SDK がある環境でしか検査できない(tech-debt-tracker に記録)
- 変わるファイル・文書: ARCHITECTURE.md、Makefile、scripts/、.claude/settings.json、.github/workflows/check.yml
