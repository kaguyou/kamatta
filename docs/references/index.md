# 参照資料(references)

外部の資料・上流文書の写し。**写しは追加のみ・手で直さない**。元が更新されたら新しい写しを足すか、生成し直す。
自分たちで書いて更新する手順書(GCP、Supabase)は [../runbooks/](../runbooks/index.md) にある(2026-12-09 に移した。古い ADR の本文には旧パスが残る)。

| 資料 | 中身 | 更新方法 |
|---|---|---|
| [requirements.md](requirements.md) | 要件定義書(2026-10-06 版)の写し。**古い。背景として読むだけ** | 元 PDF が変わったら手で写し直す |
| [seqdiag/index.md](seqdiag/index.md) | 画面ごとのシーケンス図 42 枚を markdown 化したもの。画面の挙動の元(2026-12-08 に凍結、ADR-0035。要件定義書より新しい)。**product-specs の「今の仕様」と食い違うところは、そちらが新しく優先する**(ADR-0038) | `make gen-seqdiag SEQDIAG_PDF=<PDF>` |
| [android-layout/README.md](android-layout/README.md) | デザイン側から届いた Android のレイアウト XML(2026-12-07 版、利用者向け 57 画面。`app/src/main/res/` の形のまま)。届いたまま置いた | 新しい版が届いたら上書きする。**手で直さない**(直したい点はデザイン側に戻す。ADR-0006) |

## 読み方
- 優先順位: product-specs の「今の仕様」> シーケンス図 > 要件定義書(ADR-0038)。どこにも無いことは質問して止まる(AGENTS.md §8)
- 画面の挙動を実装するときは、まず `seqdiag/sdNN-<画面名>.md` を開く。「ctl → DM」の呼び出しが API、「DM ↺ SELECT/INSERT/UPDATE」が DB 操作に対応する
- 参加者の `○○DM` はデータ管理(リポジトリ)、`○○`(DM なし)はエンティティ。エンティティの一覧は [seqdiag/entities.md](seqdiag/entities.md)
