// sd24 管理者ログイン・sd34 管理者ログアウトの API クライアント
import { apiRequest } from "./client";

export type AdminLoginOutcome =
  | { status: "success"; admin_id: number; token: string; expires_at: string }
  | { status: "not_school_account" }
  | { status: "not_registered" }
  | { status: "suspended" };

export async function adminLogin(idToken: string): Promise<AdminLoginOutcome> {
  return apiRequest<AdminLoginOutcome>("/admin/auth/login", {
    method: "POST",
    body: { id_token: idToken },
    auth: false,
  });
}

export async function adminLogout(): Promise<{ status: "logged_out" }> {
  return apiRequest<{ status: "logged_out" }>("/admin/auth/logout", {
    method: "POST",
  });
}
