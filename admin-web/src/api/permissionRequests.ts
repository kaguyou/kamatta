// sd33 権限申請閲覧画面の API クライアント
import { apiRequest } from "./client";

export type RequestScope = "others" | "mine";
export type RequestStatusFilter = "all" | "pending" | "executed";
export type RequestedOperation = "add_admin" | "suspend_admin";
export type PermissionRequestStatus = "pending" | "executed";

export type PermissionRequestItem = {
  request_id: number;
  requester_id: number;
  requester_name: string;
  requested_operation: RequestedOperation;
  target_admin_id: number | null;
  target_admin_name: string | null;
  target_admin_email: string | null;
  target_detail: string;
  request_reason: string;
  requested_at: string;
  request_status: PermissionRequestStatus;
  approval_count: number;
  approved_by_me: boolean;
};

export type ApproveOutcome = {
  request_id: number;
  approval_count: number;
  request_status: PermissionRequestStatus;
  executed: boolean;
};

export async function fetchPermissionRequests(
  scope: RequestScope = "others",
  status: RequestStatusFilter = "all",
): Promise<PermissionRequestItem[]> {
  const data = await apiRequest<{ requests: PermissionRequestItem[] }>(
    `/admin/permission-requests?scope=${scope}&status=${status}`,
  );
  return data.requests;
}

export async function approvePermissionRequest(requestId: number): Promise<ApproveOutcome> {
  return apiRequest<ApproveOutcome>(`/admin/permission-requests/${requestId}/approve`, {
    method: "POST",
  });
}
