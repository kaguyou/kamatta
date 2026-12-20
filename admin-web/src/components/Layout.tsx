// 認証後の共通レイアウト。P2-Admin-* のサイドナビ(.sb)と本文(.ct)
import { useState, type ReactNode } from "react";
import type { AdminRoute } from "../routes";
import { LogoutDialog } from "./LogoutDialog";

type LayoutProps = {
  currentRoute: AdminRoute;
  onNavigate: (route: AdminRoute) => void;
  /** sd34-11〜15 でログアウトしたあと(ログイン画面へ戻す) */
  onLoggedOut: () => void;
  children: ReactNode;
};

// デザインのサイドナビの順と文言
const NAV_ITEMS: { route: AdminRoute; label: string }[] = [
  { route: "search", label: "検索" },
  { route: "timeline", label: "タイムライン" },
  { route: "events", label: "イベント" },
  { route: "facilities", label: "学内マップ（施設状況）" },
  { route: "event-calendar", label: "イベントカレンダー" },
  { route: "logs", label: "ログ閲覧" },
  { route: "reports", label: "通報対象閲覧" },
  { route: "admins", label: "管理者一覧" },
  { route: "admins-new", label: "管理者アカウント追加" },
  { route: "suspended-users", label: "停止済みアカウント" },
  { route: "permission-requests", label: "権限申請閲覧" },
  { route: "profile", label: "管理者プロフィール" },
];

function isActive(item: AdminRoute, current: AdminRoute): boolean {
  return (
    item === current ||
    (item === "profile" && current === "profile-edit") ||
    (item === "reports" && current === "report-detail")
  );
}

export function Layout({ currentRoute, onNavigate, onLoggedOut, children }: LayoutProps) {
  const [confirmLogout, setConfirmLogout] = useState(false);

  return (
    <div className="ad">
      <aside className="sb">
        <h2>学内SNS 管理</h2>
        <nav aria-label="管理者メニュー" style={{ display: "contents" }}>
          {NAV_ITEMS.map((item) => {
            const active = isActive(item.route, currentRoute);
            return (
              <button
                key={item.route}
                type="button"
                className={active ? "nv on" : "nv"}
                aria-current={active ? "page" : undefined}
                onClick={() => onNavigate(item.route)}
              >
                {item.label}
              </button>
            );
          })}
        </nav>
        {/* sd34-9: ログアウトを押す(デザインはサイドナビの下端) */}
        <button type="button" className="nv lo" onClick={() => setConfirmLogout(true)}>
          ログアウト
        </button>
      </aside>
      <main className="ct">{children}</main>
      {confirmLogout && (
        <LogoutDialog onCancel={() => setConfirmLogout(false)} onLoggedOut={onLoggedOut} />
      )}
    </div>
  );
}
