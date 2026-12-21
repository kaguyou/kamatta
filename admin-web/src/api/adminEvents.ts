// sd36 イベント画面（管理者）・sd38 イベントカレンダー画面（管理者）・sd40 イベント削除再利用の API クライアント
import { apiRequest } from "./client";

export type AdminEventStatusFilter = "all" | "upcoming" | "canceled" | "ended" | "reported";
export type AdminEventDisplayStatus = "upcoming" | "canceled" | "ended";

export type AdminEventListItem = {
  event_id: number;
  event_title: string;
  organizer_id: number;
  organizer_display_name: string;
  starts_at: string;
  ends_at: string;
  venue_type: number;
  place_display: string;
  visibility: number;
  has_capacity: boolean;
  capacity: number | null;
  participant_count: number;
  event_status: number;
  display_status: AdminEventDisplayStatus;
  cancel_reason: string | null;
  report_count: number;
  pending_report_count: number;
};

export type AdminEventDetail = AdminEventListItem & {
  doors_open_at: string | null;
  entry_deadline: string | null;
  visibility_department_names: string[];
  description: string | null;
  canceled_at: string | null;
  like_count: number;
  share_count: number;
  posted_at: string;
};

export type AdminEventCalendarItem = {
  event_id: number;
  event_title: string;
  organizer_id: number;
  organizer_display_name: string;
  starts_at: string;
  ends_at: string;
  venue_type: number;
  place_display: string;
  has_capacity: boolean;
  capacity: number | null;
  participant_count: number;
  event_status: number;
  display_status: AdminEventDisplayStatus;
  cancel_reason: string | null;
  report_count: number;
  pending_report_count: number;
};

export type AdminEventCalendarOutcome = {
  year: number;
  month: number;
  events: AdminEventCalendarItem[];
};

export function eventDisplayStatusLabel(status: AdminEventDisplayStatus): string {
  switch (status) {
    case "upcoming":
      return "開催前";
    case "canceled":
      return "中止";
    case "ended":
      return "終了";
  }
}

export async function fetchAdminEvents(
  keyword = "",
  status: AdminEventStatusFilter = "all",
): Promise<AdminEventListItem[]> {
  const params = new URLSearchParams({ status });
  const trimmed = keyword.trim();
  if (trimmed.length > 0) {
    params.set("q", trimmed);
  }
  const data = await apiRequest<{ events: AdminEventListItem[] }>(
    `/admin/events?${params.toString()}`,
  );
  return data.events;
}

export async function fetchAdminEventDetail(eventId: number): Promise<AdminEventDetail> {
  return apiRequest<AdminEventDetail>(`/admin/events/${eventId}`);
}

export async function fetchAdminEventCalendar(
  year?: number,
  month?: number,
): Promise<AdminEventCalendarOutcome> {
  const params = new URLSearchParams();
  if (year != null && month != null) {
    params.set("year", String(year));
    params.set("month", String(month));
  }
  const qs = params.toString();
  return apiRequest<AdminEventCalendarOutcome>(
    qs ? `/admin/events/calendar?${qs}` : "/admin/events/calendar",
  );
}

// sd40: 既存のイベント削除エンドポイントを管理者トークンで再利用する
export async function deleteEventByAdmin(
  eventId: number,
): Promise<{ event_id: number; status: string }> {
  return apiRequest<{ event_id: number; status: string }>(`/events/${eventId}`, {
    method: "DELETE",
  });
}
