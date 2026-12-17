// admin-web の画面遷移先定義(sd24・sd29〜sd35・sd37)
export type AdminRoute =
  | "logs"
  | "admins"
  | "admins-new"
  | "suspended-users"
  | "permission-requests"
  | "facilities"
  | "profile"
  | "profile-edit";

export const ROUTE_HASH: Record<AdminRoute, string> = {
  logs: "#/logs",
  admins: "#/admins",
  "admins-new": "#/admins/new",
  "suspended-users": "#/suspended-users",
  "permission-requests": "#/permission-requests",
  facilities: "#/facilities",
  profile: "#/profile",
  "profile-edit": "#/profile/edit",
};

export function parseHashRoute(hash: string): AdminRoute {
  switch (hash) {
    case "#/logs":
      return "logs";
    case "#/admins":
      return "admins";
    case "#/admins/new":
      return "admins-new";
    case "#/suspended-users":
      return "suspended-users";
    case "#/permission-requests":
      return "permission-requests";
    case "#/facilities":
      return "facilities";
    case "#/profile":
      return "profile";
    case "#/profile/edit":
      return "profile-edit";
    default:
      return "logs";
  }
}

export function formatDateTime(iso: string | null): string {
  if (!iso) return "—";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toLocaleString("ja-JP", {
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
  });
}
