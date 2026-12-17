// sd32 停止済みアカウント画面の API クライアント
import { apiRequest } from "./client";

export type SuspendedUserAccount = {
  user_id: number;
  display_name: string | null;
  email: string;
  user_type: number;
  student_number: string | null;
  generation: number;
  suspend_reason: string;
  suspended_at: string;
};

export async function fetchSuspendedUsers(): Promise<SuspendedUserAccount[]> {
  const data = await apiRequest<{ accounts: SuspendedUserAccount[] }>("/admin/suspended-users");
  return data.accounts;
}

export async function unsuspendUser(
  userId: number,
): Promise<{ user_id: number; status: "active" }> {
  return apiRequest<{ user_id: number; status: "active" }>(
    `/admin/suspended-users/${userId}/unsuspend`,
    { method: "POST" },
  );
}
