// sd25 通報対象閲覧・sd26 通報詳細・sd41 投稿削除再利用の API クライアント
import { apiRequest } from "./client";

export type ReportStatus = "pending" | "resolved";
export type ReportStatusFilter = "all" | "pending" | "resolved";
export type ReportTargetType = "post" | "event" | "user" | "question" | "direct_message";
export type AdminUserState = "active" | "suspended" | "deleted";

export type ReportDashboardCounts = {
  pending_reports: number;
  suspended_users: number;
  pending_permission_requests: number;
};

export type ReportListItem = {
  report_id: number;
  target_type: ReportTargetType;
  target_id: number;
  target_summary: string;
  target_user_id: number;
  target_user_display_name: string | null;
  reporter_id: number;
  reporter_display_name: string | null;
  reason: number;
  reason_label: string;
  detail: string | null;
  reported_at: string;
  status: ReportStatus;
  action_detail: string | null;
};

export type ReportListOutcome = {
  counts: ReportDashboardCounts;
  reports: ReportListItem[];
};

export type PostMediaItem = {
  sort_order: number;
  file_kind: "photo" | "video";
  url: string;
};

export type ReportTargetDetail =
  | {
      kind: "post";
      post_id: number;
      reply_to_id: number | null;
      author_id: number;
      author_display_name: string | null;
      body: string;
      place: string | null;
      visibility: "whole_campus" | "selected_departments";
      posted_at: string;
      updated_at: string | null;
      is_edited: boolean;
      is_deleted: boolean;
      deleted_at: string | null;
      media: PostMediaItem[];
    }
  | {
      kind: "event";
      event_id: number;
      organizer_id: number;
      organizer_display_name: string;
      event_title: string;
      starts_at: string;
      ends_at: string;
      venue_type: number;
      place_display: string;
      description: string | null;
      event_status: number;
      cancel_reason: string | null;
      is_deleted: boolean;
      deleted_at: string | null;
    }
  | {
      kind: "user";
      user_id: number;
      display_name: string | null;
      email: string;
      user_type: "student" | "staff";
      student_number: string | null;
      generation: number;
      college: string | null;
      department_name: string | null;
      grade: number | null;
      state: AdminUserState;
      suspend_reason: string | null;
      suspended_at: string | null;
      created_at: string;
    }
  | {
      kind: "question";
      question_id: number;
      event_id: number;
      event_title: string;
      author_id: number;
      author_display_name: string | null;
      reply_to_id: number | null;
      body: string;
      posted_at: string;
      is_deleted: boolean;
      deleted_at: string | null;
    }
  | {
      kind: "direct_message";
      direct_message_id: number;
      room_id: number;
      sender_id: number;
      sender_display_name: string | null;
      body: string | null;
      sent_at: string;
      is_deleted: boolean;
      deleted_at: string | null;
    };

export type ReportDetail = {
  report_id: number;
  target_type: ReportTargetType;
  target_id: number;
  reason: number;
  reason_label: string;
  detail: string | null;
  reporter: {
    user_id: number;
    display_name: string | null;
    email: string;
  };
  reported_at: string;
  status: ReportStatus;
  action_detail: string | null;
  target_user_id: number;
  target_user_state: AdminUserState;
  target: ReportTargetDetail;
};

export type ReportActionOutcome = {
  report_id: number;
  status: ReportStatus;
  action_detail: string;
};

export type SuspendUserFromReportOutcome = {
  report_id: number;
  status: ReportStatus;
  action_detail: string;
  suspended_user_id: number;
};

export function targetTypeLabel(type: ReportTargetType): string {
  switch (type) {
    case "post":
      return "投稿";
    case "event":
      return "イベント";
    case "user":
      return "ユーザー";
    case "question":
      return "イベントの質問";
    case "direct_message":
      return "DM";
  }
}

export function userStateLabel(state: AdminUserState): string {
  switch (state) {
    case "active":
      return "利用中";
    case "suspended":
      return "利用停止中";
    case "deleted":
      return "削除済み";
  }
}

export async function fetchReports(
  status: ReportStatusFilter = "pending",
): Promise<ReportListOutcome> {
  return apiRequest<ReportListOutcome>(`/admin/reports?status=${encodeURIComponent(status)}`);
}

export async function fetchReportDetail(reportId: number): Promise<ReportDetail> {
  return apiRequest<ReportDetail>(`/admin/reports/${reportId}`);
}

export async function closeReport(reportId: number): Promise<ReportActionOutcome> {
  return apiRequest<ReportActionOutcome>(`/admin/reports/${reportId}/close`, {
    method: "POST",
  });
}

export async function resolveReport(
  reportId: number,
  // post_deleted・event_deleted: 管理者が sd41・sd40 で消した直後。already_deleted: 開いた時点で本人が消していた
  action: "post_deleted" | "event_deleted" | "already_deleted",
): Promise<ReportActionOutcome> {
  return apiRequest<ReportActionOutcome>(`/admin/reports/${reportId}/resolve`, {
    method: "POST",
    body: { action },
  });
}

export async function suspendUserFromReport(
  reportId: number,
  reason: string,
): Promise<SuspendUserFromReportOutcome> {
  return apiRequest<SuspendUserFromReportOutcome>(`/admin/reports/${reportId}/suspend-user`, {
    method: "POST",
    body: { reason },
  });
}

// sd41: 既存の投稿削除エンドポイントを管理者トークンで再利用する
export async function deletePostByAdmin(
  postId: number,
): Promise<{ post_id: number; status: string }> {
  return apiRequest<{ post_id: number; status: string }>(`/posts/${postId}`, {
    method: "DELETE",
  });
}
