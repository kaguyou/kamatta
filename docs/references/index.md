# 参照資料(references)

外部の資料・上流文書の写し。**追加のみ**。元が更新されたら新しい写しを足すか、生成し直す。

| 資料 | 中身 | 更新方法 |
|---|---|---|
| [requirements.md](requirements.md) | 要件定義書(2026-10-06 版)の写し。**古い。背景として読むだけ** | 元 PDF が変わったら手で写し直す |
| [deploy-cloud-run.md](deploy-cloud-run.md) | GCP 側の準備手順(Artifact Registry、WIF、Secret Manager、OAuth クライアント) | 手順が変わったら直す |
| [supabase.md](supabase.md) | Supabase の接続の癖(pooler の選び方)、ストレージ、無料枠 | 癖を見つけたら追記 |
| [seqdiag/index.md](seqdiag/index.md) | 画面ごとのシーケンス図 42 枚を markdown 化したもの。画面の挙動の元(2026-12-08 に凍結、ADR-0035。要件定義書より新しい)。**product-specs の「今の仕様」と食い違うところは、そちらが新しく優先する**(ADR-0038) | `make gen-seqdiag SEQDIAG_PDF=<PDF>` |
| [android-layout/README.md](android-layout/README.md) | デザイン側から届いた Android のレイアウト XML(2026-12-07 版、利用者向け 57 画面。`app/src/main/res/` の形のまま)。届いたまま置いた | 新しい版が届いたら上書きする。**手で直さない**(直したい点はデザイン側に戻す。ADR-0006) |

## 読み方
- 優先順位: シーケンス図 > 要件定義書。食い違ったら図を取る。図にも無いことは質問して止まる(AGENTS.md §8)
- 画面の挙動を実装するときは、まず `seqdiag/sdNN-<画面名>.md` を開く。「ctl → DM」の呼び出しが API、「DM ↺ SELECT/INSERT/UPDATE」が DB 操作に対応する
- 参加者の `○○DM` はデータ管理(リポジトリ)、`○○`(DM なし)はエンティティ。エンティティの一覧は [seqdiag/entities.md](seqdiag/entities.md)
