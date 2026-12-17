// admin-web の画面遷移先定義(sd24・sd29〜sd35・sd37)
export type AdminRoute =
  | "logs"
  | "admins"
  | "admins-new"
  | "suspended-users"
  | "permission-requests"
  | "facilities"
  | "profile"
  | "profile-edit"
  | "reports"
  | "report-detail"
  | "search"
  | "timeline"
  | "events"
  | "event-calendar";

export const ROUTE_HASH: Record<AdminRoute, string> = {
  logs: "#/logs",
  admins: "#/admins",
  "admins-new": "#/admins/new",
  "suspended-users": "#/suspended-users",
  "permission-requests": "#/permission-requests",
  facilities: "#/facilities",
  profile: "#/profile",
  "profile-edit": "#/profile/edit",
  reports: "#/reports",
  "report-detail": "#/reports",
  search: "#/search",
  timeline: "#/timeline",
  events: "#/events",
  "event-calendar": "#/events/calendar",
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
    case "#/reports":
      return "reports";
    case "#/search":
      return "search";
    case "#/timeline":
      return "timeline";
    case "#/events":
      return "events";
    case "#/events/calendar":
      return "event-calendar";
    default:
      if (/^#\/reports\/\d+$/.test(hash)) {
        return "report-detail";
      }
      return "reports";
  }
}

export function parseReportIdFromHash(hash: string): number | null {
  const m = /^#\/reports\/(\d+)$/.exec(hash);
  if (!m) return null;
  const id = Number(m[1]);
  return Number.isSafeInteger(id) && id > 0 ? id : null;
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
