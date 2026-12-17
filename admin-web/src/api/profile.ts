// sd34 管理者プロフィール・sd35 管理者プロフィール編集の API クライアント
import { apiRequest } from "./client";
import type { AdminStatus } from "./admins";

export type AdminProfile = {
  admin_id: number;
  admin_name: string;
  admin_email: string;
  image_url: string | null;
  admin_status: AdminStatus;
  created_at: string;
  last_login_at: string | null;
};

export async function fetchAdminProfile(): Promise<AdminProfile> {
  return apiRequest<AdminProfile>("/admin/profile");
}

export async function updateAdminProfileImage(imageUrl: string | null): Promise<AdminProfile> {
  return apiRequest<AdminProfile>("/admin/profile", {
    method: "PATCH",
    body: { image_url: imageUrl },
  });
}
