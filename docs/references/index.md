# 参照資料(references)

外部の資料・上流文書の写し。**追加のみ**。元が更新されたら新しい写しを足すか、生成し直す。

| 資料 | 中身 | 更新方法 |
|---|---|---|
| [requirements.md](requirements.md) | 要件定義書(2026-10-06 版)の写し | 元 PDF が変わったら手で写し直す |
| [deploy-cloud-run.md](deploy-cloud-run.md) | GCP 側の準備手順(Artifact Registry、WIF、Secret Manager、OAuth クライアント) | 手順が変わったら直す |
| [supabase.md](supabase.md) | Supabase の接続の癖(pooler の選び方)、ストレージ、無料枠 | 癖を見つけたら追記 |
| [seqdiag/index.md](seqdiag/index.md) | 画面ごとのシーケンス図 41 枚を markdown 化したもの(**草案、修正中**) | `make gen-seqdiag SEQDIAG_PDF=<PDF>` |

## 読み方
- 画面の挙動を実装するときは、まず `seqdiag/sdNN-<画面名>.md` を開く。「ctl → DM」の呼び出しが API、「DM ↺ SELECT/INSERT/UPDATE」が DB 操作に対応する
- 参加者の `○○DM` はデータ管理(リポジトリ)、`○○`(DM なし)はエンティティ。エンティティの一覧は [seqdiag/entities.md](seqdiag/entities.md)
