# admin-web — このフォルダの目次

> 親: [../AGENTS.md](../AGENTS.md)。ここには管理 Web 固有のことだけ書く。

## 責務
管理者が使う Web 画面(TypeScript、Vite + React 19)。シーケンス図 sd24〜sd38 と共通の sd39〜41 の「○○画面（管理者）」を実装する。
業務ルールは持たない。backend の API を呼んで表示する。

## 中身
| ファイル/フォルダ | 役割 |
|---|---|
| `src/main.tsx` | 起点(`index.css` と `App` を読み込む) |
| `src/App.tsx` | `sessionStorage` のトークンによる認証状態管理とハッシュルーティング(`App.test.tsx` で sd24→sd25 遷移を検査) |
| `src/routes.ts` | 画面ルート定義と日時整形ヘルパー |
| `src/api/` | API クライアント(`client.ts`・`health.ts`・`auth.ts`・`logs.ts`・`admins.ts`・`suspendedUsers.ts`・`permissionRequests.ts`・`profile.ts`・`facilities.ts`・`reports.ts`・`adminBrowsing.ts`・`adminEvents.ts`)と vitest テスト |
| `src/components/` | 認証後の共通レイアウト(`Layout.tsx`、サイドナビゲーション) |
| `src/utils/` | 共通ユーティリティ(`textLength.ts` コードポイント文字数、`imageCrop.ts` sd35 画像検証・中央正方形切り抜き)と vitest テスト |
| `src/pages/` | 画面(1 画面 = 1 ファイル、`sdNN` コメント付き: sd24 `AdminLoginPage`・sd25 `ReportsPage`・sd26 `ReportDetailPage`・sd27 `AdminSearchPage`・sd28 `AdminTimelinePage`・sd29 `LogsPage`・sd30 `AdminListPage`・sd31 `AdminAddPage`・sd32 `SuspendedUsersPage`・sd33 `PermissionRequestsPage`・sd34 `AdminProfilePage`・sd35 `AdminProfileEditPage`・sd36 `AdminEventsPage`・sd37 `FacilitiesPage`・sd38 `AdminEventCalendarPage`)と Testing Library テスト |
| `src/vite-env.d.ts` | Vite の型定義(`VITE_GOOGLE_CLIENT_ID` 等) |
| `vite.config.ts` | `/api` を backend(`KAMATTA_API_URL`、既定 `http://localhost:8080`)へ中継。vitest の設定もここ |
| `eslint.config.js` `.prettierrc` `tsconfig*.json` | lint・整形・型検査の設定 |

## 依存
- backend のソースを import しない。JSON の形を `backend/src/domain/*.rs` の `Serialize` 型に合わせる
- UI ライブラリ・状態管理を足すときは ADR を書く(今はなし)

## ルール
- `npm run lint`(eslint + prettier --check)、`npm run typecheck`、`npm test` が `make check` に含まれる
- 編集後フックが prettier を自動で当てる。手で整形しない
- 管理者の操作は必ず「管理者操作ログ」に残る API を叩く(図の「記録する()」)。画面側で省かない
