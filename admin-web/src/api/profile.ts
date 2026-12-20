// sd34 管理者プロフィール・sd35 管理者プロフィール編集の API クライアント
import { ApiClientError, apiRequest, resolveAdminMediaUrl } from "./client";
import type { AdminStatus } from "./admins";

export type AdminProfile = {
  admin_id: number;
  admin_name: string;
  admin_email: string;
  image_url: string | null;
  image_storage_path?: string | null;
  admin_status: AdminStatus;
  created_at: string;
  last_login_at: string | null;
};

export type IssuedUploadUrl = {
  upload_url: string;
  storage_path: string;
  method: string;
  content_type: string;
  expires_in_secs: number;
};

export async function fetchAdminProfile(): Promise<AdminProfile> {
  return apiRequest<AdminProfile>("/admin/profile");
}

/** sd35-14〜16: 管理者プロフィール画像(JPG/PNG・5 MB 以下)の一時アップロード URL を発行する。 */
export async function issueAdminProfileImageUploadUrl(
  contentType: string,
  sizeBytes: number,
): Promise<IssuedUploadUrl> {
  return apiRequest<IssuedUploadUrl>("/admin/profile/media/upload-url", {
    method: "POST",
    body: { content_type: contentType, size_bytes: sizeBytes },
  });
}

/** sd35-17: 発行された一時アップロード URL へ画像バイナリを PUT で送る。 */
export async function uploadAdminProfileImageBinary(
  uploadUrl: string,
  contentType: string,
  blob: Blob,
): Promise<void> {
  const res = await fetch(resolveAdminMediaUrl(uploadUrl), {
    method: "PUT",
    headers: { "Content-Type": contentType },
    body: blob,
  });
  if (!res.ok) {
    let message = `アップロードに失敗しました (HTTP ${res.status})`;
    try {
      const data = (await res.json()) as { error?: unknown };
      if (typeof data.error === "string" && data.error.length > 0) {
        message = data.error;
      }
    } catch {
      // JSON でない応答は既定文言のまま
    }
    throw new ApiClientError(res.status, message);
  }
}

export async function updateAdminProfileImage(imageUrl: string | null): Promise<AdminProfile> {
  return apiRequest<AdminProfile>("/admin/profile", {
    method: "PATCH",
    body: { image_url: imageUrl },
  });
}
