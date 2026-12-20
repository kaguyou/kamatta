// 管理 Web 共通の API クライアント。開発中は Vite の /api プロキシ経由で backend を呼ぶ。
export const TOKEN_STORAGE_KEY = "kamatta_admin_token";

export class ApiClientError extends Error {
  readonly status: number;

  constructor(status: number, message: string) {
    super(message);
    this.name = "ApiClientError";
    this.status = status;
  }
}

export function getStoredToken(): string | null {
  try {
    return window.sessionStorage.getItem(TOKEN_STORAGE_KEY);
  } catch {
    return null;
  }
}

export function setStoredToken(token: string): void {
  window.sessionStorage.setItem(TOKEN_STORAGE_KEY, token);
}

export function clearStoredToken(): void {
  window.sessionStorage.removeItem(TOKEN_STORAGE_KEY);
}

/**
 * ローカル開発ストレージが返す相対 URL(`/dev/media/...`)を Vite の `/api` プロキシ経由へ変換する。
 * 本番の Supabase 絶対 URL(`https://...`)や `data:` / `blob:` URL はそのまま返す。
 */
export function resolveAdminMediaUrl(url: string): string {
  if (
    url.startsWith("http://") ||
    url.startsWith("https://") ||
    url.startsWith("data:") ||
    url.startsWith("blob:") ||
    url.startsWith("/api/")
  ) {
    return url;
  }
  return `/api${url.startsWith("/") ? url : `/${url}`}`;
}

type RequestOptions = {
  method?: "GET" | "POST" | "PATCH" | "PUT" | "DELETE";
  body?: unknown;
  auth?: boolean;
  baseUrl?: string;
};

export async function apiRequest<T>(path: string, options: RequestOptions = {}): Promise<T> {
  const { method = "GET", body, auth = true, baseUrl = "/api" } = options;
  const headers: Record<string, string> = {};
  if (auth) {
    const token = getStoredToken();
    if (token) {
      headers.Authorization = `Bearer ${token}`;
    }
  }
  if (body !== undefined) {
    headers["Content-Type"] = "application/json";
  }

  const res = await fetch(`${baseUrl}${path}`, {
    method,
    headers,
    body: body !== undefined ? JSON.stringify(body) : undefined,
  });

  if (!res.ok) {
    let message = `HTTP ${res.status}`;
    try {
      const data = (await res.json()) as { error?: unknown };
      if (typeof data.error === "string" && data.error.length > 0) {
        message = data.error;
      }
    } catch {
      // JSON でない応答はステータスコードのまま
    }
    throw new ApiClientError(res.status, message);
  }

  return (await res.json()) as T;
}
