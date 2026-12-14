# 手順書(runbooks)

自分たちで書いて、実際の手順や設定が変わったら **書き換える** 文書。外から写した資料は `../references/`、設計の判断は ADR。

| 手順書 | 中身 | 更新するとき |
|---|---|---|
| [deploy-cloud-run.md](deploy-cloud-run.md) | GCP 側の準備(Artifact Registry、WIF とその条件、Secret Manager、OAuth クライアント) | 手順や GCP の設定が変わったとき |
| [supabase.md](supabase.md) | Supabase の接続の癖(pooler の選び方)、ストレージ、無料枠 | 癖を見つけたとき |
| [windows.md](windows.md) | Windows の PC での準備(コードは WSL2、文書だけなら Git Bash + make + Python)と、つまずきやすいところ | 手順や必要な道具が変わったとき |

2026-12-09 に `docs/references/` から移した。古い ADR の本文には `docs/references/deploy-cloud-run.md` などの古いパスが残っている(ADR の本文は書き換えないため)。
