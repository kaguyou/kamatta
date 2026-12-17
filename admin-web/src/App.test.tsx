import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { App } from "./App";
import { parseHashRoute } from "./routes";

describe("App ルーティング (sd24 -> sd25)", () => {
  beforeEach(() => {
    window.sessionStorage.clear();
    window.location.hash = "";
  });

  it("既定ルートと未定義ハッシュは sd25 通報対象閲覧(reports)を返す", () => {
    expect(parseHashRoute("")).toBe("reports");
    expect(parseHashRoute("#/unknown")).toBe("reports");
    expect(parseHashRoute("#/reports")).toBe("reports");
    expect(parseHashRoute("#/logs")).toBe("logs");
  });

  it("管理者ログイン成功後は図(sd24-28)どおり sd25 通報対象閲覧(#/reports)へ遷移する", async () => {
    const requestedUrls: string[] = [];
    vi.stubGlobal(
      "fetch",
      vi.fn(async (input: RequestInfo | URL) => {
        const url = String(input);
        requestedUrls.push(url);
        if (url.endsWith("/admin/auth/login")) {
          return new Response(
            JSON.stringify({
              status: "success",
              admin_id: 1,
              token: "admin-session-token",
              expires_at: "2027-01-16T00:00:00Z",
            }),
          );
        }
        if (url.endsWith("/admin/profile")) {
          return new Response(
            JSON.stringify({
              admin_id: 1,
              admin_name: "管理者 太郎",
              admin_email: "dev-admin@g.neec.ac.jp",
              profile_image_url: null,
              last_login_at: "2026-12-17T10:00:00Z",
            }),
          );
        }
        if (url.includes("/admin/reports")) {
          return new Response(
            JSON.stringify({
              counts: { pending_reports: 1, suspended_users: 0, pending_permission_requests: 0 },
              reports: [],
            }),
          );
        }
        return new Response("{}", { status: 404 });
      }),
    );

    render(<App />);
    fireEvent.click(screen.getByRole("button", { name: "開発用ログイン" }));

    expect(await screen.findByRole("heading", { name: "通報対象閲覧" })).toBeInTheDocument();
    await waitFor(() => expect(window.location.hash).toBe("#/reports"));
    expect(requestedUrls.some((u) => u.includes("/admin/reports?status=pending"))).toBe(true);
    expect(requestedUrls.some((u) => u.includes("/admin/logs"))).toBe(false);
  });
});
