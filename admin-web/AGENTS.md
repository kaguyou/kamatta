# admin-web — このフォルダの目次

> 親: [../AGENTS.md](../AGENTS.md)。ここには管理 Web 固有のことだけ書く。

## 責務
管理者が使う Web 画面(TypeScript、Vite + React 19)。シーケンス図 sd24〜sd38 と共通の sd39〜41 の「○○画面（管理者）」を実装する。
業務ルールは持たない。backend の API を呼んで表示する。

## 中身
| ファイル/フォルダ | 役割 |
|---|---|
| `src/main.tsx` | 起点(`index.css` と `App` を読み込む) |
| `src/index.css` | 見た目のすべて。デザイン(P2-Admin-*)の値を CSS 変数と同じ名前のクラスに写したもの(ADR-0108、対応表は `docs/design-docs/admin-web-design-map.md`) |
| `src/App.tsx` | `sessionStorage` のトークンによる認証状態管理とハッシュルーティング(`App.test.tsx` で sd24→sd25 遷移を検査) |
| `src/routes.ts` | 画面ルート定義(日時の整形は `src/utils/dateFormat.ts`) |
| `src/api/` | API クライアント(`client.ts`・`health.ts`・`auth.ts`・`logs.ts`・`admins.ts`・`suspendedUsers.ts`・`permissionRequests.ts`・`profile.ts`・`facilities.ts`・`reports.ts`・`adminBrowsing.ts`・`adminEvents.ts`)と vitest テスト |
| `src/components/` | 共通部品: `Layout.tsx`(サイドナビ・ログアウト)、`LogoutDialog.tsx`、`Dialog.tsx`、`Banner.tsx`(完了・エラーの帯)、`KeyValue.tsx`、`EventParts.tsx`(sd36・sd38 のバッジと詳細)、`AdminAvatar.tsx`(管理者の画像)、`icons.tsx`(デザインの SVG を写したアイコン。ライブラリは使わない: ADR-0108) |
| `src/utils/` | 共通ユーティリティ(`textLength.ts` コードポイント文字数、`imageCrop.ts` sd35 画像検証・中央正方形切り抜き、`dateFormat.ts` 日本時間の日時の書き方、`calendarCells.ts` sd38 の月の枠、`mapPosition.ts` sd37 の建物の位置、`eventLabels.ts` 参加人数の書き方、`logTarget.ts` sd29 の「対象」の書き方)と vitest テスト |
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
