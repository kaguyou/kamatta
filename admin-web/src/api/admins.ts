// sd30 管理者一覧・sd31 管理者アカウント追加の API クライアント(権限区分なし: ADR-0049)
import { apiRequest } from "./client";

export type AdminStatus = "active" | "suspended";

export type AdminListItem = {
  admin_id: number;
  admin_name: string;
  admin_email: string;
  image_url: string | null;
  admin_status: AdminStatus;
  created_at: string;
  last_login_at: string | null;
  is_self: boolean;
  has_pending_suspend_request: boolean;
};

export type CreatedPermissionRequest = {
  request_id: number;
  request_status: "pending" | "executed";
};

export async function fetchAdmins(): Promise<AdminListItem[]> {
  const data = await apiRequest<{ admins: AdminListItem[] }>("/admin/admins");
  return data.admins;
}

export async function fetchAdminDetail(adminId: number): Promise<AdminListItem> {
  return apiRequest<AdminListItem>(`/admin/admins/${adminId}`);
}

export async function requestSuspendAdmin(
  adminId: number,
  reason: string,
): Promise<CreatedPermissionRequest> {
  return apiRequest<CreatedPermissionRequest>(`/admin/admins/${adminId}/suspend-requests`, {
    method: "POST",
    body: { reason },
  });
}

export async function requestAddAdmin(
  name: string,
  email: string,
  reason: string,
): Promise<CreatedPermissionRequest> {
  return apiRequest<CreatedPermissionRequest>("/admin/admins/add-requests", {
    method: "POST",
    body: { name, email, reason },
  });
}
