// sd29 ログ閲覧画面の API クライアント
import { apiRequest } from "./client";

export type UserOperationLogEntry = {
  log_id: number;
  user_id: number;
  user_display_name: string | null;
  user_email: string;
  logged_at: string;
  operation: number;
  operation_label: string;
  operation_detail: string | null;
  /** 対象の種類と ID(backend が operation_detail から読み取る。対象の無い操作は null) */
  target_type: string | null;
  target_id: number | null;
};

export type AdminOperationLogEntry = {
  log_id: number;
  admin_id: number;
  admin_name: string;
  admin_email: string;
  logged_at: string;
  operation: number;
  operation_label: string;
  target_type: string;
  target_id: number;
  operation_detail: string | null;
};

export async function fetchUserLogs(limit = 100, offset = 0): Promise<UserOperationLogEntry[]> {
  const data = await apiRequest<{ logs: UserOperationLogEntry[] }>(
    `/admin/logs/users?limit=${limit}&offset=${offset}`,
  );
  return data.logs;
}

export async function fetchAdminLogs(limit = 100, offset = 0): Promise<AdminOperationLogEntry[]> {
  const data = await apiRequest<{ logs: AdminOperationLogEntry[] }>(
    `/admin/logs/admins?limit=${limit}&offset=${offset}`,
  );
  return data.logs;
}
