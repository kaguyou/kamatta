import {
  ApiClientError,
  apiRequest,
  clearStoredToken,
  getStoredToken,
  setStoredToken,
} from "./client";

describe("api/client", () => {
  beforeEach(() => {
    window.sessionStorage.clear();
  });

  it("sessionStorage のトークンを Bearer ヘッダに付けて送信する", async () => {
    setStoredToken("tok-123");
    expect(getStoredToken()).toBe("tok-123");

    const fetchMock = vi.fn(async () => new Response(JSON.stringify({ ok: true })));
    vi.stubGlobal("fetch", fetchMock);

    await expect(apiRequest<{ ok: boolean }>("/admin/profile")).resolves.toEqual({ ok: true });
    expect(fetchMock).toHaveBeenCalledWith(
      "/api/admin/profile",
      expect.objectContaining({
        method: "GET",
        headers: { Authorization: "Bearer tok-123" },
      }),
    );

    clearStoredToken();
    expect(getStoredToken()).toBeNull();
  });

  it("エラー応答の error メッセージを ApiClientError にして投げる", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn(async () => new Response(JSON.stringify({ error: "権限がない" }), { status: 403 })),
    );

    await expect(apiRequest("/admin/profile")).rejects.toMatchObject({
      name: "ApiClientError",
      status: 403,
      message: "権限がない",
    });
    try {
      await apiRequest("/admin/profile");
    } catch (e) {
      expect(e).toBeInstanceOf(ApiClientError);
    }
  });
});
