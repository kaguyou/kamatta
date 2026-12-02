# admin-web — このフォルダの目次

> 親: [../AGENTS.md](../AGENTS.md)。ここには管理 Web 固有のことだけ書く。

## 責務
管理者が使う Web 画面(TypeScript、Vite + React 19)。シーケンス図 sd24〜sd38 と共通の sd39〜41 の「○○画面（管理者）」を実装する。
業務ルールは持たない。backend の API を呼んで表示する。

## 中身
| ファイル/フォルダ | 役割 |
|---|---|
| `src/main.tsx` | 起点 |
| `src/App.tsx` | 今は API 生存確認を表示するだけ(管理者ログイン sd24 で置き換える) |
| `src/api/` | API 呼び出し。`health.ts` と `health.test.ts` が見本(fetch をモックして vitest) |
| `src/pages/` | 画面。1 画面 = 1 ファイル、`sdNN` をコメントに書く(まだない) |
| `vite.config.ts` | `/api` を backend(`KAMATTA_API_URL`、既定 `http://localhost:8080`)へ中継。vitest の設定もここ |
| `eslint.config.js` `.prettierrc` `tsconfig*.json` | lint・整形・型検査の設定 |

## 依存
- backend のソースを import しない。JSON の形を `backend/src/domain/*.rs` の `Serialize` 型に合わせる
- UI ライブラリ・状態管理を足すときは ADR を書く(今はなし)

## ルール
- `npm run lint`(eslint + prettier --check)、`npm run typecheck`、`npm test` が `make check` に含まれる
- 編集後フックが prettier を自動で当てる。手で整形しない
- 管理者の操作は必ず「管理者操作ログ」に残る API を叩く(図の「記録する()」)。画面側で省かない
