import type { ReactNode } from "react";
import type { AdminProfile } from "../api/profile";
import type { AdminRoute } from "../routes";

type LayoutProps = {
  currentRoute: AdminRoute;
  profile: AdminProfile | null;
  onNavigate: (route: AdminRoute) => void;
  children: ReactNode;
};

const NAV_ITEMS: { route: AdminRoute; label: string }[] = [
  { route: "logs", label: "ログ閲覧" },
  { route: "admins", label: "管理者一覧" },
  { route: "admins-new", label: "管理者追加" },
  { route: "suspended-users", label: "停止済みアカウント" },
  { route: "permission-requests", label: "権限申請閲覧" },
  { route: "facilities", label: "学内マップ（施設状況）" },
  { route: "profile", label: "プロフィール" },
];

export function Layout({ currentRoute, profile, onNavigate, children }: LayoutProps) {
  return (
    <div className="admin-shell">
      <aside className="admin-sidebar">
        <div className="admin-brand">
          <h1>kamatta 管理</h1>
          {profile && (
            <p className="admin-user-summary">
              <strong>{profile.admin_name}</strong>
              <br />
              <span>{profile.admin_email}</span>
            </p>
          )}
        </div>
        <nav aria-label="管理者メニュー">
          <ul className="admin-nav-list">
            {NAV_ITEMS.map((item) => {
              const active =
                currentRoute === item.route ||
                (item.route === "profile" && currentRoute === "profile-edit");
              return (
                <li key={item.route}>
                  <button
                    type="button"
                    className={active ? "nav-button active" : "nav-button"}
                    aria-current={active ? "page" : undefined}
                    onClick={() => onNavigate(item.route)}
                  >
                    {item.label}
                  </button>
                </li>
              );
            })}
          </ul>
        </nav>
      </aside>
      <main className="admin-main">{children}</main>
    </div>
  );
}
